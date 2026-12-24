//! Changes the manifest inside of an APK: Android wants it as binary XML.
//!
//! The manifest was made once, when the engine was built. For each game a few texts and numbers in
//! it are others, so no tool of the Android SDK is needed on the computer of the author.

use std::collections::BTreeMap;

use crate::proto::{Field, count, field, fields, text};

const XML: u16 = 0x0003;
const STRINGS: u16 = 0x0001;
const ELEMENT: u16 = 0x0102;
const UTF8: u32 = 1 << 8;

/// What the game says about itself.
#[derive(Clone, Copy, Debug)]
pub struct Manifest<'a> {
    /// Such as `com.example.game`.
    pub app_id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    /// Has to grow with each version.
    pub number: u32,
    /// Higher than wide.
    pub upright: bool,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&self, at: usize, count: usize) -> Option<&'a [u8]> {
        self.0.get(at..at.checked_add(count)?)
    }

    fn short(&self, at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes(at, 2)?.try_into().ok()?))
    }

    fn long(&self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(at, 4)?.try_into().ok()?))
    }

    fn place(&self, at: usize) -> Option<usize> {
        usize::try_from(self.long(at)?).ok()
    }
}

/// The texts of a chunk with texts.
fn strings(chunk: &[u8]) -> Option<Vec<String>> {
    let read = Reader(chunk);
    let (count, utf8) = (read.place(8)?, read.long(16)? & UTF8 != 0);
    let (head, start) = (usize::from(read.short(2)?), read.place(20)?);
    let text = |index: usize| {
        let mut at = start.checked_add(read.place(head + index * 4)?)?;
        if utf8 {
            // The length in letters, then that in bytes; each takes two bytes when it is long.
            let mut length = 0;
            for _ in 0..2 {
                let first = *chunk.get(at)?;
                at += 1;
                length = usize::from(first & 0x7f);
                if first & 0x80 != 0 {
                    length = (length << 8) | usize::from(*chunk.get(at)?);
                    at += 1;
                }
            }
            return String::from_utf8(read.bytes(at, length)?.to_vec()).ok();
        }
        let mut length = usize::from(read.short(at)?);
        at += 2;
        if length & 0x8000 != 0 {
            length = ((length & 0x7fff) << 16) | usize::from(read.short(at)?);
            at += 2;
        }
        let (units, _) = read.bytes(at, length.checked_mul(2)?)?.as_chunks();
        let units: Vec<_> = units.iter().copied().map(u16::from_le_bytes).collect();
        String::from_utf16(&units).ok()
    };
    // Each has at least its place, so a wrong count ends soon.
    (0..count).map(text).collect()
}

/// A chunk with these texts.
fn chunk(strings: &[String]) -> Option<Vec<u8>> {
    let (mut places, mut data) = (Vec::new(), Vec::new());
    for text in strings {
        places.extend(u32::try_from(data.len()).ok()?.to_le_bytes());
        let units: Vec<u16> = text.encode_utf16().collect();
        let length = u16::try_from(units.len())
            .ok()
            .filter(|length| *length < 0x8000)?;
        data.extend(length.to_le_bytes());
        data.extend(units.into_iter().flat_map(u16::to_le_bytes));
        data.extend([0, 0]);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    let start = 28 + places.len();
    let mut chunk = Vec::new();
    chunk.extend(STRINGS.to_le_bytes());
    chunk.extend(28_u16.to_le_bytes());
    let count = u32::try_from(strings.len()).ok()?;
    let (size, start) = (
        u32::try_from(start + data.len()).ok()?,
        u32::try_from(start).ok()?,
    );
    for number in [size, count, 0, 0, start, 0] {
        chunk.extend(number.to_le_bytes());
    }
    chunk.extend(places);
    chunk.extend(data);
    Some(chunk)
}

/// The numbers of the attributes that have other ones now.
fn renumber(element: &mut [u8], names: &[String], numbers: &BTreeMap<&str, u32>) -> Option<usize> {
    let read = Reader(element);
    let body = usize::from(read.short(2)?);
    let (first, size) = (
        usize::from(read.short(body + 8)?),
        usize::from(read.short(body + 10)?),
    );
    let count = usize::from(read.short(body + 12)?);
    let mut found = Vec::new();
    for index in 0..count {
        let at = body + first + index * size;
        let name = names.get(read.place(at + 4)?)?;
        if let Some(number) = numbers.get(name.as_str()) {
            found.push((at + 16, *number));
        }
    }
    let changed = found.len();
    for (at, number) in found {
        element
            .get_mut(at..at + 4)?
            .copy_from_slice(&number.to_le_bytes());
    }
    Some(changed)
}

/// What stands in the manifest of the player, and what comes in its place: texts, and numbers by the
/// names of their attributes.
fn own<'a>(game: &Manifest<'a>) -> Own<'a> {
    let texts = BTreeMap::from([
        ("com.rowl.player", game.app_id),
        ("Rowl Player", game.name),
        ("0.1", game.version),
    ]);
    // sensorPortrait, sensorLandscape
    let turned = if game.upright { 7 } else { 6 };
    let numbers = BTreeMap::from([("versionCode", game.number), ("screenOrientation", turned)]);
    (texts, numbers)
}

/// The same for a manifest in a bundle, which is a message `XmlNode`. That of a pack has only the
/// name of the program in it. Tells also how many texts and numbers are others now.
pub(crate) fn bundle_manifest(made: &[u8], game: &Manifest<'_>) -> Option<(Vec<u8>, usize)> {
    let mut changed = 0;
    let made = node(made, &own(game), &mut changed)?;
    Some((made, changed))
}

type Own<'a> = (BTreeMap<&'static str, &'a str>, BTreeMap<&'static str, u32>);

/// Writes a message anew, with others for its fields of these numbers.
fn anew(
    message: &[Field<'_>],
    mut other: impl FnMut(u32, &[u8]) -> Option<Option<Vec<u8>>>,
) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for one in message {
        let own = match one.data {
            Some(data) => other(one.number, data)?,
            None => None,
        };
        match own {
            Some(own) => out.extend(field(one.number, &own)),
            None => out.extend(one.whole),
        }
    }
    Some(out)
}

fn node(made: &[u8], own: &Own<'_>, changed: &mut usize) -> Option<Vec<u8>> {
    // An element has attributes in 4 and other nodes in 5.
    anew(&fields(made)?, |number, element| {
        if number != 1 {
            return Some(None);
        }
        let element = anew(&fields(element)?, |number, part| match number {
            4 => Some(attribute(&fields(part)?, own, changed)),
            5 => node(part, own, changed).map(Some),
            _ => Some(None),
        });
        element.map(Some)
    })
}

/// An attribute has its name in 2, its text in 3 and its number in 6.
fn attribute(made: &[Field<'_>], own: &Own<'_>, changed: &mut usize) -> Option<Vec<u8>> {
    let (name, value) = (text(made, 2)?, text(made, 3).unwrap_or_default());
    let (number, new) = if let Some(number) = own.1.get(name.as_str()) {
        // Item.prim.int_decimal_value
        (6, field(7, &count(6, u64::from(*number))))
    } else {
        (3, own.0.get(value.as_str())?.as_bytes().to_vec())
    };
    *changed += 1;
    let rest = made.iter().filter(|one| one.number != 3 && one.number != 6);
    let mut out: Vec<u8> = rest.flat_map(|one| one.whole).copied().collect();
    out.extend(field(number, &new));
    Some(out)
}

/// The manifest of the player, `made`, for this game. `None` if it is not what the engine makes.
pub fn manifest(made: &[u8], game: &Manifest<'_>) -> Option<Vec<u8>> {
    let read = Reader(made);
    if read.short(0)? != XML || read.place(4)? != made.len() {
        return None;
    }
    let (texts, numbers) = own(game);
    let mut out = made.get(..8)?.to_vec();
    let (mut names, mut changed, mut at) = (Vec::new(), 0, 8);
    while at < made.len() {
        let size = read.place(at + 4)?;
        let part = read.bytes(at, size.max(8))?;
        match read.short(at)? {
            STRINGS => {
                names = strings(part)?;
                let mut new = names.clone();
                for text in &mut new {
                    if let Some(own) = texts.get(text.as_str()) {
                        (*own).clone_into(text);
                        changed += 1;
                    }
                }
                out.extend(chunk(&new)?);
            }
            ELEMENT => {
                let mut part = part.to_vec();
                changed += renumber(&mut part, &names, &numbers)?;
                out.extend(part);
            }
            _ => out.extend(part),
        }
        at += size.max(8);
    }
    let size = u32::try_from(out.len()).ok()?;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    (changed == texts.len() + numbers.len()).then_some(out)
}

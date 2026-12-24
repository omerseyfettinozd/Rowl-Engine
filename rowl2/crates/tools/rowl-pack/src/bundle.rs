//! An Android App Bundle, as Google Play wants it. It makes programs for each kind of phone of it.
//!
//! The game is a pack of its own that comes with the program: that may be much larger than the
//! program itself, and `AAssetManager` finds it all the same.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};

use sha2::{Digest, Sha256};
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::export::{ExportError, GAME, NOTICES, Target, copy, failed, plain};
use crate::manifest::{Manifest, bundle_manifest};
use crate::proto::{count, field};
use crate::{GoesOn, sign};

/// Play takes packs of 1.5 GB, and there is a little more in this one than the game.
const LARGEST: u64 = 1_490_000_000;
/// The tool whose rules this file follows.
const BUNDLETOOL: &[u8] = b"1.18.3";

/// How Play shall make programs of it.
fn config() -> Vec<u8> {
    // Libraries lie as they are, and begin at a page of 16 KB.
    let libraries = [count(1, 1), count(2, 2)].concat();
    // The player reads the game where it lies.
    let raw = field(1, b"assets/**");
    [
        field(1, &field(2, BUNDLETOOL)),
        field(2, &field(2, &libraries)),
        field(3, &raw),
    ]
    .concat()
}

/// Which folder of libraries is for which processor.
fn libraries(folders: &BTreeSet<String>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for folder in folders {
        let kind = match folder.as_str() {
            "lib/arm64-v8a" => 3,
            "lib/x86_64" => 5,
            _ => return None,
        };
        let what = field(2, &field(1, &count(1, kind)));
        let one = [field(1, folder.as_bytes()), what].concat();
        out.extend(field(1, &one));
    }
    (!folders.is_empty()).then_some(out)
}

/// What a file of the bundle holds.
enum Holds {
    Bytes(Vec<u8>),
    /// The same one, but the game is too large for the memory.
    Game,
}

fn read(zip: &mut ZipArchive<impl Read + Seek>, index: usize) -> Option<(String, Vec<u8>)> {
    let mut entry = zip.by_index(index).ok()?;
    let name = entry.name().ok()?.into_owned();
    let mut data = Vec::new();
    entry.read_to_end(&mut data).ok()?;
    Some((name, data))
}

/// Makes a bundle of the player, `apk`, and of what a bundle has in another form, `forms`.
#[expect(clippy::too_many_arguments, reason = "each is a part of the bundle")]
pub(crate) fn bundle(
    mut apk: ZipArchive<impl Read + Seek>,
    mut forms: ZipArchive<impl Read + Seek>,
    mut game: File,
    notices: &[u8],
    about: &Manifest<'_>,
    icon: Option<&[u8]>,
    key: &rsa::PrivateKey,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    let bad = || ExportError::BadPlayer(Target::Play);
    if game.metadata()?.len() > LARGEST {
        return Err(ExportError::TooLarge(Target::Play));
    }
    let mut files = vec![("BundleConfig.pb".to_owned(), Holds::Bytes(config()))];
    let mut folders = BTreeSet::new();
    for index in 0..apk.len() {
        // The rest is in a form for phones, and `forms` has it.
        let (name, data) = read(&mut apk, index).ok_or_else(bad)?;
        if name.starts_with("lib/") && !name.ends_with('/') {
            let folder = name.rsplit_once('/').ok_or_else(bad)?.0;
            folders.insert(folder.to_owned());
            files.push((format!("base/{name}"), Holds::Bytes(data)));
        }
    }
    let libraries = libraries(&folders).ok_or_else(bad)?;
    files.push(("base/native.pb".to_owned(), Holds::Bytes(libraries)));
    let mut manifests = 0;
    for index in 0..forms.len() {
        let (name, mut data) = read(&mut forms, index).ok_or_else(bad)?;
        if name.ends_with('/') {
            continue;
        }
        if name.ends_with("/manifest/AndroidManifest.xml") {
            let (own, changed) = bundle_manifest(&data, about).ok_or_else(bad)?;
            // That of the pack has nothing but the name of the program.
            if changed != if name.starts_with("base/") { 5 } else { 1 } {
                return Err(bad());
            }
            data = own;
            manifests += 1;
        } else if let Some(icon) = icon.filter(|_| name.ends_with("/icon.png")) {
            icon.clone_into(&mut data);
        }
        files.push((name, Holds::Bytes(data)));
    }
    if manifests != 2 {
        return Err(bad());
    }
    // One folder of assets, for every phone.
    let assets = field(1, &[field(1, b"assets"), field(2, b"")].concat());
    files.push(("game/assets.pb".to_owned(), Holds::Bytes(assets)));
    if !notices.is_empty() {
        let notices = Holds::Bytes(notices.to_vec());
        files.push((format!("game/assets/{NOTICES}"), notices));
    }
    files.push((format!("game/assets/{GAME}"), Holds::Game));

    // The signature comes first and is about all of them, so each is read twice.
    let mut digests = Vec::new();
    for (name, holds) in &files {
        let mut digest = Sha256::new();
        match holds {
            Holds::Bytes(data) => digest.update(data),
            Holds::Game => copy(&mut game, &mut Into(&mut digest), goes_on)?,
        }
        digests.push((name.as_str(), digest.finalize().into()));
    }
    game.seek(SeekFrom::Start(0))?;
    let signed = sign::sign_files(&digests, key).map_err(io::Error::other)?;
    let signed = signed
        .into_iter()
        .map(|(name, data)| (name.to_owned(), Holds::Bytes(data)));

    let mut zip = ZipWriter::new(BufWriter::new(file));
    let small = plain().compression_method(CompressionMethod::Deflated);
    for (name, holds) in signed.chain(files) {
        if !goes_on() {
            return Err(ExportError::Stopped);
        }
        match holds {
            Holds::Bytes(data) => {
                zip.start_file(name, small).map_err(failed)?;
                copy(&mut data.as_slice(), &mut zip, goes_on)?;
            }
            Holds::Game => {
                zip.start_file(name, plain()).map_err(failed)?;
                copy(&mut game, &mut zip, goes_on)?;
            }
        }
    }
    let file = zip.finish().map_err(failed)?;
    Ok(file.into_inner().map_err(io::IntoInnerError::into_error)?)
}

/// Lets a digest be written to.
struct Into<'a>(&'a mut Sha256);

impl Write for Into<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.update(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

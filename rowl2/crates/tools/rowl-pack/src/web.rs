//! A game for browsers: a zip file with a page, for any place that shows web sites.
//!
//! ```text
//! index.html          the page; what is in `web/` of the project takes its place
//! style.css
//! icon.png
//! engine-<hash>/      the player
//! game-<hash>/0 …     the package, in parts
//! ```
//!
//! Browsers keep files for later. The names change with the content, so that a page never gets a
//! new player with an old game, or half of each.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;

use rowl_platform::{RelPath, Storage};
use rowl_schema::Project;
use sha2::{Digest, Sha256};
use zip::{CompressionMethod, ZipWriter};

use crate::export::{ExportError, NOTICES, PAGE_OF_WEB, Target, copy, failed, icon_of, plain};
use crate::{GoesOn, MAX_FILE, icon};

/// Some places for web sites take no larger files.
const PART: u64 = 24 << 20;
/// Where a project has files of its own for the page.
pub(crate) const OWN: &str = "web";
const PAGE: &str = "index.html";
/// These are for the author to change; the rest is the player.
const LOOKS: [&str; 2] = [PAGE, "style.css"];

/// Sees what is written.
struct Seen(Sha256);

impl Write for Seen {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.update(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Enough of it that no two versions have the same.
fn short(hash: Sha256) -> String {
    hash.finalize()[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// All files below a folder with their names in it, always in the same order.
fn files(folder: &Path) -> io::Result<Vec<(String, Vec<u8>)>> {
    fn walk(folder: &Path, before: &str, all: &mut Vec<(String, Vec<u8>)>) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().into_string();
            let name = name.map_err(|_| io::ErrorKind::InvalidFilename)?;
            let name = format!("{before}{name}");
            if entry.file_type()?.is_dir() {
                walk(&entry.path(), &format!("{name}/"), all)?;
            } else {
                all.push((name, fs::read(entry.path())?));
            }
        }
        Ok(())
    }
    let mut all = Vec::new();
    walk(folder, "", &mut all)?;
    all.sort();
    Ok(all)
}

/// What the author wants in the page, by the same names.
fn own(
    project: &Arc<dyn Storage>,
    folder: &str,
    all: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), ExportError> {
    let refused = |error: rowl_platform::FileError| io::Error::other(error);
    let path = |path: &str| RelPath::new(path).map_err(io::Error::other);
    // Most projects have none.
    for entry in project.list(Some(&path(folder)?)).unwrap_or_default() {
        if entry.name.starts_with('.') {
            continue;
        }
        let place = format!("{folder}/{}", entry.name);
        if entry.is_dir {
            own(project, &place, all)?;
            continue;
        }
        let data = project.read(&path(&place)?, MAX_FILE).map_err(refused)?;
        let name = place[OWN.len() + 1..].to_owned();
        all.retain(|(other, _)| *other != name);
        all.push((name, data));
    }
    Ok(())
}

/// A text as a page has it.
fn html(text: &str) -> String {
    let mut out = String::new();
    for sign in text.chars() {
        match sign {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            sign => out.push(sign),
        }
    }
    out
}

/// Puts everything in its place, but looks for no places in what was put there.
fn filled(text: &str, words: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = words.iter().find(|(word, _)| rest.starts_with(word));
        let (word, with) = known.map_or(("{{", "{{"), |(word, with)| (*word, with));
        out.push_str(with);
        rest = &rest[word.len()..];
    }
    out + rest
}

pub(crate) fn web(
    players: &Path,
    mut game: File,
    notices: &[u8],
    about: &Project,
    project: &Arc<dyn Storage>,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    let bad = |_| ExportError::BadPlayer(Target::Web);
    let folder = players.join(PAGE_OF_WEB);
    let folder = folder.parent().ok_or(ExportError::NoPlayer(Target::Web))?;
    let all = files(folder)?;
    let is_look = |name: &str| LOOKS.contains(&name);
    let (mut page, player): (Vec<_>, Vec<_>) = all.into_iter().partition(|(name, _)| is_look(name));
    let mut hash = Sha256::new();
    for (name, data) in &player {
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name);
        hash.update((data.len() as u64).to_le_bytes());
        hash.update(data);
    }
    let engine = format!("engine-{}", short(hash));
    let mut seen = Seen(Sha256::new());
    copy(&mut game, &mut seen, goes_on)?;
    let package = format!("game-{}", short(seen.0));
    let size = game.stream_position()?;
    game.seek(SeekFrom::Start(0))?;
    let parts = size.div_ceil(PART).max(1);

    own(project, OWN, &mut page)?;
    let icon = icon_of(about, project)?;
    let icon = icon.as_ref().map(icon::png).transpose();
    let icon = icon.map_err(ExportError::Icon)?;
    let has_icon = page.iter().any(|(name, _)| name == "icon.png");
    if let Some(icon) = icon.filter(|_| !has_icon) {
        page.push(("icon.png".to_owned(), icon));
    }
    page.sort();

    let names: Vec<_> = (0..parts)
        .map(|part| format!("\"{package}/{part}\""))
        .collect();
    let list = format!("{{ \"size\": {size}, \"parts\": [{}] }}", names.join(", "));
    let words = [
        ("{{name}}", html(&about.name)),
        (
            "{{language}}",
            html(about.languages.first().map_or("en", String::as_str)),
        ),
        ("{{engine}}", engine.clone()),
        ("{{game}}", list),
    ];
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let small = plain().compression_method(CompressionMethod::Deflated);
    for (name, mut data) in page {
        if name == PAGE {
            let text = String::from_utf8(data).map_err(io::Error::other)?;
            if !["{{engine}}", "{{game}}"]
                .iter()
                .all(|word| text.contains(word))
            {
                return Err(ExportError::Page);
            }
            data = filled(&text, &words).into_bytes();
        }
        zip.start_file(name, small).map_err(failed)?;
        zip.write_all(&data)?;
    }
    for (name, data) in player {
        if !goes_on() {
            return Err(ExportError::Stopped);
        }
        let place = RelPath::new(&format!("{engine}/{name}")).map_err(bad)?;
        zip.start_file(place.as_str(), small).map_err(failed)?;
        zip.write_all(&data)?;
    }
    for part in 0..parts {
        zip.start_file(format!("{package}/{part}"), plain())
            .map_err(failed)?;
        copy(&mut (&mut game).take(PART), &mut zip, goes_on)?;
    }
    if !notices.is_empty() {
        zip.start_file(NOTICES, small).map_err(failed)?;
        zip.write_all(notices)?;
    }
    let file = zip.finish().map_err(failed)?;
    Ok(file.into_inner().map_err(io::IntoInnerError::into_error)?)
}

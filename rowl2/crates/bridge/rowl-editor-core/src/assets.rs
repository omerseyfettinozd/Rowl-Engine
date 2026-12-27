//! Pictures, sounds, fonts and scripts of a project, and what uses them.
use std::collections::BTreeMap;
use std::path::Path;

use rowl_game::is_story;
use rowl_platform::{DirStorage, FileErrorKind, RelPath, Storage};
use rowl_schema::ProjectFile;
use rowl_util::slug;
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::json_edit::Step;
use crate::model::{Model, Place};
use crate::work::Work;

const FOLDER: &str = "assets";
/// Longer files than this are no part of a game that anybody could download.
const MAX_ASSET: u64 = 1 << 30;

fn invalid<T>(why: impl Into<String>) -> Result<T, EditError> {
    Err(EditError::Invalid(why.into()))
}

/// What a file is by the ending of its name: `image`, `audio`, `video`, `font`, `script` or
/// `other`.
pub(crate) fn kind_of_name(name: &str) -> &'static str {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" => "image",
        "ogg" | "opus" | "mp3" | "wav" | "flac" => "audio",
        "webm" => "video",
        "ttf" | "otf" | "ttc" => "font",
        "luau" | "lua" => "script",
        _ => "other",
    }
}

/// Whether a Matroska file has a video that the engine can show with a sound that it can play.
/// The names of what they are packed with are near the beginning.
fn is_film(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1 << 16)];
    let has = |name: &[u8]| head.windows(name.len()).any(|there| there == name);
    let others: [&[u8]; 6] = [b"A_AAC", b"A_AC3", b"A_EAC3", b"A_DTS", b"A_PCM", b"A_MPEG"];
    bytes.starts_with(b"\x1a\x45\xdf\xa3") && has(b"V_AV1") && !others.into_iter().any(has)
}

/// The folder and the endings of something that the engine can use, by what is in it. A wrong
/// ending does not matter that way.
fn kind_of_bytes(name: &str, bytes: &[u8]) -> Option<(&'static str, &'static [&'static str])> {
    let riff = |kind: &[u8]| bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(kind);
    let starts = |starts: &[&[u8]]| starts.iter().any(|start| bytes.starts_with(start));
    Some(match () {
        () if starts(&[b"\x89PNG\r\n\x1a\n"]) => ("images", &["png"]),
        () if starts(&[b"\xff\xd8\xff"]) => ("images", &["jpg", "jpeg"]),
        () if riff(b"WEBP") => ("images", &["webp"]),
        () if starts(&[b"OggS"]) => ("audio", &["ogg", "opus"]),
        () if riff(b"WAVE") => ("audio", &["wav"]),
        () if starts(&[b"fLaC"]) => ("audio", &["flac"]),
        () if starts(&[b"ID3", b"\xff\xfb", b"\xff\xfa", b"\xff\xf3", b"\xff\xf2"]) => {
            ("audio", &["mp3"])
        }
        () if is_film(bytes) => ("videos", &["webm"]),
        () if starts(&[b"\0\x01\0\0", b"true"]) => ("fonts", &["ttf"]),
        () if starts(&[b"OTTO"]) => ("fonts", &["otf"]),
        () if starts(&[b"ttcf"]) => ("fonts", &["ttc"]),
        () if starts(&[b"\0asm"]) => ("plugins", &["wasm"]),
        () if kind_of_name(name) == "script" && std::str::from_utf8(bytes).is_ok() => {
            ("scripts", &["luau", "lua"])
        }
        () => return None,
    })
}

/// `images/a.png` of `asset:images/a.png`.
fn path_of(asset: &str) -> Result<&str, EditError> {
    let path = asset.strip_prefix("asset:");
    path.filter(|path| !path.is_empty())
        .ok_or_else(|| EditError::NotFound(format!("the asset {asset:?}")))
}

/// Puts another name in the place of an asset in a script. It counts only as a whole text, so
/// that `a.png` stays when `ba.png` or `a.png.bak` is meant.
fn renamed(code: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(at) = rest.find(from) {
        let (before, after) = (&rest[..at], &rest[at + from.len()..]);
        let start = before.strip_suffix("asset:").unwrap_or(before);
        let whole = start.ends_with(['"', '\'']) && after.starts_with(['"', '\'']);
        out.push_str(before);
        out.push_str(if whole { to } else { from });
        rest = after;
    }
    out + rest
}

/// All files below a folder with their length, hidden ones aside.
fn walk(
    disk: &DirStorage,
    folder: &RelPath,
    all: &mut BTreeMap<String, u64>,
) -> Result<(), EditError> {
    let entries = match disk.list(Some(folder)) {
        Err(error) if error.kind() == FileErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(EditError::File)?,
    };
    for entry in entries {
        // A name that no other system could have is nothing that a game can use.
        let Ok(path) = folder.join(&entry.name) else {
            continue;
        };
        match entry.is_dir {
            _ if entry.name.starts_with('.') => {}
            true => walk(disk, &path, all)?,
            false => {
                all.insert(path.as_str().to_owned(), entry.len);
            }
        }
    }
    Ok(())
}

impl Model {
    /// The files in `assets/` with their length, by the path from there.
    pub(crate) fn assets(&self) -> Result<BTreeMap<String, u64>, EditError> {
        let folder = RelPath::new(FOLDER).map_err(|_| EditError::NotFound(FOLDER.to_owned()))?;
        let mut all = BTreeMap::new();
        walk(&self.disk, &folder, &mut all)?;
        let inside = |path: String| path.strip_prefix("assets/").map(str::to_owned);
        Ok(all
            .into_iter()
            .filter_map(|(path, len)| Some((inside(path)?, len)))
            .collect())
    }

    /// The same for an author, with how often each of them is used.
    pub(crate) fn asset_list(&self) -> Result<Json, EditError> {
        let assets = self.assets()?;
        let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
        self.texts_with("asset:", |_, _, text| {
            let known = text.strip_prefix("asset:");
            let known = known.and_then(|path| assets.get_key_value(path));
            if let Some((path, _)) = known {
                *uses.entry(path).or_default() += 1;
            }
        });
        let fonts = assets.keys();
        let fonts = fonts.filter_map(|path| Some((name_of_font(path)?, path.as_str())));
        // Of two with the same name the game has the first.
        let fonts: BTreeMap<&str, &str> = fonts.rev().collect();
        self.texts_with("font", |_, way, text| {
            for path in fonts_in(way, text)
                .iter()
                .filter_map(|name| fonts.get(name))
            {
                *uses.entry(path).or_default() += 1;
            }
        });
        let list = assets.iter().map(|(path, size)| {
            json!({"asset": format!("asset:{path}"), "kind": kind_of_name(path), "size": size,
                "uses": uses.get(path.as_str()).unwrap_or(&0)})
        });
        Ok(list.collect())
    }

    fn file(&self, path: &str) -> Result<Vec<u8>, EditError> {
        if let Some(bytes) = self.texts.get(path) {
            return Ok(bytes.clone());
        }
        let path = RelPath::new(path).map_err(|_| EditError::NotFound(path.to_owned()))?;
        match self.disk.read(&path, MAX_ASSET) {
            Err(error) if error.kind() == FileErrorKind::NotFound => {
                Err(EditError::NotFound(path.as_str().to_owned()))
            }
            bytes => bytes.map_err(EditError::File),
        }
    }
}

/// What texts call a font: the path of its file in `fonts/` without the ending.
pub(crate) fn name_of_font(path: &str) -> Option<&str> {
    let name = (kind_of_name(path) == "font").then(|| path.strip_prefix("fonts/").unwrap_or(path));
    Some(name?.rsplit_once('.')?.0)
}

const TAG: &str = "<font=";

/// The name in a tag.
fn bare(name: &str) -> &str {
    name.trim().trim_matches('"')
}

/// Whether a text under this name is the name of a font.
fn is_font(way: &[Step]) -> bool {
    let fonts = ["font", "font_family", "speaker_font_family"];
    matches!(way.last(), Some(Step::Key(name)) if fonts.contains(&name.as_str()))
}

/// The names of fonts in a text: all of it, or in tags such as `<font=Hand>`.
pub(crate) fn fonts_in<'a>(way: &[Step], text: &'a str) -> Vec<&'a str> {
    if is_font(way) {
        return vec![text];
    }
    let tags = text.split(TAG).skip(1);
    let names = tags.filter_map(|tag| Some(tag.split_once('>')?.0));
    names.map(bare).collect()
}

/// A file from anywhere on the device.
fn from_outside(path: &str) -> Result<(String, Vec<u8>), EditError> {
    let file = Path::new(path);
    let name = file.file_name().and_then(|name| name.to_str());
    let name = name.ok_or_else(|| EditError::NotFound(format!("{path:?}")))?;
    let length = std::fs::metadata(file).map_or(0, |about| about.len());
    if length > MAX_ASSET {
        return invalid(format!("{name} is too large"));
    }
    match std::fs::read(file) {
        Ok(bytes) => Ok((name.to_owned(), bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(EditError::NotFound(path.to_owned()))
        }
        Err(error) => invalid(format!("{name}: {error}")),
    }
}

impl Work<'_> {
    /// Writes a file that has no form of its own, or takes it away.
    fn put(&mut self, path: &str, bytes: Option<Vec<u8>>) -> Result<(), EditError> {
        RelPath::new(path).map_err(|_| EditError::NotFound(path.to_owned()))?;
        match is_story(path) {
            true => self.write(path, bytes),
            false => {
                self.assets.insert(path.to_owned(), bytes);
                Ok(())
            }
        }
    }

    /// What a file is now, with what this work has done so far.
    fn now(&self, path: &str) -> Result<Vec<u8>, EditError> {
        match self.assets.get(path) {
            Some(Some(bytes)) => Ok(bytes.clone()),
            Some(None) => Err(EditError::NotFound(path.to_owned())),
            None => self.model.file(path),
        }
    }

    /// The paths of all assets with what this work has done so far.
    fn asset_paths(&self) -> Result<BTreeMap<String, u64>, EditError> {
        let mut all = self.model.assets()?;
        let story = self
            .model
            .texts
            .iter()
            .map(|(path, bytes)| (path, Some(bytes)));
        let gone = self
            .before
            .keys()
            .filter(|path| !self.model.texts.contains_key(*path));
        let changed = self
            .assets
            .iter()
            .map(|(path, bytes)| (path, bytes.as_ref()));
        for (path, bytes) in story.chain(gone.map(|path| (path, None))).chain(changed) {
            let Some(path) = path.strip_prefix("assets/") else {
                continue;
            };
            match bytes {
                Some(bytes) => all.insert(path.to_owned(), bytes.len() as u64),
                None => all.remove(path),
            };
        }
        Ok(all)
    }

    /// Takes a file into the project and gives its name there. One that is there already, byte
    /// for byte, is not taken twice.
    pub(crate) fn import(
        &mut self,
        from: &str,
        folder: Option<&str>,
        name: Option<&str>,
    ) -> Result<String, EditError> {
        let (file, bytes) = from_outside(from)?;
        let Some((own, endings)) = kind_of_bytes(&file, &bytes) else {
            return invalid(format!("the engine cannot use {file}"));
        };
        let (stem, ending) = file.rsplit_once('.').unwrap_or((&file, ""));
        let ending = ending.to_ascii_lowercase();
        let ending = endings.iter().find(|known| **known == ending);
        let ending = ending.unwrap_or(&endings[0]);
        let folder = folder.unwrap_or(own).trim_matches('/');
        let folder = if folder.is_empty() { own } else { folder };
        let there = self.asset_paths()?;
        for (path, len) in &there {
            let near = path
                .rsplit_once('/')
                .is_some_and(|(near, _)| near == folder);
            if near && *len == bytes.len() as u64 && self.now(&format!("assets/{path}"))? == bytes {
                return Ok(format!("asset:{path}"));
            }
        }
        let name = slug(name.unwrap_or(stem));
        let first = format!("{folder}/{name}.{ending}");
        let others = (2..).map(|number| format!("{folder}/{name}-{number}.{ending}"));
        let mut names = std::iter::once(first).chain(others);
        // Some systems do not tell large letters from small ones.
        let taken = |name: &String| there.keys().any(|path| path.eq_ignore_ascii_case(name));
        let path = names.find(|name| !taken(name)).unwrap_or_default();
        self.put(&format!("assets/{path}"), Some(bytes))?;
        Ok(format!("asset:{path}"))
    }

    /// Puts another file in the place of an asset, so that everything that uses it shows that.
    pub(crate) fn replace_asset(&mut self, asset: &str, from: &str) -> Result<(), EditError> {
        let path = format!("assets/{}", path_of(asset)?);
        self.now(&path)?;
        let (file, bytes) = from_outside(from)?;
        let kind = kind_of_bytes(&file, &bytes)
            .map(|(_, endings)| kind_of_name(&format!(".{}", endings[0])));
        if kind != Some(kind_of_name(&path)) {
            return invalid(format!("{file} is of another kind than {path}"));
        }
        self.put(&path, Some(bytes))
    }

    /// An asset, or all of a folder when the name ends with a slash, with what other languages
    /// have in its place: `locales/tr/` or nothing, and the name that the project uses.
    fn asset_files(&self, asset: &str) -> Result<Vec<(String, String)>, EditError> {
        let wanted = path_of(asset)?;
        let fits = |path: &str| match wanted.ends_with('/') {
            true => path.starts_with(wanted),
            false => path == wanted,
        };
        let split = |file: String| {
            if fits(&file) {
                return Some((String::new(), file));
            }
            let (language, path) = file.strip_prefix("locales/")?.split_once('/')?;
            fits(path).then(|| (format!("locales/{language}/"), path.to_owned()))
        };
        let files: Vec<_> = self.asset_paths()?.into_keys().filter_map(split).collect();
        match files.is_empty() {
            true => Err(EditError::NotFound(format!("the asset {asset:?}"))),
            false => Ok(files),
        }
    }

    /// Gives an asset or a folder another name, everywhere it is used too.
    pub(crate) fn move_asset(&mut self, from: &str, to: &str) -> Result<(), EditError> {
        let files = self.asset_files(from)?;
        let (from, to) = (path_of(from)?, path_of(to)?);
        if from.ends_with('/') != to.ends_with('/') {
            return invalid("a file can only become a file and a folder a folder");
        }
        if from == to {
            return Ok(());
        }
        if !from.ends_with('/') && kind_of_name(from) != kind_of_name(to) {
            return invalid("the ending has to stay one of the same kind");
        }
        let there = self.asset_paths()?;
        let mut moved = BTreeMap::new();
        for (language, path) in files {
            let own = format!("{to}{}", &path[from.len()..]);
            let new = format!("{language}{own}");
            if there.contains_key(&new) {
                return invalid(format!("there is an asset {new} already"));
            }
            let old = format!("assets/{language}{path}");
            let bytes = self.now(&old)?;
            self.put(&old, None)?;
            self.put(&format!("assets/{new}"), Some(bytes))?;
            moved.insert(path, own);
        }
        let fonts = moved.iter().filter_map(|(old, new)| {
            let new = name_of_font(new).map(str::to_owned);
            Some((name_of_font(old)?.to_owned(), new))
        });
        self.change_fonts(&fonts.collect())?;
        self.change_uses(|asset| moved.get(asset).map(|new| Some(new.clone())))
    }

    /// Takes assets away. What used them uses `to` then, or nothing.
    pub(crate) fn remove_assets(
        &mut self,
        assets: &[String],
        to: Option<&str>,
    ) -> Result<(), EditError> {
        let mut gone = Vec::new();
        for asset in assets {
            let files = self.asset_files(asset)?;
            for (language, path) in files {
                self.put(&format!("assets/{language}{path}"), None)?;
                gone.push(path);
            }
        }
        let to = to.map(path_of).transpose()?;
        if let Some(to) = to {
            self.now(&format!("assets/{to}"))?;
        }
        let there = self.asset_paths()?;
        let fonts = gone.iter().filter_map(|path| name_of_font(path));
        // Another file may have the same name.
        let fonts = fonts.filter(|font| there.keys().all(|path| name_of_font(path) != Some(font)));
        let new = to.and_then(name_of_font).map(str::to_owned);
        let fonts = fonts.map(|font| (font.to_owned(), new.clone()));
        self.change_fonts(&fonts.collect())?;
        self.change_uses(|asset| {
            let gone = gone.iter().any(|gone| gone == asset);
            gone.then(|| to.map(str::to_owned))
        })
    }

    /// Texts that ask for a font by its name ask for another one, or for none.
    fn change_fonts(&mut self, new: &BTreeMap<String, Option<String>>) -> Result<(), EditError> {
        let mut changes: Vec<(Place, Option<String>)> = Vec::new();
        self.model.texts_with("font", |file, way, text| {
            let known = fonts_in(way, text).into_iter();
            let known: Vec<_> = known.filter_map(|name| new.get_key_value(name)).collect();
            let text = match known.first() {
                None => return,
                Some((_, to)) if is_font(way) => (*to).clone(),
                // Without another font it is read in the usual one.
                Some(_) => {
                    let mut pieces = text.split(TAG);
                    let mut out = pieces.next().unwrap_or_default().to_owned();
                    for piece in pieces {
                        let (own, rest) = piece.split_at(piece.find('>').unwrap_or(0));
                        out.push_str(TAG);
                        match new.get(bare(own)) {
                            Some(Some(to)) => out.push_str(&own.replacen(bare(own), to, 1)),
                            _ => out.push_str(own),
                        }
                        out.push_str(rest);
                    }
                    Some(out).filter(|out| out != text)
                }
            };
            if text.is_some() || is_font(way) {
                let (file, way) = (file.to_owned(), way.to_vec());
                changes.push((Place { file, way }, text));
            }
        });
        for (place, new) in changes {
            match new {
                Some(new) => self.set(&place, &new.into())?,
                None => self.unset(&place)?,
            }
        }
        Ok(())
    }

    /// Goes through everything that names an asset. `new` tells what it is called now; `None`
    /// for one that stays, and `Some(None)` for one that is gone.
    fn change_uses(
        &mut self,
        new: impl Fn(&str) -> Option<Option<String>>,
    ) -> Result<(), EditError> {
        let mut changes: Vec<(Place, Option<String>)> = Vec::new();
        self.model.texts_with("asset:", |file, way, text| {
            if let Some(new) = text.strip_prefix("asset:").and_then(&new) {
                let (file, way) = (file.to_owned(), way.to_vec());
                changes.push((Place { file, way }, new));
            }
        });
        // From the end, so that the places of the others stay right.
        for (place, new) in changes.into_iter().rev() {
            match new {
                Some(new) => self.set(&place, &format!("asset:{new}").into())?,
                None if matches!(place.way.last(), Some(Step::Item(_))) => self.unset(&place)?,
                // Not everything can be there without a value.
                None => {
                    let empty = self.set(&place, &Json::Null);
                    empty.or_else(|_| self.unset(&place))?;
                }
            }
        }
        self.change_scripts(|code| {
            let mut code = code.to_owned();
            for old in quoted(&code) {
                if let Some(Some(new)) = new(&old) {
                    code = renamed(&code, &old, &new);
                }
            }
            code
        })
    }

    /// Changes the text of all scripts, also of those inside of scenes.
    pub(crate) fn change_scripts(
        &mut self,
        change: impl Fn(&str) -> String,
    ) -> Result<(), EditError> {
        let mut inside: Vec<(Place, String)> = Vec::new();
        for (file, read) in &self.model.read {
            if !matches!(read, ProjectFile::Scene(_)) {
                continue;
            }
            self.model.texts_in(file, |way, text| {
                if matches!(way.last(), Some(Step::Key(name)) if name == "code") {
                    let new = change(text);
                    if new != text {
                        let (file, way) = (file.clone(), way.to_vec());
                        inside.push((Place { file, way }, new));
                    }
                }
            });
        }
        for (place, code) in inside {
            self.set(&place, &code.into())?;
        }
        let scripts = self.model.texts.iter();
        let scripts = scripts.filter(|(file, _)| kind_of_name(file) == "script");
        let scripts = scripts.filter_map(|(file, bytes)| {
            let old = std::str::from_utf8(bytes).ok()?;
            let new = change(old);
            (new != old).then(|| (file.clone(), new.into_bytes()))
        });
        let scripts: Vec<(String, Vec<u8>)> = scripts.collect();
        for (file, bytes) in scripts {
            self.write(&file, Some(bytes))?;
        }
        Ok(())
    }

    /// Writes a script; a new one is made.
    pub(crate) fn write_script(&mut self, asset: &str, text: String) -> Result<(), EditError> {
        let path = path_of(asset)?;
        if kind_of_name(path) != "script" {
            return invalid(format!("{path} is no script"));
        }
        self.put(&format!("assets/{path}"), Some(text.into_bytes()))
    }
}

/// The names in a script that could be those of assets, without `asset:`.
fn quoted(code: &str) -> Vec<String> {
    let mut names: Vec<String> = code
        .split(['"', '\'', '\n'])
        .filter(|piece| piece.contains('.'))
        .map(|piece| piece.strip_prefix("asset:").unwrap_or(piece).to_owned())
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_by_what_is_in_it() {
        let folder = |name, bytes: &[u8]| kind_of_bytes(name, bytes).map(|(folder, _)| folder);
        for (bytes, expected) in [
            (&b"\x89PNG\r\n\x1a\n..."[..], Some("images")),
            (b"\xff\xd8\xff\xe0", Some("images")),
            (b"RIFF1234WEBPVP8 ", Some("images")),
            (b"RIFF1234WAVEfmt ", Some("audio")),
            (b"RIFF1234AVI ", None),
            (b"RIFF", None),
            (b"OggS", Some("audio")),
            (b"fLaC", Some("audio")),
            (b"ID3\x04", Some("audio")),
            (b"\0\x01\0\0", Some("fonts")),
            (b"OTTO", Some("fonts")),
            (b"GIF89a", None),
            (b"\x1a\x45\xdf\xa3 webm V_AV1 A_OPUS", Some("videos")),
            (b"\x1a\x45\xdf\xa3 webm V_VP9 A_OPUS", None),
            (b"\x1a\x45\xdf\xa3 matroska V_AV1 A_AAC", None),
            (b"", None),
        ] {
            assert_eq!(folder("a.png", bytes), expected, "{bytes:?}");
        }
        assert_eq!(folder("a.luau", b"x()"), Some("scripts"));
        assert_eq!(folder("a.luau", b"\xff"), None);
        assert_eq!(folder("a.txt", b"x()"), None);
    }

    #[test]
    fn only_whole_names_change_in_a_script() {
        let code = r#"show("asset:a.png", 'a.png') -- a.png "ba.png" "a.png.b""#;
        let new = r#"show("asset:c.png", 'c.png') -- a.png "ba.png" "a.png.b""#;
        assert_eq!(renamed(code, "a.png", "c.png"), new);
        assert_eq!(renamed("", "a", "b"), "");
        assert_eq!(quoted(code), [") -- a.png ", "a.png", "a.png.b", "ba.png"]);
    }
}

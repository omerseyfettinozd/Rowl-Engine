//! `notices <file>`: the licenses of everything that is inside of an exported game (K51), or of the
//! editor itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const PLAYERS: [&str; 3] = ["rowl-player", "rowl-player-android", "rowl-setup"];
/// What of ours in Rust is inside of the editor. The players beside it have their own list.
const EDITOR: [&str; 3] = ["rowl-ffi", "rowl-start", "rowl-setup"];
const SYSTEMS: [&str; 4] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-gnu",
    "aarch64-linux-android",
    "x86_64-linux-android",
];
const VENDOR: &str = "vendor";
const NAMES: [&str; 6] = [
    "license",
    "licence",
    "copying",
    "notice",
    "unlicense",
    "third",
];
/// Fonts have theirs under this name, or behind their own.
const FONT: &str = "ofl.txt";
/// Libraries for .NET often only name their license, as nearly all of them have the same.
const MIT: &str = "\
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the \"Software\"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";
/// The fonts of the editor.
const FONTS: &str = "editor/src/Rowl.Editor.UI/Fonts";
/// How deep the source of a library of another language lies in its package.
const DEEP: usize = 4;

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

/// The ids of all packages that end up in these.
fn inside<'a>(all: &'a Value, roots: &[&str]) -> BTreeSet<&'a str> {
    let nodes = list(&all["resolve"], "nodes").iter();
    let nodes: BTreeMap<_, _> = nodes.map(|node| (text(node, "id"), node)).collect();
    let roots = list(all, "packages")
        .iter()
        .filter(|one| roots.contains(&text(one, "name")));
    let mut next: Vec<_> = roots.map(|one| text(one, "id")).collect();
    let mut found = BTreeSet::new();
    while let Some(id) = next.pop() {
        if !found.insert(id) {
            continue;
        }
        let needs = nodes.get(id).map_or(&[][..], |node| list(node, "deps"));
        // Tools and tests stay with us, but libraries in C++ come as packages `…-src` for the build.
        let needs = needs.iter().filter(|one| {
            let mut kinds = list(one, "dep_kinds").iter();
            text(one, "name").ends_with("_src") || kinds.any(|kind| kind["kind"].is_null())
        });
        next.extend(needs.map(|one| text(one, "pkg")));
    }
    found
}

/// The files of a folder that tell a license.
fn licenses(folder: &Path, deep: usize, found: &mut BTreeSet<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let kind = entry.file_type()?;
        if kind.is_dir() && deep > 0 && name != "target" && !name.starts_with('.') {
            licenses(&entry.path(), deep - 1, found)?;
        }
        let code = [".rs", ".py", ".html", ".toml"]
            .iter()
            .any(|end| name.ends_with(end));
        let tells = name.ends_with(FONT) || NAMES.iter().any(|start| name.starts_with(start));
        if kind.is_file() && !code && tells {
            found.insert(entry.path());
        }
    }
    Ok(())
}

/// Which words belong to whom. Many share a text, word for word.
#[derive(Default)]
struct Notices {
    lines: String,
    texts: BTreeMap<String, BTreeSet<String>>,
}

impl Notices {
    fn text(&mut self, words: &str, whose: &str) {
        let words = words.replace("\r\n", "\n");
        let words = words.trim_start_matches('\u{feff}').trim().to_owned();
        self.texts
            .entry(words)
            .or_default()
            .insert(whose.to_owned());
    }

    /// Takes all that lies in a folder. Tells whether there was anything.
    fn folder(&mut self, folder: &Path, deep: usize, whose: &str) -> Result<bool, String> {
        let mut files = BTreeSet::new();
        licenses(folder, deep, &mut files).map_err(|error| format!("{whose}: {error}"))?;
        for file in &files {
            let bytes = fs::read(file).map_err(|error| error.to_string())?;
            self.text(&String::from_utf8_lossy(&bytes), whose);
        }
        Ok(!files.is_empty())
    }

    /// What is written in Rust. Tells how many packages there are.
    fn rust(&mut self, roots: &[&str]) -> Result<usize, String> {
        let done = Command::new("cargo")
            .args(["metadata", "--format-version", "1", "--locked"])
            .args(SYSTEMS.map(|system| format!("--filter-platform={system}")))
            .output()
            .map_err(|error| error.to_string())?;
        if !done.status.success() {
            return Err(String::from_utf8_lossy(&done.stderr).into_owned());
        }
        let all: Value = serde_json::from_slice(&done.stdout).map_err(|error| error.to_string())?;
        let ids = inside(&all, roots);
        let packages = list(&all, "packages").iter();
        for package in packages.filter(|one| ids.contains(text(one, "id"))) {
            let name = format!("{} {}", text(package, "name"), text(package, "version"));
            // Those without a source are the engine itself.
            if !package["source"].is_null() {
                let (license, place) = (text(package, "license"), text(package, "repository"));
                let authors: Vec<_> = list(package, "authors")
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let authors = authors.join(", ");
                self.lines += &format!("{name}: {license}  {place}  {authors}\n");
            }
            let folder = Path::new(text(package, "manifest_path")).parent();
            self.folder(folder.ok_or("a package without a folder")?, DEEP, &name)?;
        }
        // What lies in the repository itself.
        let mut files = BTreeSet::new();
        licenses(Path::new(VENDOR), DEEP, &mut files)
            .map_err(|error| format!("{VENDOR}: {error}"))?;
        for file in files {
            let words = fs::read_to_string(&file).map_err(|error| error.to_string())?;
            let place = file.strip_prefix(VENDOR).unwrap_or(&file).parent();
            self.text(&words, &place.unwrap_or(&file).display().to_string());
        }
        Ok(ids.len())
    }

    /// A library or a part of .NET that was unpacked there.
    fn package(&mut self, name: &str, folder: &Path) -> Result<(), String> {
        let about = fs::read_dir(folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|file| file.extension().is_some_and(|end| end == "nuspec"))
            .ok_or_else(|| format!("{name} does not tell what it is"))?;
        let about = fs::read(about).map_err(|error| error.to_string())?;
        let about = String::from_utf8_lossy(&about);
        let named = tag(&about, "license").filter(|(about, _)| about.contains("expression"));
        let named = named.map_or("", |(_, name)| name);
        let owner = ["copyright", "authors"].iter();
        let mut owner = owner.filter_map(|name| Some(tag(&about, name)?.1));
        let owner = owner.find(|owner| !owner.is_empty()).unwrap_or_default();
        let place = tag(&about, "projectUrl").map_or("", |(_, place)| place);
        let plain = |xml: &str| {
            let signs = [
                ("&lt;", "<"),
                ("&gt;", ">"),
                ("&quot;", "\""),
                ("&amp;", "&"),
            ];
            signs
                .iter()
                .fold(xml.to_owned(), |text, (from, to)| text.replace(from, to))
        };
        let (owner, place) = (plain(owner), plain(place));
        self.lines += &format!("{name}: {named}  {place}  {owner}\n");
        if self.folder(folder, 0, name)? {
            return Ok(());
        }
        if named != "MIT" || owner.is_empty() {
            return Err(format!("{name} has no license with it: {named:?}"));
        }
        self.text(&format!("{owner}\n\n{MIT}"), name);
        Ok(())
    }

    fn write(&self, target: &Path, about: &str) -> Result<(), String> {
        let line = "-".repeat(80);
        let mut out = format!(
            "{about} It contains parts of these programs:\n\n{}",
            self.lines
        );
        for (license, users) in &self.texts {
            let users: Vec<_> = users.iter().map(String::as_str).collect();
            out += &format!("\n{line}\n{}\n{line}\n\n{license}\n", users.join(", "));
        }
        fs::write(target, out).map_err(|error| format!("{}: {error}", target.display()))
    }
}

/// The attributes and the words of the first element with this name.
fn tag<'a>(xml: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    let open = format!("<{name}");
    let mut rest = xml;
    loop {
        rest = &rest[rest.find(&open)? + open.len()..];
        // `<license` is also how `<licenseUrl>` begins.
        if rest.starts_with(['>', ' ']) {
            let (about, rest) = rest.split_once('>')?;
            // One without words ends where it begins.
            if about.ends_with('/') {
                return Some((about, ""));
            }
            return Some((about, rest.split_once("</")?.0.trim()));
        }
    }
}

/// The libraries for .NET that a program needs, each as its name and version: from its
/// `….deps.json`, or from a lock file.
fn libraries(all: &Value) -> BTreeSet<(String, String)> {
    let known = all["libraries"].as_object().into_iter().flatten();
    let known = known
        .filter(|(_, about)| text(about, "type") != "project")
        .filter_map(|(name, _)| name.split_once('/'));
    let locked = all["dependencies"].as_object().into_iter().flatten();
    let locked = locked.flat_map(|(_, all)| all.as_object().into_iter().flatten());
    let locked = locked.filter(|(_, about)| text(about, "type") != "Project");
    let locked = locked.map(|(name, about)| (name.as_str(), text(about, "resolved")));
    known
        .chain(locked)
        .map(|(name, version)| {
            let name = name.trim_start_matches("runtimepack.");
            (name.to_owned(), version.to_owned())
        })
        .collect()
}

/// Writes down what is inside of a game. Tells how many packages there are.
pub fn game(target: &Path) -> Result<usize, String> {
    let mut notices = Notices::default();
    let count = notices.rust(&PLAYERS)?;
    notices.write(target, "This game was made with Rowl Engine.")?;
    Ok(count)
}

/// Writes down what is inside of the editor. `needs` tells its libraries (see [`libraries`]), and
/// `parts` are folders with parts of .NET that are not among them.
pub fn editor(target: &Path, needs: &Path, parts: &[PathBuf]) -> Result<usize, String> {
    let mut notices = Notices::default();
    let count = notices.rust(&EDITOR)?;
    notices.folder(Path::new(FONTS), 0, "Fonts of the editor")?;
    let all = fs::read(needs).map_err(|error| format!("{}: {error}", needs.display()))?;
    let all: Value = serde_json::from_slice(&all).map_err(|error| error.to_string())?;
    let libraries = libraries(&all);
    if libraries.is_empty() {
        return Err(format!("{} names no libraries", needs.display()));
    }
    let home = std::env::var_os("NUGET_PACKAGES").map(PathBuf::from);
    let home = home.or_else(|| Some(std::env::home_dir()?.join(".nuget/packages")));
    let home = home.ok_or("nobody knows where the libraries for .NET are")?;
    for (name, version) in &libraries {
        let folder = home.join(name.to_lowercase()).join(version.to_lowercase());
        notices.package(&format!("{name} {version}"), &folder)?;
    }
    for part in parts {
        let mut names = part.iter().rev().map(|name| name.to_string_lossy());
        let version = names.next().unwrap_or_default();
        notices.package(
            &format!("{} {version}", names.next().unwrap_or_default()),
            part,
        )?;
    }
    notices.write(target, "This is the editor of Rowl Engine.")?;
    Ok(count + libraries.len() + parts.len())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{libraries, tag};

    #[test]
    fn libraries_are_found_in_both_kinds_of_files() {
        let one = |name: &str, version: &str| (name.to_owned(), version.to_owned());
        let deps = json!({"libraries": {
            "rowl-editor/1.0": {"type": "project"},
            "Avalonia/12.2.2": {"type": "package"},
            "runtimepack.Microsoft.NETCore.App.Runtime.linux-x64/10.0.16": {"type": "runtimepack"},
        }});
        assert_eq!(
            libraries(&deps).into_iter().collect::<Vec<_>>(),
            [
                one("Avalonia", "12.2.2"),
                one("Microsoft.NETCore.App.Runtime.linux-x64", "10.0.16")
            ]
        );
        let lock = json!({"version": 2, "dependencies": {
            "net10.0": {"Avalonia": {"type": "Direct", "resolved": "12.2.2"},
                "rowl.bridge": {"type": "Project"}},
            "net10.0/win-x64": {"SkiaSharp": {"type": "Transitive", "resolved": "3.119.4"}},
        }});
        assert_eq!(
            libraries(&lock).into_iter().collect::<Vec<_>>(),
            [one("Avalonia", "12.2.2"), one("SkiaSharp", "3.119.4")]
        );
    }

    #[test]
    fn a_license_is_not_its_address() {
        let xml = "<licenseUrl>https://a</licenseUrl><license type=\"expression\"> MIT </license>";
        assert_eq!(tag(xml, "license"), Some((" type=\"expression\"", "MIT")));
        assert_eq!(tag(xml, "copyright"), None);
        let empty = "<copyright /><authors>A</authors>";
        assert_eq!(tag(empty, "copyright"), Some((" /", "")));
    }
}

//! `notices <file>`: the licenses of everything that is inside of an exported game (K51).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const PLAYERS: [&str; 3] = ["rowl-player", "rowl-player-android", "rowl-setup"];
const SYSTEMS: [&str; 4] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-gnu",
    "aarch64-linux-android",
    "x86_64-linux-android",
];
const VENDOR: &str = "vendor";
const NAMES: [&str; 5] = ["license", "licence", "copying", "notice", "unlicense"];
/// How deep the source of a library of another language lies in its package.
const DEEP: usize = 4;

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

/// The ids of all packages that end up in a player.
fn inside(all: &Value) -> BTreeSet<&str> {
    let nodes = list(&all["resolve"], "nodes").iter();
    let nodes: BTreeMap<_, _> = nodes.map(|node| (text(node, "id"), node)).collect();
    let players = list(all, "packages").iter();
    let players = players.filter(|one| PLAYERS.contains(&text(one, "name")));
    let mut next: Vec<_> = players.map(|one| text(one, "id")).collect();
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
        if kind.is_file() && !code && NAMES.iter().any(|start| name.starts_with(start)) {
            found.insert(entry.path());
        }
    }
    Ok(())
}

/// Writes them down. Tells how many packages there are.
pub fn run(target: &Path) -> Result<usize, String> {
    let done = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--locked"])
        .args(SYSTEMS.map(|system| format!("--filter-platform={system}")))
        .output()
        .map_err(|error| error.to_string())?;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into_owned());
    }
    let all: Value = serde_json::from_slice(&done.stdout).map_err(|error| error.to_string())?;
    let ids = inside(&all);
    // Many share a text, word for word.
    let mut texts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut lines = String::new();
    let packages = list(&all, "packages").iter();
    let packages: Vec<_> = packages
        .filter(|one| ids.contains(text(one, "id")))
        .collect();
    for package in &packages {
        let name = format!("{} {}", text(package, "name"), text(package, "version"));
        // Those without a source are the engine itself.
        let own = package["source"].is_null();
        if !own {
            let (license, place) = (text(package, "license"), text(package, "repository"));
            let authors: Vec<_> = list(package, "authors")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let authors = authors.join(", ");
            lines += &format!("{name}: {license}  {place}  {authors}\n");
        }
        let folder = Path::new(text(package, "manifest_path")).parent();
        let mut files = BTreeSet::new();
        licenses(
            folder.ok_or("a package without a folder")?,
            DEEP,
            &mut files,
        )
        .map_err(|error| format!("{name}: {error}"))?;
        for file in files {
            let bytes = fs::read(&file).map_err(|error| error.to_string())?;
            let license = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            texts
                .entry(license.trim().to_owned())
                .or_default()
                .insert(name.clone());
        }
    }
    // What lies in the repository itself.
    let mut files = BTreeSet::new();
    licenses(Path::new(VENDOR), DEEP, &mut files).map_err(|error| format!("{VENDOR}: {error}"))?;
    for file in files {
        let license = fs::read_to_string(&file).map_err(|error| error.to_string())?;
        let place = file.strip_prefix(VENDOR).unwrap_or(&file).parent();
        let name = place.unwrap_or(&file).display().to_string();
        texts
            .entry(license.trim().to_owned())
            .or_default()
            .insert(name);
    }
    let line = "-".repeat(80);
    let mut out = format!(
        "This game was made with Rowl Engine. It contains parts of these programs:\n\n{lines}"
    );
    for (license, users) in &texts {
        let users: Vec<_> = users.iter().map(String::as_str).collect();
        out += &format!("\n{line}\n{}\n{line}\n\n{license}\n", users.join(", "));
    }
    fs::write(target, out).map_err(|error| format!("{}: {error}", target.display()))?;
    Ok(packages.len())
}

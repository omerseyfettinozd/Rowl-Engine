//! Rule 6: a library that belongs to one crate must not show in that crate's public API, or
//! everyone who uses the crate depends on the library after all.

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::layers;

/// Returns the violations, one per line, and the number of crates checked.
pub fn run() -> Result<(Vec<String>, usize), String> {
    let root = layers::default_root()?;
    let owners = layers::owners(&root)?;
    let mut lines = Vec::new();
    for (library, owner) in &owners {
        let api = describe(&root, owner)?;
        for leak in leaks(&api, library)? {
            lines.push(format!("rule 6: {owner}: public API shows {leak}"));
        }
    }
    Ok((lines, owners.len()))
}

/// The public API as rustdoc describes it in JSON.
fn describe(root: &Path, name: &str) -> Result<Value, String> {
    let target = root.join("target/api");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let done = Command::new(cargo)
        .current_dir(root)
        .args(["rustdoc", "--locked", "--quiet", "--lib", "--package", name])
        .arg("--target-dir")
        .arg(&target)
        .args(["--", "-Z", "unstable-options", "--output-format", "json"])
        // The pinned toolchain is a stable one, and this output is not stable yet.
        .env("RUSTC_BOOTSTRAP", "1")
        .status()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if !done.success() {
        return Err(format!("rustdoc failed for {name}"));
    }
    let file = target.join("doc").join(name.replace('-', "_") + ".json");
    let text = fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    serde_json::from_slice(&text).map_err(|error| format!("{}: {error}", file.display()))
}

/// The items of `library`, or of its own companion crates, that `api` refers to.
fn leaks(api: &Value, library: &str) -> Result<BTreeSet<String>, String> {
    let part = |name: &str| api[name].as_object().ok_or(format!("rustdoc: no `{name}`"));
    let family = library.split(['_', '-']).next().unwrap_or(library);
    let foreign = |id: &Value| {
        let path = &api["paths"][id.to_string()];
        let krate = &api["external_crates"][path["crate_id"].to_string()]["name"];
        let words = krate.as_str()?.split('_').next()?;
        (words == family).then(|| {
            let names = path["path"].as_array().into_iter().flatten();
            names
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("::")
        })
    };
    let mut found = BTreeSet::new();
    let mut checked = 0;
    for item in part("index")?.values() {
        let inner = &item["inner"];
        let implementation = &inner["impl"];
        // Traits that a library implements for every type there is are not ours to avoid.
        if item["crate_id"] != api["index"][api["root"].to_string()]["crate_id"]
            || !implementation["blanket_impl"].is_null()
        {
            continue;
        }
        checked += 1;
        let mut open = vec![inner];
        while let Some(value) = open.pop() {
            match value {
                Value::Array(values) => open.extend(values),
                Value::Object(fields) => {
                    if let Some(name) = fields.get("id").and_then(foreign) {
                        found.insert(name);
                    }
                    open.extend(fields.values());
                }
                _ => {}
            }
        }
    }
    if checked < 2 {
        return Err("rustdoc: the API is empty".to_owned());
    }
    Ok(found)
}

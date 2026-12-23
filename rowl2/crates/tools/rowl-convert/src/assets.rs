use std::collections::BTreeSet;

use rowl_schema::Value;

use crate::fields::Fields;
use crate::report::Report;

/// Whether `path` stays inside the folder it is joined to, on every platform.
pub(crate) fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', '\0', ':'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The place under `assets/` of a path under the old `Assets/`: the top folder is lower case.
pub(crate) fn asset_name(rest: &str) -> String {
    match rest.split_once('/') {
        Some((top, tail)) => format!("{}/{tail}", top.to_lowercase()),
        None => rest.to_owned(),
    }
}

/// The asset files of the old project, by their new names.
#[derive(Default)]
pub(crate) struct Assets {
    names: BTreeSet<String>,
    /// What the script files say.
    pub(crate) scripts: Vec<String>,
}

impl Assets {
    pub(crate) fn add(&mut self, rest: &str, bytes: &[u8]) {
        self.names.insert(asset_name(rest));
        if rest.ends_with(".lua") {
            let text = String::from_utf8_lossy(bytes);
            self.scripts.push(text.into_owned());
        }
    }

    /// The new name of the file the old engine would have loaded for `old`, looking where it
    /// looked: as written, in the folder of its kind, then by its bare name.
    fn find(&self, old: &str, folder: &str) -> Option<&String> {
        let written = old.strip_prefix("Assets/").unwrap_or(old);
        let bare = written.rsplit('/').next().unwrap_or(written);
        [
            written.to_owned(),
            format!("{folder}/{written}"),
            format!("{folder}/{bare}"),
            bare.to_owned(),
        ]
        .iter()
        .find_map(|candidate| self.names.get(&asset_name(candidate)))
    }

    /// `asset:…` for an old reference, or `null` for none.
    pub(crate) fn reference(
        &self,
        report: &mut Report,
        fields: &Fields,
        key: &str,
        old: Option<String>,
        folder: &str,
    ) -> Value {
        let Some(old) = old.filter(|old| !old.is_empty()) else {
            return Value::Null;
        };
        if !safe_path(&old) {
            let message = format!("path leaves the project, reference removed: {old}");
            fields.warn(report, key, message);
            return Value::Null;
        }
        let name = match self.find(&old, folder) {
            Some(name) => name.clone(),
            None => {
                let message = format!("file not found, reference kept: {old}");
                fields.warn(report, key, message);
                let written = old.strip_prefix("Assets/").unwrap_or(&old);
                if written.contains('/') {
                    asset_name(written)
                } else {
                    format!("{folder}/{written}")
                }
            }
        };
        Value::Text(format!("asset:{name}"))
    }
}

/// Refuses two old files that would become one.
pub(crate) fn claim(taken: &mut BTreeSet<String>, path: &str) -> bool {
    taken.insert(path.to_lowercase())
}

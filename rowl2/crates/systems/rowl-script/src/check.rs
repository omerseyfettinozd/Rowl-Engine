//! What can be said about a script before it runs.
use std::collections::BTreeMap;

use mlua::chunk::Compiler;
use mlua::{Error, Table};

use crate::luau::{CHANNELS, LuauScripts, MOMENTS, SOUND, tell};

/// What is in `rowl` for scripts of scenes.
pub const ROWL: [&str; 9] = [
    "var_get", "var_set", "get", "set", "play", "stop", "on", "call", "scene",
];

/// Why a text is no script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    /// Counted from one.
    pub line: usize,
    /// For the author, without the line.
    pub what: String,
}

fn compile(source: &str) -> Option<Mistake> {
    let error = Compiler::new().compile(source).err()?;
    let text = match error {
        Error::SyntaxError { message, .. } => message,
        other => tell(&other),
    };
    // It says `3: what is wrong`.
    let place = text.trim_start_matches(':').split_once(':');
    let place =
        place.and_then(|(line, what)| Some((line.trim().parse().ok()?, what.trim().to_owned())));
    let (line, what) = place.unwrap_or((1, text.clone()));
    Some(Mistake { line, what })
}

/// What Luau does not understand in a script.
pub fn check(source: &str) -> Option<Mistake> {
    compile(source)
}

/// The same for a condition, which is one expression.
pub fn check_condition(source: &str) -> Option<Mistake> {
    // Only a single expression is right both with and without the parentheses.
    let texts = [format!("return {source}\n"), format!("return ({source}\n)")];
    texts.iter().find_map(|text| compile(text))
}

/// Everything that has a name for scripts: the functions of `rowl`, the `moments` that `rowl.on`
/// knows, the `channels` and the `sound` fields of `rowl.play`, and what Luau brings, with the
/// functions that stand alone under an empty name.
pub fn names() -> Result<BTreeMap<String, Vec<String>>, String> {
    let own = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::from([
        ("rowl".to_owned(), own(&ROWL)),
        ("moments".to_owned(), own(&MOMENTS)),
        ("channels".to_owned(), own(&CHANNELS)),
        ("sound".to_owned(), own(&SOUND.map(|(name, _)| name))),
    ]);
    let scripts = LuauScripts::new(crate::Limits::default(), |_| Err(String::new()))?;
    let read = |table: &Table| -> mlua::Result<Vec<(String, mlua::Value)>> {
        let pairs = table.pairs::<String, mlua::Value>();
        let mut pairs = pairs.collect::<mlua::Result<Vec<_>>>()?;
        pairs.sort_by(|one, other| one.0.cmp(&other.0));
        Ok(pairs)
    };
    scripts.with_globals(|globals| {
        for (name, value) in read(globals)? {
            match value {
                mlua::Value::Table(library) if name != "_G" => {
                    let inside = read(&library)?.into_iter().map(|(name, _)| name);
                    // It is only there to say why it cannot be used.
                    let inside = inside.filter(|name| name != "randomseed");
                    all.insert(name, inside.collect());
                }
                mlua::Value::Function(_) => all.entry(String::new()).or_default().push(name),
                _ => {}
            }
        }
        Ok(())
    })?;
    Ok(all)
}

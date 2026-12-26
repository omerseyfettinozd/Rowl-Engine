//! What can be said about a script before it runs.
use std::collections::BTreeMap;
use std::fmt::Write;

use mlua::chunk::Compiler;
use mlua::{Error, Table};
use rowl_schema::VarOp;

use crate::luau::{CHANNELS, Kind, LuauScripts, MOMENTS, SOUND, tell};

/// What is in `rowl` for scripts, each with its Luau type. `Change`, `Sound`, `Stop` and `Event` are in
/// [`definitions`]. Whoever changes one also changes `api/rowl-api.json`.
pub const ROWL: [(&str, &str); 10] = [
    ("var_get", "(name: string) -> any"),
    ("var_set", "(name: string, value: any) -> ()"),
    (
        "var_change",
        "(name: string, how: Change, value: any?, key: string?) -> ()",
    ),
    ("get", "(object: string, field: string) -> any"),
    (
        "set",
        "(object: string, field: string, value: any, seconds: number?, easing: string?) -> ()",
    ),
    ("play", "(sound: string, more: Sound?) -> ()"),
    ("stop", "(channel: Channel, more: Stop?) -> ()"),
    (
        "on",
        "(moment: Moment, handler: (event: Event) -> ()) -> ()",
    ),
    ("call", "(name: string, ...any) -> any"),
    ("scene", "string"),
];

/// Functions that a script may have; the engine calls them by themselves.
pub const HANDLERS: [(&str, &str); 4] = [
    ("on_enter", "(line: number) -> ()"),
    ("on_line", "(line: number) -> ()"),
    ("on_choice", "(option: number, id: string) -> ()"),
    ("on_exit", "(line: number) -> ()"),
];

/// Functions of the engine that stand alone.
pub const ALONE: [(&str, &str); 1] = [("has", "(all: any, one: any) -> boolean")];

fn type_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "string",
        Kind::Number | Kind::Whole => "number",
        Kind::Truth => "boolean",
    }
}

/// The types of everything that the engine gives to scripts, as `luau-lsp` reads them.
pub fn definitions() -> String {
    let either = |names: &[&str]| {
        let names: Vec<_> = names.iter().map(|name| format!("\"{name}\"")).collect();
        names.join(" | ")
    };
    let mut text = String::from(
        "--!strict\n-- Written by the engine: ROWL_BLESS=1 cargo test -p rowl-stage --test api\n",
    );
    // Writing to a string cannot fail.
    let _ = writeln!(text, "type Moment = {}", either(&MOMENTS));
    let _ = writeln!(text, "type Channel = {}", either(&CHANNELS));
    let changes = VarOp::ALL.map(|(name, _)| name);
    let _ = writeln!(text, "type Change = {}", either(&changes));
    let _ = writeln!(text, "type Sound = {{");
    for (name, kind) in SOUND {
        let kind = if name == "channel" {
            "Channel"
        } else {
            type_name(kind)
        };
        let _ = writeln!(text, "    {name}: {kind}?,");
    }
    text += "}\ntype Stop = { seconds: number?, bed: string? }\n";
    text += "type Event = { name: Moment, line: number, option: number?, id: string? }\n\n";
    text += "declare rowl: {\n";
    for (name, kind) in ROWL {
        let _ = writeln!(text, "    {name}: {kind},");
    }
    text += "}\n\n";
    for (name, kind) in ALONE {
        // A function that is declared has a colon where a type has an arrow.
        let _ = writeln!(
            text,
            "declare function {name}{}",
            kind.replace(" -> ", ": ")
        );
    }
    text
}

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

/// What Luau makes of a script, without the numbers of its lines as far as they do not matter.
/// Two scripts on a single line that give the same do the same.
pub fn compiled(source: &str) -> Option<Vec<u8>> {
    Compiler::new().set_debug_level(0).compile(source).ok()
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
/// knows, the `channels` and the `sound` fields of `rowl.play`, the `signatures` of `rowl` in
/// the same order, and what Luau brings, with the functions that stand alone under an empty name.
pub fn names() -> Result<BTreeMap<String, Vec<String>>, String> {
    let own = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::from([
        ("rowl".to_owned(), own(&ROWL.map(|(name, _)| name))),
        (
            "signatures".to_owned(),
            ROWL.iter().map(|(_, kind)| (*kind).to_owned()).collect(),
        ),
        ("moments".to_owned(), own(&MOMENTS)),
        ("channels".to_owned(), own(&CHANNELS)),
        ("changes".to_owned(), own(&VarOp::ALL.map(|(name, _)| name))),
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

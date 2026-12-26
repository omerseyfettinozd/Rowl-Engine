use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use mlua::chunk::ChunkMode;
use mlua::{Error, Function, Lua, LuaOptions, MultiValue, StdLib, Table, VmState};
use rowl_schema::{Value, VarOp};
use rowl_story::{Pace, SceneScript, ScriptHost, ScriptMoment, StoryScripts};
use web_time::Instant;

/// Longer scripts are refused: the compiler does not count against [`Limits`].
const MAX_SOURCE: usize = 1 << 20;
/// Bytes of source text whose compiled code is kept.
const MAX_COMPILED: usize = 8 << 20;
/// Luau interrupts itself at every call and turn of a loop.
const MIN_INTERRUPTS: u32 = 1_000;
const MAX_DEPTH: usize = 32;
const MAX_VALUES: usize = 100_000;
const MAX_TEXT: usize = 16 << 20;
const MAX_ERROR: usize = 1_000;
const MAX_PRINT: usize = 4_096;
const MAX_PRINTS: usize = 1_000;

/// The same as in [`rowl_story::Condition`].
const HAS: &str = r#"
return function(place, wanted)
    if type(place) ~= "table" then error("`has` needs a list or a map", 0) end
    for _, item in ipairs(place) do if item == wanted then return true end end
    return type(wanted) == "string" and place[wanted] ~= nil
end"#;

/// What `rowl.on` listens to.
pub(crate) const MOMENTS: [&str; 4] = ["enter", "line", "choice", "exit"];
/// Where a sound can be heard.
pub(crate) const CHANNELS: [&str; 5] = ["sound", "music", "ambience", "voice", "ui"];
/// What can be said about a sound, and the kind of value it needs.
pub(crate) const SOUND: [(&str, Kind); 9] = [
    ("channel", Kind::Text),
    ("bed", Kind::Text),
    ("filter", Kind::Text),
    ("gain", Kind::Number),
    ("pitch", Kind::Number),
    ("delay", Kind::Number),
    ("seconds", Kind::Number),
    ("slot", Kind::Whole),
    ("loop", Kind::Truth),
];

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Text,
    Number,
    Whole,
    Truth,
}

/// How much a call may take.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Time of one call. A script that does little gets ten times as much, because then it was
    /// the computer that was busy and not the script.
    pub time: Duration,
    /// Bytes of everything the scripts hold.
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_millis(5),
            memory: 64 << 20,
        }
    }
}

type Load = dyn Fn(&str) -> Result<String, String> + Send + Sync;
type Plugin = dyn Fn(&str, &[Value]) -> Result<Value, String> + Send + Sync;

/// Runs scripts in Luau, one at a time and each in a world of its own.
pub struct LuauScripts {
    vm: Mutex<Vm>,
    watch: Arc<Watch>,
    prints: Arc<Mutex<Vec<String>>>,
    load: Box<Load>,
    memory: usize,
    plugin: Option<Box<Plugin>>,
    /// Those of mods, each by the id of its mod. What one of them does to its engine is felt by
    /// nobody else.
    mods: BTreeMap<String, LuauScripts>,
}

impl fmt::Debug for LuauScripts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LuauScripts").finish_non_exhaustive()
    }
}

struct Vm {
    lua: Lua,
    /// Read-only, as is everything in it.
    globals: Table,
    /// By name and source.
    compiled: HashMap<(String, String), Function>,
    compiled_bytes: usize,
    /// Texts of the files read so far.
    files: BTreeMap<String, Arc<str>>,
}

/// Stops calls that take too long.
struct Watch {
    limit: Duration,
    epoch: Instant,
    /// Start of the call, in nanoseconds since `epoch`.
    start: AtomicU64,
    interrupts: AtomicU32,
    /// Why the call was stopped. A script that catches the error is stopped all the same.
    stopped: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn cut(text: &str, max: usize) -> &str {
    &text[..text.floor_char_boundary(max)]
}

/// `text` with the line of the script that is running, if there is one at this level.
fn at_line(lua: &Lua, level: usize, text: &str) -> Error {
    let place = lua.inspect_stack(level, |frame| {
        let chunk = frame.source().short_src?.into_owned();
        Some(format!("{chunk}:{}: ", frame.current_line()?))
    });
    Error::RuntimeError(place.flatten().unwrap_or_default() + text)
}

impl Watch {
    fn begin(&self) {
        let now = u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.start.store(now, Ordering::Relaxed);
        self.interrupts.store(0, Ordering::Relaxed);
        *lock(&self.stopped) = None;
    }

    /// The error if the time is up. `level` is where the script is on the stack.
    fn check(&self, lua: &Lua, level: usize) -> mlua::Result<()> {
        let count = self.interrupts.fetch_add(1, Ordering::Relaxed);
        let start = Duration::from_nanos(self.start.load(Ordering::Relaxed));
        let time = self.epoch.elapsed().saturating_sub(start);
        if time <= self.limit || (count < MIN_INTERRUPTS && time <= self.limit.saturating_mul(10)) {
            return Ok(());
        }
        let mut stopped = lock(&self.stopped);
        let why =
            stopped.get_or_insert_with(|| tell(&at_line(lua, level, "the script took too long")));
        Err(Error::RuntimeError(why.clone()))
    }
}

/// An error in one line for the author.
pub(crate) fn tell(error: &Error) -> String {
    let text = match error {
        Error::CallbackError { cause, .. } | Error::WithContext { cause, .. } => {
            return tell(cause);
        }
        Error::RuntimeError(text)
        | Error::MemoryError(text)
        | Error::SyntaxError { message: text, .. } => text.clone(),
        other => other.to_string(),
    };
    let text = text.split("\nstack traceback:").next().unwrap_or_default();
    let text = text.trim().replace(['\n', '\r'], " ");
    if text.is_empty() {
        "an error without a text".to_owned()
    } else {
        cut(&text, MAX_ERROR).to_owned()
    }
}

/// How much of a value was read. Tables may hold themselves, or the same table many times.
#[derive(Default)]
struct Read {
    values: usize,
    text: usize,
}

impl Read {
    fn text(&mut self, text: &mlua::LuaString) -> Result<String, &'static str> {
        let bytes = text.as_bytes();
        self.text += bytes.len();
        if self.text > MAX_TEXT {
            return Err("the value is too large");
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| "the text is not UTF-8")?;
        Ok(text.to_owned())
    }

    #[allow(clippy::cast_possible_truncation, reason = "whole and in range")]
    fn value(&mut self, value: &mlua::Value, depth: usize) -> Result<Value, &'static str> {
        self.values += 1;
        if self.values > MAX_VALUES || depth > MAX_DEPTH {
            return Err("the value is too large, or a table holds itself");
        }
        Ok(match value {
            mlua::Value::Nil => Value::Null,
            mlua::Value::Boolean(value) => Value::Bool(*value),
            // Luau has one kind of numbers; `mlua` gives whole ones as either.
            #[allow(clippy::useless_conversion, reason = "it is short in browsers")]
            mlua::Value::Integer(number) => Value::Int((*number).into()),
            mlua::Value::Number(number) if !number.is_finite() => {
                return Err("the number is not finite");
            }
            // The same numbers count as whole everywhere, however long an integer is there.
            mlua::Value::Number(number)
                if number.fract() == 0.0 && (-(2f64.powi(63))..2f64.powi(63)).contains(number) =>
            {
                Value::Int(*number as i64)
            }
            mlua::Value::Number(number) => Value::Float(*number),
            mlua::Value::String(text) => Value::Text(self.text(text)?),
            mlua::Value::Table(table) => self.table(table, depth + 1)?,
            _ => return Err("only numbers, texts, booleans and tables can be kept"),
        })
    }

    fn table(&mut self, table: &Table, depth: usize) -> Result<Value, &'static str> {
        const KEYS: &str = "the keys of a table have to be 1, 2, 3... or all texts";
        let (mut list, mut map) = (BTreeMap::new(), BTreeMap::new());
        for pair in table.pairs::<mlua::Value, mlua::Value>() {
            let (key, value) = pair.map_err(|_| "the table cannot be read")?;
            let value = self.value(&value, depth)?;
            match self.value(&key, depth)? {
                Value::Int(at) => drop(list.insert(at, value)),
                Value::Text(key) => drop(map.insert(key, value)),
                _ => return Err(KEYS),
            }
        }
        let in_order = (1..).zip(list.keys()).all(|(at, key)| at == *key);
        match (list.is_empty(), map.is_empty()) {
            (true, false) => Ok(Value::Map(map)),
            (_, true) if in_order => Ok(Value::List(list.into_values().collect())),
            _ => Err(KEYS),
        }
    }
}

/// A copy for the script.
#[allow(clippy::cast_precision_loss, reason = "Luau has only 64-bit floats")]
fn give(lua: &Lua, value: &Value, read_only: bool) -> mlua::Result<mlua::Value> {
    let table = match value {
        Value::Null => return Ok(mlua::Value::Nil),
        Value::Bool(value) => return Ok(mlua::Value::Boolean(*value)),
        Value::Int(number) => return Ok(mlua::Value::Number(*number as f64)),
        Value::UInt(number) => return Ok(mlua::Value::Number(*number as f64)),
        Value::Float(number) => return Ok(mlua::Value::Number(*number)),
        Value::Text(text) => return lua.create_string(text).map(mlua::Value::String),
        Value::List(items) => {
            let table = lua.create_table()?;
            for item in items {
                table.raw_push(give(lua, item, read_only)?)?;
            }
            table
        }
        Value::Map(items) => {
            let table = lua.create_table()?;
            for (key, item) in items {
                table.raw_set(key.as_str(), give(lua, item, read_only)?)?;
            }
            table
        }
    };
    table.set_readonly(read_only);
    Ok(mlua::Value::Table(table))
}

fn unknown(lua: &Lua, name: &str) -> Error {
    at_line(lua, 1, &format!("no variable is named `{name}`"))
}

impl Vm {
    fn new(
        watch: &Arc<Watch>,
        prints: &Arc<Mutex<Vec<String>>>,
        memory: usize,
    ) -> mlua::Result<Self> {
        let libraries = StdLib::MATH
            | StdLib::STRING
            | StdLib::TABLE
            | StdLib::COROUTINE
            | StdLib::UTF8
            | StdLib::BIT;
        let lua = Lua::new_with(libraries, LuaOptions::new())?;
        lua.set_memory_limit(memory)?;
        // After `sandbox` this would be another table, which scripts could change.
        let globals = lua.globals();
        for name in [
            "getfenv",
            "setfenv",
            "newproxy",
            "collectgarbage",
            "gcinfo",
            "loadstring",
            "require",
        ] {
            globals.raw_set(name, mlua::Value::Nil)?;
        }
        let math: Table = globals.raw_get("math")?;
        let whys = [
            // Scripts of scenes have their own.
            (
                "random",
                "a condition would be another one each time it is looked at",
            ),
            (
                "randomseed",
                "a loaded game and a step back would see other numbers",
            ),
        ];
        for (name, why) in whys {
            let refuse = lua.create_function(move |lua, _: MultiValue| -> mlua::Result<()> {
                let text = format!("`math.{name}` cannot be used: {why}");
                Err(at_line(lua, 1, &text))
            })?;
            math.raw_set(name, refuse)?;
        }
        let has: Function = lua.load(HAS).set_name("=has").eval()?;
        globals.raw_set("has", has)?;
        let prints = Arc::clone(prints);
        let print = lua.create_function(move |_, all: MultiValue| {
            if lock(&prints).len() >= MAX_PRINTS {
                return Ok(());
            }
            // One long text may be there many times, which costs memory only here.
            let mut line = String::new();
            for (at, value) in all.iter().enumerate() {
                if line.len() > MAX_PRINT {
                    break;
                }
                line += if at == 0 { "" } else { "\t" };
                line += &value.to_string()?;
            }
            // A `__tostring` of the script may have printed as well, so nothing is locked before.
            lock(&prints).push(cut(&line, MAX_PRINT).to_owned());
            Ok(())
        })?;
        globals.raw_set("print", print)?;
        lua.sandbox(true)?;
        let watch = Arc::clone(watch);
        lua.set_interrupt(move |lua| watch.check(lua, 0).map(|()| VmState::Continue));
        Ok(Self {
            lua,
            globals,
            compiled: HashMap::new(),
            compiled_bytes: 0,
            files: BTreeMap::new(),
        })
    }

    /// The function of a whole source text. `check` is compiled as well but never runs.
    fn compile(&mut self, name: &str, source: &str, check: Option<&str>) -> mlua::Result<Function> {
        let key = (name.to_owned(), source.to_owned());
        if let Some(function) = self.compiled.get(&key) {
            return Ok(function.clone());
        }
        let too_long = || Error::RuntimeError(format!("{name}: the script is too long"));
        let mut function = Err(too_long());
        for text in check.into_iter().chain([source]) {
            if text.len() > MAX_SOURCE {
                return Err(too_long());
            }
            let chunk = self.lua.load(text).set_name(format!("={name}"));
            // Compiled code is not checked by Luau and could break the engine.
            function = Ok(chunk.set_mode(ChunkMode::Text).into_function()?);
        }
        let function = function?;
        if self.compiled_bytes > MAX_COMPILED {
            self.forget_compiled();
        }
        self.compiled_bytes += source.len();
        self.compiled.insert(key, function.clone());
        Ok(function)
    }

    fn forget_compiled(&mut self) {
        self.compiled.clear();
        self.compiled_bytes = 0;
    }

    /// A new world for one call: `index` is where names come from that are not in it.
    fn world(&self, index: impl mlua::IntoLua) -> mlua::Result<Table> {
        let (world, meta) = (self.lua.create_table()?, self.lua.create_table()?);
        meta.raw_set("__index", index)?;
        world.set_metatable(Some(meta))?;
        Ok(world)
    }

    fn holds(
        &mut self,
        watch: &Watch,
        source: &str,
        variable: &dyn Fn(&str) -> Option<Value>,
    ) -> mlua::Result<bool> {
        // Only a single expression is right both with and without the parentheses.
        let check = format!("return {source}\n");
        let code = format!("return (\n{source}\n)");
        let function = self.compile("condition", &code, Some(&check))?;
        self.lua.scope(|scope| {
            let globals = &self.globals;
            let index = scope.create_function(move |lua, (_, name): (Table, String)| {
                watch.check(lua, 1)?;
                if let Some(value) = variable(&name) {
                    return give(lua, &value, true);
                }
                match globals.raw_get(name.as_str())? {
                    mlua::Value::Nil => Err(unknown(lua, &name)),
                    value => Ok(value),
                }
            })?;
            let world = self.world(index)?;
            world.set_readonly(true);
            function.set_environment(world)?;
            watch.begin();
            let result = function.call::<mlua::Value>(());
            function.set_environment(self.globals.clone())?;
            Ok(!matches!(
                result?,
                mlua::Value::Nil | mlua::Value::Boolean(false)
            ))
        })
    }

    fn run(
        &mut self,
        watch: &Watch,
        (name, source): (&str, &str),
        moment: Moment<'_>,
        host: &mut dyn ScriptHost,
        plugin: Option<&Plugin>,
    ) -> mlua::Result<()> {
        let body = self.compile(name, source, None)?;
        let title = host.scene().to_owned();
        let host = &RefCell::new(host);
        let handlers = &RefCell::new(Vec::new());
        self.lua.scope(|scope| {
            let get = scope.create_function(move |lua, name: String| {
                watch.check(lua, 1)?;
                let value = host.borrow().get(&name);
                give(lua, &value.ok_or_else(|| unknown(lua, &name))?, false)
            })?;
            let set = scope.create_function(move |lua, (name, value): (String, mlua::Value)| {
                watch.check(lua, 1)?;
                let value = Read::default().value(&value, 0);
                let value = value.map_err(|why| at_line(lua, 1, &format!("`{name}`: {why}")))?;
                let done = host.borrow_mut().set(&name, &value);
                done.map_err(|why| at_line(lua, 1, &why))
            })?;
            let apply = scope.create_function(move |lua, all: Applied| {
                watch.check(lua, 1)?;
                let (name, how, value, key) = all;
                let wrong = |why: &str| at_line(lua, 1, &format!("`{name}`: {why}"));
                let op = how.parse().map_err(|_| {
                    let all = VarOp::ALL.map(|(name, _)| name).join("`, `");
                    wrong(&format!("there is no change `{how}`, only `{all}`"))
                })?;
                let value = value.unwrap_or(mlua::Value::Nil);
                let value = Read::default().value(&value, 0).map_err(wrong)?;
                let key = key.unwrap_or_default();
                let done = host.borrow_mut().apply(&name, op, &key, &value);
                done.map_err(|why| at_line(lua, 1, &why))
            })?;
            let look = scope.create_function(move |lua, (object, field): (String, String)| {
                watch.check(lua, 1)?;
                let value = host.borrow().look(&object, &field);
                give(lua, &value.map_err(|why| at_line(lua, 1, &why))?, false)
            })?;
            let change = scope.create_function(move |lua, all: Changed| {
                watch.check(lua, 1)?;
                let (object, field, value, seconds, easing) = all;
                let wrong = |why: &str| at_line(lua, 1, &format!("`{field}`: {why}"));
                let value = Read::default().value(&value, 0).map_err(wrong)?;
                let seconds = seconds.unwrap_or_default();
                if !(0.0..=MAX_SECONDS).contains(&seconds) {
                    return Err(wrong("the seconds have to be from 0 to 3600"));
                }
                let easing = easing.as_deref().unwrap_or_default();
                let by = Pace { seconds, easing };
                let done = host.borrow_mut().change(&object, &field, &value, by);
                done.map_err(|why| at_line(lua, 1, &why))
            })?;
            let play =
                scope.create_function(move |lua, (asset, more): (String, Option<Table>)| {
                    watch.check(lua, 1)?;
                    let mut sound = sound(more).map_err(|why| at_line(lua, 1, &why))?;
                    let asset = asset.strip_prefix("asset:").unwrap_or(&asset);
                    if asset.is_empty() {
                        return Err(at_line(lua, 1, "the sound has no name"));
                    }
                    sound.insert("asset".to_owned(), Value::Text(format!("asset:{asset}")));
                    host.borrow_mut().sound(sound);
                    Ok(())
                })?;
            let stop =
                scope.create_function(move |lua, (channel, more): (String, Option<Table>)| {
                    watch.check(lua, 1)?;
                    let sound = sound(more).and_then(|mut sound| {
                        if let Some(name) = sound
                            .keys()
                            .find(|name| !["seconds", "bed"].contains(&&***name))
                        {
                            return Err(format!(
                                "`rowl.stop` has no `{name}`, only `seconds` and `bed`"
                            ));
                        }
                        sound.insert("channel".to_owned(), Value::Text(known_channel(channel)?));
                        sound.insert("stop".to_owned(), Value::Bool(true));
                        Ok(sound)
                    });
                    host.borrow_mut()
                        .sound(sound.map_err(|why| at_line(lua, 1, &why))?);
                    Ok(())
                })?;
            let ask = scope.create_function(move |lua, all: MultiValue| {
                watch.check(lua, 1)?;
                let mut all = all.iter();
                let wrong = |why: &str| at_line(lua, 1, &format!("`rowl.call`: {why}"));
                let name = match all.next() {
                    Some(mlua::Value::String(name)) => name.to_string_lossy(),
                    _ => return Err(wrong("the name of a function comes first")),
                };
                let plugin = plugin.ok_or_else(|| wrong("there is no plugin"))?;
                // Together they are one value, so that many are not too much.
                let mut read = Read::default();
                let values = all.map(|value| read.value(value, 0));
                let values = values.collect::<Result<Vec<_>, _>>().map_err(wrong)?;
                let answer = plugin(&name, &values);
                let answer = answer.map_err(|why| at_line(lua, 1, &format!("`{name}`: {why}")))?;
                give(lua, &answer, false)
            })?;
            let on = scope.create_function(move |lua, (name, handler): (String, Function)| {
                let Some(known) = MOMENTS.iter().find(|known| **known == name) else {
                    let all = MOMENTS.join("`, `");
                    let text = format!("there is no `{name}` to listen to, only `{all}`");
                    return Err(at_line(lua, 1, &text));
                };
                handlers.borrow_mut().push((*known, handler));
                Ok(())
            })?;
            let random =
                scope.create_function(move |lua, (a, b): (Option<f64>, Option<f64>)| {
                    watch.check(lua, 1)?;
                    let dice = host.borrow_mut().dice();
                    throw(dice, a, b).map_err(|why| at_line(lua, 1, why))
                })?;
            // The rest of `math` stays as it is.
            let math = self.world(self.globals.raw_get::<Table>("math")?)?;
            math.raw_set("random", random)?;
            math.set_readonly(true);
            let rowl = self.lua.create_table()?;
            rowl.raw_set("var_get", get)?;
            rowl.raw_set("var_set", set)?;
            rowl.raw_set("var_change", apply)?;
            rowl.raw_set("get", look)?;
            rowl.raw_set("set", change)?;
            rowl.raw_set("play", play)?;
            rowl.raw_set("stop", stop)?;
            rowl.raw_set("on", on)?;
            rowl.raw_set("call", ask)?;
            rowl.raw_set("scene", title.as_str())?;
            rowl.set_readonly(true);
            let world = self.world(&self.globals)?;
            world.raw_set("rowl", rowl)?;
            world.raw_set("math", math)?;
            body.set_environment(world.clone())?;
            watch.begin();
            let call = || {
                body.call::<()>(())?;
                let Moment { own, usual, .. } = moment;
                let wanted = if own.is_empty() { usual } else { own };
                match world.raw_get(wanted)? {
                    mlua::Value::Function(function) => match &moment.option {
                        Some((number, id)) => function.call::<()>((*number, id.as_str()))?,
                        None => function.call::<()>(moment.line)?,
                    },
                    _ if own.is_empty() => {}
                    _ => {
                        let text = format!("{name}: the script has no function `{own}`");
                        return Err(Error::RuntimeError(text));
                    }
                }
                // Handlers that are added now come too late.
                for (listens, handler) in handlers.take() {
                    if listens == moment.name {
                        let event = self.lua.create_table()?;
                        event.raw_set("name", moment.name)?;
                        event.raw_set("line", moment.line)?;
                        if let Some((number, id)) = &moment.option {
                            event.raw_set("option", *number)?;
                            event.raw_set("id", id.as_str())?;
                        }
                        handler.call::<()>(event)?;
                    }
                }
                Ok(())
            };
            let result = call();
            handlers.take();
            // Otherwise all that the script made would stay until it runs again.
            body.set_environment(self.globals.clone())?;
            result
        })
    }
}

/// Why a script is called.
struct Moment<'a> {
    /// As `rowl.on` knows it.
    name: &'static str,
    /// The function that the author named for it; may be blank.
    own: &'a str,
    /// The one that is called otherwise, if there is one.
    usual: &'static str,
    line: Option<usize>,
    /// Number and id.
    option: Option<(usize, String)>,
}

/// Object, field, value, seconds and easing.
type Changed = (String, String, mlua::Value, Option<f64>, Option<String>);

/// Variable, name of the operation, value and key.
type Applied = (String, String, Option<mlua::Value>, Option<String>);

/// The longest that a change may take.
const MAX_SECONDS: f64 = 3600.0;

/// Whether a script has anything to do at this moment, as far as its text tells.
fn option_matters(moment: &str, code: &str) -> bool {
    moment != "choice" || code.contains("choice")
}

fn known_channel(name: String) -> Result<String, String> {
    if CHANNELS.contains(&name.as_str()) {
        return Ok(name);
    }
    let all = CHANNELS.join("`, `");
    Err(format!("there is no channel `{name}`, only `{all}`"))
}

/// What a script says about a sound.
fn sound(more: Option<Table>) -> Result<BTreeMap<String, Value>, String> {
    let mut sound = BTreeMap::new();
    let Some(more) = more else {
        return Ok(sound);
    };
    for pair in more.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair.map_err(|error| tell(&error))?;
        let key = match &key {
            mlua::Value::String(key) => key.to_string_lossy(),
            _ => "?".to_owned(),
        };
        let kind = SOUND.iter().find(|(name, _)| *name == key);
        let (_, kind) = kind.ok_or_else(|| {
            let all: Vec<_> = SOUND.iter().map(|(name, _)| *name).collect();
            format!("a sound has no `{key}`, only `{}`", all.join("`, `"))
        })?;
        let read = Read::default().value(&value, 0);
        let read = read.map_err(|why| format!("`{key}`: {why}"))?;
        let value = match (kind, read) {
            (Kind::Text, Value::Text(name)) if key == "channel" => {
                Value::Text(known_channel(name)?)
            }
            (Kind::Text, value @ Value::Text(_))
            | (Kind::Truth, value @ Value::Bool(_))
            | (Kind::Whole, value @ Value::Int(0..)) => value,
            #[allow(clippy::cast_precision_loss, reason = "Luau has only 64-bit floats")]
            (Kind::Number, Value::Int(number @ 0..)) => Value::Float(number as f64),
            (Kind::Number, Value::Float(number)) if number >= 0.0 => Value::Float(number),
            (kind, _) => {
                let wanted = match kind {
                    Kind::Text => "a text",
                    Kind::Number => "a number that is not below 0",
                    Kind::Whole => "a whole number that is not below 0",
                    Kind::Truth => "`true` or `false`",
                };
                return Err(format!("`{key}` has to be {wanted}"));
            }
        };
        sound.insert(key, value);
    }
    Ok(sound)
}

/// What `math.random` gives: a part of 1, or a whole number from 1 to `a`, or from `a` to `b`.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "whole numbers are checked to be exact"
)]
fn throw(dice: u64, a: Option<f64>, b: Option<f64>) -> Result<f64, &'static str> {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    let (from, to) = match (a, b) {
        (None, None) => return Ok((dice >> 11) as f64 / EXACT),
        (None, Some(_)) => return Err("`math.random` needs whole numbers"),
        (Some(to), None) => (1.0, to),
        (Some(from), Some(to)) => (from, to),
    };
    if [from, to]
        .iter()
        .any(|one| one.fract() != 0.0 || one.abs() > EXACT)
    {
        return Err("`math.random` needs whole numbers");
    }
    if from > to {
        return Err("`math.random` needs the smaller number first");
    }
    let (from, to) = (from as i64, to as i64);
    let count = u128::from(from.abs_diff(to)) + 1;
    let step = (u128::from(dice) * count) >> 64;
    Ok(from.saturating_add_unsigned(step as u64) as f64)
}

impl LuauScripts {
    /// `load` gives the text of a script file by its path below `assets/`; it is asked once per
    /// file.
    pub fn new(
        limits: Limits,
        load: impl Fn(&str) -> Result<String, String> + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let watch = Arc::new(Watch {
            limit: limits.time,
            epoch: Instant::now(),
            start: AtomicU64::new(0),
            interrupts: AtomicU32::new(0),
            stopped: Mutex::new(None),
        });
        let prints = Arc::default();
        let vm = Vm::new(&watch, &prints, limits.memory).map_err(|error| tell(&error))?;
        Ok(Self {
            vm: Mutex::new(vm),
            watch,
            prints,
            load: Box::new(load),
            memory: limits.memory,
            plugin: None,
            mods: BTreeMap::new(),
        })
    }

    /// `plugin` answers `rowl.call` from now on: it gets the name of a function and its arguments.
    pub fn plug_in(
        &mut self,
        plugin: impl Fn(&str, &[Value]) -> Result<Value, String> + Send + Sync + 'static,
    ) {
        self.plugin = Some(Box::new(plugin));
    }

    /// Runs the scripts of the mod `id` with `scripts` from now on.
    pub fn add_mod(&mut self, id: String, scripts: LuauScripts) {
        self.mods.insert(id, scripts);
    }

    /// What scripts printed since the last call, a line each. Too much of it is left out.
    pub fn take_prints(&self) -> Vec<String> {
        let mut prints = std::mem::take(&mut *lock(&self.prints));
        for (id, scripts) in &self.mods {
            let own = scripts.take_prints().into_iter();
            prints.extend(own.map(|line| format!("{id}: {line}")));
        }
        prints
    }

    pub(crate) fn with_globals<T>(
        &self,
        look: impl FnOnce(&Table) -> mlua::Result<T>,
    ) -> Result<T, String> {
        look(&lock(&self.vm).globals).map_err(|error| tell(&error))
    }

    fn finish<T>(&self, vm: &mut Vm, result: mlua::Result<T>) -> Result<T, String> {
        let stopped = lock(&self.watch.stopped).take();
        let result = match stopped {
            Some(why) => Err(why),
            None => result.map_err(|error| tell(&error)),
        };
        // Luau does not clean up when the memory is full, it fails. So a call that is not to
        // blame must not begin with the garbage of others.
        if result.is_err() || vm.lua.used_memory() > self.memory / 4 {
            // It fails only when a finalizer does, and scripts have none.
            let _ = vm.lua.gc_collect();
            if vm.lua.used_memory() > self.memory / 4 {
                vm.forget_compiled();
                let _ = vm.lua.gc_collect();
            }
        }
        result
    }
}

impl StoryScripts for LuauScripts {
    fn holds(
        &self,
        source: &str,
        variable: &dyn Fn(&str) -> Option<Value>,
    ) -> Result<bool, String> {
        let mut vm = lock(&self.vm);
        let result = vm.holds(&self.watch, source, variable);
        self.finish(&mut vm, result)
    }

    fn run(
        &self,
        script: &SceneScript,
        moment: ScriptMoment,
        host: &mut dyn ScriptHost,
    ) -> Result<(), String> {
        let Some(owner) = &script.owner else {
            return self.run_own(script, moment, host);
        };
        let engine = self.mods.get(&owner.id);
        let engine = engine.ok_or_else(|| format!("there are no scripts of `{}`", owner.id))?;
        engine.run_own(script, moment, host).map_err(|error| {
            // A full memory, for one, does not know where it was.
            match error.contains(&owner.id) {
                true => error,
                false => format!("{}: {error}", owner.id),
            }
        })
    }
}

impl LuauScripts {
    fn run_own(
        &self,
        script: &SceneScript,
        moment: ScriptMoment,
        host: &mut dyn ScriptHost,
    ) -> Result<(), String> {
        let place = |name: &str| match &script.owner {
            Some(owner) => format!("{}/{name}", owner.id),
            None => name.to_owned(),
        };
        let (name, own, usual) = match moment {
            ScriptMoment::Enter => ("enter", &*script.on_enter, "on_enter"),
            ScriptMoment::Line(_) => ("line", &*script.on_line, "on_line"),
            ScriptMoment::Choice(..) => ("choice", "", "on_choice"),
            ScriptMoment::Exit => ("exit", &*script.on_exit, "on_exit"),
        };
        let moment = Moment {
            name,
            own,
            usual,
            line: match moment {
                ScriptMoment::Line(line) => Some(line),
                _ => None,
            },
            option: match moment {
                ScriptMoment::Choice(number, id) => Some((number, id.to_string())),
                _ => None,
            },
        };
        // Most scripts do not care, and what stands outside of their functions would run again.
        let cares = |code: &str| option_matters(moment.name, code);
        let plugin = self.plugin.as_deref();
        let mut vm = lock(&self.vm);
        let result = if !script.code.trim().is_empty() {
            if !cares(&script.code) {
                return Ok(());
            }
            let script = (&*place("script"), &*script.code);
            vm.run(&self.watch, script, moment, host, plugin)
        } else if let Some(path) = &script.file {
            let text = match vm.files.get(path) {
                Some(text) => Arc::clone(text),
                None => {
                    let text = (self.load)(path);
                    let text = text.map_err(|error| format!("{}: {error}", place(path)))?;
                    let text = Arc::<str>::from(text);
                    vm.files.insert(path.clone(), Arc::clone(&text));
                    text
                }
            };
            if !cares(&text) {
                return Ok(());
            }
            vm.run(&self.watch, (&place(path), &text), moment, host, plugin)
        } else {
            Ok(())
        };
        self.finish(&mut vm, result)
    }
}

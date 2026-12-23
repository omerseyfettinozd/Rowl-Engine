//! What scripts can do, what they cannot, and what happens to those that try.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use rowl_schema::Value;
use rowl_script::{Limits, LuauScripts};
use rowl_story::{SceneScript, ScriptMoment, ScriptVariables, StoryScripts};
use rowl_util::Id;

/// Takes everything, except for unknown names and `null`.
struct Vars(BTreeMap<String, Value>);

impl ScriptVariables for Vars {
    fn get(&self, name: &str) -> Option<Value> {
        self.0.get(name).cloned()
    }

    fn set(&mut self, name: &str, value: &Value) -> Result<(), String> {
        let old = self.0.get_mut(name);
        let old = old.ok_or_else(|| format!("no variable is named `{name}`"))?;
        if *value == Value::Null {
            return Err("null does not fit".into());
        }
        *old = value.clone();
        Ok(())
    }
}

fn vars() -> Vars {
    let list = Value::List(vec![Value::Text("map".into()), Value::Int(2)]);
    let map = Value::Map(BTreeMap::from([("leyla".into(), Value::Int(3))]));
    let all = [
        ("n", Value::Int(1)),
        ("f", Value::Float(0.5)),
        ("name", Value::Text("Çağrı".into())),
        ("on", Value::Bool(true)),
        ("bag", list),
        ("love", map),
    ];
    Vars(all.map(|(name, value)| (name.to_owned(), value)).into())
}

fn engine() -> LuauScripts {
    engine_with(Limits::default())
}

/// For tests of other things than time, which must not depend on how busy the computer is.
fn patient_engine() -> LuauScripts {
    engine_with(Limits {
        time: Duration::from_secs(1),
        ..Limits::default()
    })
}

fn engine_with(limits: Limits) -> LuauScripts {
    let load = |path: &str| match path {
        "scripts/a.luau" => Ok("function on_enter() rowl.var_set('n', 7) end".to_owned()),
        _ => Err("file not found".to_owned()),
    };
    LuauScripts::new(limits, load).unwrap()
}

fn script(code: &str) -> SceneScript {
    SceneScript {
        component: Id::new_v7(),
        code: code.to_owned(),
        file: None,
        on_enter: String::new(),
        on_line: String::new(),
        on_exit: String::new(),
    }
}

/// Runs `body` as `on_enter` and gives back `n`.
fn n_after(engine: &LuauScripts, body: &str) -> Result<Value, String> {
    let mut vars = vars();
    let code = format!("function on_enter()\n{body}\nend");
    engine.run(&script(&code), ScriptMoment::Enter, &mut vars)?;
    Ok(vars.0["n"].clone())
}

fn error(body: &str) -> String {
    n_after(&engine(), body).expect_err(body)
}

fn holds(source: &str) -> Result<bool, String> {
    let vars = vars();
    engine().holds(source, &|name| vars.get(name))
}

#[test]
fn a_script_reads_and_writes_variables() {
    let engine = engine();
    let set = |what: &str| n_after(&engine, &format!("rowl.var_set('n', {what})")).unwrap();
    assert_eq!(set("rowl.var_get('n') + 1"), Value::Int(2));
    assert_eq!(set("rowl.var_get('f') * 3"), Value::Float(1.5));
    assert_eq!(set("rowl.var_get('f') * 4"), Value::Int(2));
    assert_eq!(set("-0.0"), Value::Int(0));
    assert_eq!(set("2 ^ 53"), Value::Int(1 << 53));
    assert_eq!(set("1e300"), Value::Float(1e300));
    assert_eq!(set("not rowl.var_get('on')"), Value::Bool(false));
    assert_eq!(
        set("rowl.var_get('name') .. '!'"),
        Value::Text("Çağrı!".into())
    );
    assert_eq!(set("rowl.var_get('bag')"), vars().0["bag"]);
    assert_eq!(set("rowl.var_get('love')"), vars().0["love"]);
    assert_eq!(set("{}"), Value::List(vec![]));
    assert_eq!(set("{{a = 1}}"), {
        Value::List(vec![Value::Map([("a".to_owned(), Value::Int(1))].into())])
    });
    // As in the old engine: values may be read as text.
    let old =
        "local n = tonumber(rowl.var_get('n')) or 0 rowl.var_set('n', string.format('%d', n + 1))";
    assert_eq!(n_after(&engine, old).unwrap(), Value::Text("2".into()));
}

#[test]
fn changing_what_was_read_changes_nothing() {
    let vars = vars();
    let bag = "rowl.var_get('bag')[1] = 'x' rowl.var_set('n', rowl.var_get('bag'))";
    assert_eq!(n_after(&engine(), bag).unwrap(), vars.0["bag"]);
}

#[test]
fn the_right_function_runs_with_the_line() {
    let engine = engine();
    let code = "function on_enter() rowl.var_set('n', 'enter') end
        function on_line(line) rowl.var_set('n', line) end
        function on_exit() rowl.var_set('n', 'exit') end
        function mine(line) rowl.var_set('n', 'mine' .. tostring(line)) end";
    let run = |script: &SceneScript, moment| {
        let mut vars = vars();
        engine
            .run(script, moment, &mut vars)
            .map(|()| vars.0["n"].clone())
    };
    let mut plain = script(code);
    assert_eq!(
        run(&plain, ScriptMoment::Enter),
        Ok(Value::Text("enter".into()))
    );
    assert_eq!(run(&plain, ScriptMoment::Line(3)), Ok(Value::Int(3)));
    assert_eq!(
        run(&plain, ScriptMoment::Exit),
        Ok(Value::Text("exit".into()))
    );
    for field in 0..3 {
        let (mut named, mut wrong) = (plain.clone(), plain.clone());
        let (moment, text) = match field {
            0 => (ScriptMoment::Enter, "minenil"),
            1 => (ScriptMoment::Line(3), "mine3"),
            _ => (ScriptMoment::Exit, "minenil"),
        };
        let set = |script: &mut SceneScript, name: &str| match field {
            0 => script.on_enter = name.into(),
            1 => script.on_line = name.into(),
            _ => script.on_exit = name.into(),
        };
        set(&mut named, "mine");
        set(&mut wrong, "gone");
        assert_eq!(run(&named, moment), Ok(Value::Text(text.into())));
        let error = run(&wrong, moment).unwrap_err();
        assert!(error.contains("`gone`"), "{error}");
    }
    // A function of the library is not one of the script.
    plain.on_enter = "tostring".into();
    assert!(run(&plain, ScriptMoment::Enter).is_err());
    // Without the usual function nothing happens; the code around it still runs.
    let only = script("rowl.var_set('n', 'body')");
    assert_eq!(
        run(&only, ScriptMoment::Exit),
        Ok(Value::Text("body".into()))
    );
    // The usual name may also be used for something else.
    assert_eq!(
        run(&script("on_enter = 5"), ScriptMoment::Enter),
        Ok(Value::Int(1))
    );
}

#[test]
fn files_are_loaded_and_code_goes_first() {
    let engine = engine();
    let mut from_file = script(" \n ");
    from_file.file = Some("scripts/a.luau".into());
    let mut vars = vars();
    engine
        .run(&from_file, ScriptMoment::Enter, &mut vars)
        .unwrap();
    assert_eq!(vars.0["n"], Value::Int(7));
    from_file.code = "function on_enter() rowl.var_set('n', 8) end".into();
    engine
        .run(&from_file, ScriptMoment::Enter, &mut vars)
        .unwrap();
    assert_eq!(vars.0["n"], Value::Int(8));
    let mut missing = script("");
    missing.file = Some("scripts/gone.luau".into());
    let error = engine
        .run(&missing, ScriptMoment::Enter, &mut vars)
        .unwrap_err();
    assert!(
        error.contains("scripts/gone.luau") && error.contains("not found"),
        "{error}"
    );
    let empty = engine.run(&script(""), ScriptMoment::Enter, &mut vars);
    assert_eq!(empty, Ok(()));
}

/// Otherwise a loaded game or a step back would not see what the player saw.
#[test]
fn nothing_is_kept_between_calls() {
    let engine = engine();
    let count = "count = (count or 0) + 1 rowl.var_set('n', count)";
    let code = script(&format!(
        "local up = 0 function on_enter() up += 1 {count} rowl.var_set('f', up) end"
    ));
    for _ in 0..3 {
        let mut vars = vars();
        engine.run(&code, ScriptMoment::Enter, &mut vars).unwrap();
        assert_eq!(
            (&vars.0["n"], &vars.0["f"]),
            (&Value::Int(1), &Value::Int(1))
        );
    }
    // Nor by the ways around it.
    for body in [
        "_G.kept = 1",
        "string.kept = 1",
        "math.floor = nil",
        "rowl.kept = 1",
        "rowl.var_get = nil",
        "getmetatable('').__index = nil",
        "getmetatable('').kept = 1",
        "rawset(_G, 'kept', 1)",
        "rawset(string, 'kept', 1)",
        "table.insert(math, 1)",
        "setmetatable(_G, {})",
        "setmetatable(string, {})",
    ] {
        assert!(n_after(&engine, body).is_err(), "{body}");
    }
}

#[test]
fn errors_tell_the_line_and_only_the_line() {
    let own = error("\nerror('no gold')");
    assert!(own.contains("no gold") && own.contains(":3:"), "{own}");
    assert_eq!(own.lines().count(), 1, "no stack: {own}");
    let nil = error("local a = nil\nreturn a.b");
    assert!(nil.contains(":3:") && nil.contains("nil"), "{nil}");
    let syntax = error("if then");
    assert!(syntax.contains(":2:"), "{syntax}");
    let typo = error("rowl.var_get('golld')");
    assert!(typo.contains("no variable is named `golld`"), "{typo}");
    let typo = error("rowl.var_set('golld', 1)");
    assert!(typo.contains("no variable is named `golld`"), "{typo}");
    assert!(error("rowl.var_set('n', nil)").contains("null does not fit"));
    // Errors that are no text, and very long ones.
    assert!(!error("error({})").is_empty() && !error("error()").is_empty());
    assert!(error("error(string.rep('ç', 100000))").len() < 2_000);
    let mut bad = script("");
    bad.file = Some("scripts/gone.luau".into());
    // A caught error is no error.
    let caught = "pcall(error, 'x') rowl.var_set('n', 5)";
    assert_eq!(n_after(&engine(), caught), Ok(Value::Int(5)));
    // The error of `var_get` can be caught as well.
    let caught = "local ok = pcall(rowl.var_get, 'golld') rowl.var_set('n', ok)";
    assert_eq!(n_after(&engine(), caught), Ok(Value::Bool(false)));
}

#[test]
fn values_without_a_place_are_refused() {
    let engine = engine();
    for value in [
        "print",
        "coroutine.create(print)",
        "{[1.5] = 1}",
        "{[true] = 1}",
        "{1, 2, a = 3}",
        "{1, nil, 3}",
        "{[2] = 1}",
        "'\\255'",
        "{['\\255'] = 1}",
        "0/0",
        "1/0",
        "{0/0}",
        "{rowl.var_get}",
    ] {
        let body = format!("rowl.var_set('n', {value})");
        assert!(n_after(&engine, &body).is_err(), "{value}");
    }
    // The script may catch it and go on.
    let caught = "pcall(rowl.var_set, 'n', print) rowl.var_set('n', 2)";
    assert_eq!(n_after(&engine, caught), Ok(Value::Int(2)));
}

/// These once ended the process or took for ever, because they run outside of Luau.
#[test]
fn endless_tables_are_refused() {
    let engine = engine();
    for body in [
        "local t = {} t[1] = t rowl.var_set('n', t)",
        "local t = {} t.a = {b = t} rowl.var_set('n', t)",
        "local t = {} for _ = 1, 10000 do t = {t} end rowl.var_set('n', t)",
        "local t = {} for _ = 1, 40 do t = {t, t} end rowl.var_set('n', t)",
        "local s = string.rep('x', 1000000) local t = {} for i = 1, 90000 do t[i] = s end rowl.var_set('n', t)",
    ] {
        let start = Instant::now();
        assert!(n_after(&engine, body).is_err(), "{body}");
        assert!(start.elapsed() < Duration::from_secs(2), "{body}");
    }
    let deep = "local t = {} for _ = 1, 10 do t = {t} end rowl.var_set('n', t)";
    assert!(n_after(&engine, deep).is_ok());
}

/// Each limit by itself, at its edge.
#[test]
fn values_have_limits() {
    let engine = patient_engine();
    let nested = |n| format!("local t = {{}} for _ = 1, {n} do t = {{t}} end rowl.var_set('n', t)");
    let long = |n| format!("rowl.var_set('n', table.create({n}, 1))");
    let text = |n| {
        let one = "string.rep('x', 1048576)";
        format!("rowl.var_set('n', table.create({n}, {one}))")
    };
    for (most, least) in [
        (nested(32), nested(33)),
        (long(49_999), long(50_000)),
        (text(16), text(17)),
    ] {
        assert!(n_after(&engine, &most).is_ok(), "{most}");
        let error = n_after(&engine, &least).unwrap_err();
        assert!(error.contains("too large"), "{least}: {error}");
    }
}

/// A variable that takes its time, like a computer that is busy with something else.
struct Slow(Duration);

impl ScriptVariables for Slow {
    fn get(&self, _: &str) -> Option<Value> {
        std::thread::sleep(self.0);
        Some(Value::Int(1))
    }

    fn set(&mut self, _: &str, _: &Value) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_busy_computer_is_not_the_fault_of_the_script() {
    let engine = engine_with(Limits {
        time: Duration::from_millis(50),
        ..Limits::default()
    });
    let twice = "function on_enter() rowl.var_get('n') rowl.var_get('n') end";
    let run = |milliseconds| {
        let mut slow = Slow(Duration::from_millis(milliseconds));
        engine.run(&script(twice), ScriptMoment::Enter, &mut slow)
    };
    assert_eq!(run(80), Ok(()));
    assert!(run(600).unwrap_err().contains("too long"));
    // A script that does much has only the plain limit.
    let start = Instant::now();
    assert!(n_after(&engine, "while true do end").is_err());
    assert!(start.elapsed() < Duration::from_millis(400));
}

#[test]
fn a_script_that_takes_too_long_is_stopped() {
    let engine = engine();
    for body in [
        "while true do end",
        "while true do pcall(function() while true do end end) end",
        "local function f() return f() end f()",
        "coroutine.wrap(function() while true do end end)()",
        "while true do pcall(coroutine.wrap(function() while true do end end)) end",
        "string.rep('a', 200000):find(string.rep('a?', 60) .. string.rep('a', 60) .. 'b')",
        "string.find(string.rep('a', 80), 'a*a*a*a*a*a*a*a*b')",
        "string.gsub(string.rep('a', 80), 'a*a*a*a*a*a*a*a*b', 'x')",
        "table.sort(table.create(100000, 1), function() while true do end end)",
        "setmetatable({}, {__index = function() while true do end end}).x = nil local y = setmetatable({}, {__index = function() while true do end end}).x",
        "while true do pcall(rowl.var_get, 'n') end",
    ] {
        let start = Instant::now();
        let error = n_after(&engine, body).expect_err(body);
        assert!(error.contains("too long"), "{body}: {error}");
        assert!(start.elapsed() < Duration::from_secs(2), "{body}");
        assert_eq!(n_after(&engine, "rowl.var_set('n', 3)"), Ok(Value::Int(3)));
    }
    // Swallowing the error does not help.
    let swallowed = "pcall(function() while true do end end) rowl.var_set('n', 2)";
    assert!(error(swallowed).contains("too long"));
    // Nor does doing it while the file is read, or in a condition.
    let mut vars = vars();
    let loops = script("while true do end");
    assert!(engine.run(&loops, ScriptMoment::Enter, &mut vars).is_err());
    let condition = "(function() while true do end end)()";
    assert!(holds(condition).unwrap_err().contains("too long"));
}

#[test]
fn a_script_that_takes_too_much_memory_is_stopped() {
    let engine = patient_engine();
    for body in [
        "local t = {} while true do t[#t + 1] = string.rep('x', 1000000) .. #t end",
        "string.rep('x', 1000000000)",
        "table.create(1000000000, 1)",
        "local s = 'x' while true do s = s .. s end",
    ] {
        assert!(n_after(&engine, body).is_err(), "{body}");
        // A caught one is over as well; the next call has all the memory again.
        let whole = "rowl.var_set('n', #string.rep('x', 30000000))";
        assert_eq!(
            n_after(&engine, whole),
            Ok(Value::Int(30_000_000)),
            "{body}"
        );
    }
    let deep = "local function f() return 1 + f() end f()";
    assert!(n_after(&engine, deep).is_err());
    // Garbage of many calls is not held against a later one.
    for _ in 0..50 {
        let some = "local s = string.rep('x', 10000000) rowl.var_set('n', #s)";
        assert_eq!(n_after(&engine, some), Ok(Value::Int(10_000_000)));
    }
}

/// One text many times is little for Luau, but must not be written out anywhere.
#[test]
fn printing_much_costs_little() {
    let engine = patient_engine();
    let start = Instant::now();
    let much = "local s = string.rep('x', 10000000) print(table.unpack(table.create(5000, s)))";
    n_after(&engine, much).unwrap();
    assert_eq!(engine.take_prints()[0].len(), 4_096);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
}

/// Compiled scripts count against the memory, so old ones have to go.
#[test]
fn many_big_scripts_do_not_fill_the_memory() {
    let limits = Limits {
        time: Duration::from_secs(1),
        memory: 8 << 20,
    };
    let engine = engine_with(limits);
    for n in 0..60 {
        let filler: String = (0..8_000).map(|i| format!("'{n} {i} text',")).collect();
        let body = format!("local t = {{{filler}}} rowl.var_set('n', #t)");
        assert_eq!(n_after(&engine, &body), Ok(Value::Int(8_000)), "{n}");
    }
    let long = format!("-- {}", "x".repeat(1 << 20));
    assert!(error(&long).contains("too long"));
}

#[test]
fn the_world_outside_is_not_there() {
    let engine = engine();
    for name in [
        "io",
        "os",
        "package",
        "debug",
        "require",
        "dofile",
        "loadfile",
        "load",
        "loadstring",
        "getfenv",
        "setfenv",
        "collectgarbage",
        "newproxy",
        "gcinfo",
        "string.dump",
        "_G.os",
        "_G.loadstring",
    ] {
        let body = format!("rowl.var_set('n', {name} == nil)");
        assert_eq!(n_after(&engine, &body), Ok(Value::Bool(true)), "{name}");
    }
    // The bot, a loaded game and a step back could not see the same.
    let random = error("math.random()");
    assert!(random.contains("math.random"), "{random}");
    assert!(error("math.randomseed(1)").contains("math.randomseed"));
    // Compiled code could break the engine.
    assert!(engine.holds("\u{1b}Lua", &|_| None).is_err());
    let bytes = script("\u{6}\u{3}abc");
    assert!(
        engine
            .run(&bytes, ScriptMoment::Enter, &mut vars())
            .is_err()
    );
    // What is there works.
    let body = "local t = {3, 1, 2} table.sort(t)
        rowl.var_set('n', math.floor(2.5) + #t + utf8.len('çğ') + bit32.band(6, 3) + t[1])";
    assert_eq!(n_after(&engine, body), Ok(Value::Int(2 + 3 + 2 + 2 + 1)));
}

#[test]
fn conditions_beyond_the_simple_ones() {
    assert_eq!(holds("math.max(n, 5) > 4"), Ok(true));
    assert_eq!(holds("if on then n > 5 else true"), Ok(false));
    assert_eq!(holds("string.lower('A') == 'a' -- fine"), Ok(true));
    assert_eq!(holds("n"), Ok(true));
    assert_eq!(holds("nil"), Ok(false));
    assert_eq!(holds("bag[1] == 'map' and love.leyla == 3"), Ok(true));
    // `has` is the same as in simple conditions.
    assert_eq!(holds("has(bag, 'map') and math.max(1, 2) == 2"), Ok(true));
    assert_eq!(holds("has(bag, 2) and not has(bag, 'x')"), Ok(true));
    assert_eq!(holds("has(love, 'leyla') and not has(love, 'x')"), Ok(true));
    assert!(holds("has(n, 1)").is_err());
    // An author's variable may have the name of a library.
    let on = |name: &str| (name == "math").then_some(Value::Int(3));
    assert_eq!(engine().holds("math == 3", &on), Ok(true));
}

#[test]
fn conditions_change_nothing_and_are_only_one_expression() {
    let typo = holds("math.max(golld, 1) > 0").unwrap_err();
    assert!(typo.contains("no variable is named `golld`"), "{typo}");
    for source in [
        "(function() n = 5 return true end)()",
        "(function() bag[1] = 5 return true end)()",
        "(function() love.x = 5 return true end)()",
        "rowl.var_set('n', 1)",
        "true) or (function() return true end)(",
        "true end do",
        "n = 1",
        "",
        "1, 2",
        "true; local x = 1",
    ] {
        assert!(holds(source).is_err(), "{source}");
    }
}

#[test]
fn prints_are_kept_for_the_editor() {
    let engine = patient_engine();
    n_after(&engine, "print('gold', 5, nil, true) print()").unwrap();
    assert_eq!(engine.take_prints(), ["gold\t5\tnil\ttrue", ""]);
    assert!(engine.take_prints().is_empty());
    // Also those before an error, but never more than fit.
    let _ = n_after(&engine, "print('before') error('x')");
    assert_eq!(engine.take_prints(), ["before"]);
    let nested = "print(setmetatable({}, {__tostring = function() print('in') return 'out' end}))";
    n_after(&engine, nested).unwrap();
    assert_eq!(engine.take_prints(), ["in", "out"]);
    let _ = n_after(&engine, "for i = 1, 3000 do print(i) end");
    let prints = engine.take_prints();
    assert_eq!((prints.len(), &*prints[0]), (1_000, "1"));
    n_after(&engine, "print(string.rep('ç', 100000))").unwrap();
    assert!(engine.take_prints()[0].len() <= 4_096);
}

#[test]
fn a_callback_is_fast_enough() {
    let engine = engine();
    let code = script("function on_enter() rowl.var_set('n', rowl.var_get('n') + 1) end");
    let mut vars = vars();
    let start = Instant::now();
    for _ in 0..1_000 {
        engine.run(&code, ScriptMoment::Enter, &mut vars).unwrap();
    }
    assert_eq!(vars.0["n"], Value::Int(1_001));
    let each = start.elapsed() / 1_000;
    assert!(each < Duration::from_millis(1), "{each:?}");
}

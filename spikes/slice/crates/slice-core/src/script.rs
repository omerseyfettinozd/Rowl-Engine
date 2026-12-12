//! Luau sandbox (ADR 0007, K34). This is the ONLY module that touches `mlua`;
//! the rest of the engine exchanges plain `expr::Value` maps and strings.
//!
//! Rules copied from spikes/script/src/engine.rs (Luau branch): limited stdlib
//! (math/string/table/coroutine only), 64 MiB memory limit, 5 ms hard limit per
//! call via the Luau interrupt, dangerous globals removed, globals sealed with
//! `lua.sandbox(true)`. No `luau-jit` feature anywhere.
//!
//! Script API exposed to Luau: globals `get(name)` / `set(name, value)`.
//! A script chunk must return the callback function, e.g.
//! `local function on_choice(option_id) … end return on_choice`.

use crate::expr::Value as ExprValue;
#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
use mlua::{Lua, LuaOptions, StdLib, Value as LuaValue};
#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
use std::rc::Rc;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(all(target_arch = "wasm32", feature = "web-luau"))]
use web_time::Instant;

pub const HARD_LIMIT: Duration = Duration::from_millis(5);
pub const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
/// Maximum table nesting accepted by `set`. Cyclic or deeper tables are an
/// error instead of unbounded recursion (a cycle would overflow the stack).
pub const MAX_TABLE_DEPTH: usize = 64;

#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
pub struct ScriptEngine {
    lua: Lua,
    deadline: Rc<Cell<Option<Instant>>>,
    vars: Rc<RefCell<BTreeMap<String, ExprValue>>>,
}

/// `send` feature is off: the interrupt runs on the calling thread.
#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
struct SendCell(Rc<Cell<Option<Instant>>>);
#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
impl SendCell {
    fn get(&self) -> &Cell<Option<Instant>> {
        &self.0
    }
}

#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
impl ScriptEngine {
    pub fn new() -> Result<Self, String> {
        let libs = StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::COROUTINE;
        let lua = Lua::new_with(libs, LuaOptions::new()).map_err(|e| e.to_string())?;
        lua.set_memory_limit(MEMORY_LIMIT).map_err(|e| e.to_string())?;

        let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
        {
            let d = SendCell(deadline.clone());
            lua.set_interrupt(move |_| match d.get().get() {
                Some(t) if Instant::now() > t => Err(mlua::Error::runtime("süre sınırı aşıldı (5 ms)")),
                _ => Ok(mlua::VmState::Continue),
            });
        }

        for name in ["getfenv", "setfenv", "newproxy", "collectgarbage", "loadstring", "require"] {
            lua.globals().set(name, LuaValue::Nil).map_err(|e| e.to_string())?;
        }

        let vars: Rc<RefCell<BTreeMap<String, ExprValue>>> = Rc::new(RefCell::new(BTreeMap::new()));
        {
            let store = vars.clone();
            let get_fn = lua
                .create_function(move |lua, name: String| {
                    let map = store.borrow();
                    let v = map.get(&name).cloned().unwrap_or(ExprValue::Nil);
                    expr_to_lua(lua, &v).map_err(|e| mlua::Error::runtime(e.to_string()))
                })
                .map_err(|e| e.to_string())?;
            lua.globals().set("get", get_fn).map_err(|e| e.to_string())?;
        }
        {
            let store = vars.clone();
            let set_fn = lua
                .create_function(move |_, (name, value): (String, LuaValue)| {
                    let v = lua_to_expr(&value).map_err(mlua::Error::runtime)?;
                    let mut store = store.borrow_mut();
                    if !store.contains_key(&name) {
                        return Err(mlua::Error::runtime(format!(
                            "set: bilinmeyen değişken '{name}' (yalnız set_vars ile tanımlanan değişkenler yazılabilir)"
                        )));
                    }
                    store.insert(name, v);
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            lua.globals().set("set", set_fn).map_err(|e| e.to_string())?;
        }

        lua.sandbox(true).map_err(|e| e.to_string())?;
        Ok(Self { lua, deadline, vars })
    }

    fn guarded<T>(&self, limit: Duration, f: impl FnOnce() -> mlua::Result<T>) -> Result<T, String> {
        self.deadline.set(Some(Instant::now() + limit));
        let r = f();
        // Even if the script swallows the interrupt with pcall, an expired
        // deadline makes the call a failure (K34).
        let expired = self.deadline.take().is_some_and(|d| Instant::now() > d);
        match r {
            Ok(_) if expired => Err("süre sınırı aşıldı (5 ms)".to_string()),
            Ok(v) => Ok(v),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn set_vars(&self, vars: &BTreeMap<String, ExprValue>) {
        *self.vars.borrow_mut() = vars.clone();
    }

    pub fn take_vars(&self) -> BTreeMap<String, ExprValue> {
        self.vars.borrow().clone()
    }

    /// Loads `source` (text mode only, never bytecode) and calls the returned
    /// `on_choice(option_id)` function under the 5 ms hard limit.
    pub fn call_on_choice(&self, source: &str, script_name: &str, option_id: &str) -> Result<(), String> {
        let src = source.to_string();
        let name = script_name.to_string();
        let opt = option_id.to_string();
        // Snapshot before the call: writes made by a script that then fails
        // (runtime error, memory limit, deadline) are rolled back, so a
        // failed call applies nothing at all.
        let snapshot = self.vars.borrow().clone();
        let r = self.guarded(HARD_LIMIT, || {
            let f: mlua::Function = self
                .lua
                .load(src)
                .set_name(name)
                .set_mode(mlua::chunk::ChunkMode::Text)
                .eval()?;
            f.call::<()>((opt,))?;
            Ok(())
        });
        if r.is_err() {
            *self.vars.borrow_mut() = snapshot;
        }
        r
    }
}

/// Web stub (wasm32 without `web-luau`): mlua/Luau is not built for
/// wasm32-unknown-unknown without the wasi-sdk sysroot, so no script runs.
/// `call_on_choice` always fails; `game.rs` turns that into the
/// `script_unavailable` telemetry event and the choice proceeds.
#[cfg(all(target_arch = "wasm32", not(feature = "web-luau")))]
pub struct ScriptEngine {
    vars: std::rc::Rc<std::cell::RefCell<BTreeMap<String, ExprValue>>>,
}

#[cfg(all(target_arch = "wasm32", not(feature = "web-luau")))]
impl ScriptEngine {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            vars: std::rc::Rc::default(),
        })
    }

    pub fn set_vars(&self, vars: &BTreeMap<String, ExprValue>) {
        *self.vars.borrow_mut() = vars.clone();
    }

    pub fn take_vars(&self) -> BTreeMap<String, ExprValue> {
        self.vars.borrow().clone()
    }

    pub fn call_on_choice(
        &self,
        _source: &str,
        _script_name: &str,
        _option_id: &str,
    ) -> Result<(), String> {
        Err("script_unavailable".to_string())
    }
}

#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
fn expr_to_lua(lua: &Lua, v: &ExprValue) -> mlua::Result<LuaValue> {
    Ok(match v {
        ExprValue::Nil => LuaValue::Nil,
        ExprValue::Bool(b) => LuaValue::Boolean(*b),
        ExprValue::Num(n) => LuaValue::Number(*n),
        ExprValue::Str(s) => LuaValue::String(lua.create_string(s)?),
        ExprValue::List(l) => {
            let t = lua.create_table()?;
            for item in l {
                t.push(expr_to_lua(lua, item)?)?;
            }
            LuaValue::Table(t)
        }
        ExprValue::Map(m) => {
            let t = lua.create_table()?;
            for (k, val) in m {
                t.set(k.clone(), expr_to_lua(lua, val)?)?;
            }
            LuaValue::Table(t)
        }
    })
}

#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
fn lua_to_expr(v: &LuaValue) -> Result<ExprValue, String> {
    lua_to_expr_depth(v, 0)
}

#[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
fn lua_to_expr_depth(v: &LuaValue, depth: usize) -> Result<ExprValue, String> {
    if depth >= MAX_TABLE_DEPTH {
        return Err(format!("set: tablo {MAX_TABLE_DEPTH} düzeyden daha derin olamaz"));
    }
    match v {
        LuaValue::Nil => Ok(ExprValue::Nil),
        LuaValue::Boolean(b) => Ok(ExprValue::Bool(*b)),
        LuaValue::Number(n) => Ok(ExprValue::Num(*n)),
        // mlua tam sayı değerli sayıları Integer olarak verir.
        LuaValue::Integer(i) => Ok(ExprValue::Num(*i as f64)),
        LuaValue::String(s) => Ok(ExprValue::Str(s.to_str().map_err(|e| e.to_string())?.to_string())),
        LuaValue::Table(t) => {
            let mut entries: Vec<(LuaValue, LuaValue)> = Vec::new();
            for pair in t.clone().pairs::<LuaValue, LuaValue>() {
                entries.push(pair.map_err(|e| e.to_string())?);
            }
            let is_list = !entries.is_empty()
                && entries.iter().all(|(k, _)| match k { LuaValue::Number(n) => n.fract() == 0.0 && *n >= 1.0, LuaValue::Integer(i) => *i >= 1, _ => false });
            if is_list {
                let mut keyed: Vec<(i64, LuaValue)> = entries
                    .into_iter()
                    .map(|(k, val)| match k {
                        LuaValue::Number(n) => (n as i64, val),
                        LuaValue::Integer(i) => (i as i64, val),
                        _ => unreachable!(),
                    })
                    .collect();
                keyed.sort_by_key(|(i, _)| *i);
                let contiguous = keyed.iter().enumerate().all(|(idx, (i, _))| *i == idx as i64 + 1);
                if contiguous {
                    let mut out = Vec::with_capacity(keyed.len());
                    for (_, val) in keyed {
                        out.push(lua_to_expr_depth(&val, depth + 1)?);
                    }
                    return Ok(ExprValue::List(out));
                }
                return Err("set: tablo anahtarları 1..n dizisi ya da metin olmalı".into());
            }
            let mut map = BTreeMap::new();
            for (k, val) in entries {
                match k {
                    LuaValue::String(s) => {
                        let key = s.to_str().map_err(|e| e.to_string())?.to_string();
                        map.insert(key, lua_to_expr_depth(&val, depth + 1)?);
                    }
                    _ => return Err("set: tablo anahtarları metin olmalı".into()),
                }
            }
            Ok(ExprValue::Map(map))
        }
        other => Err(format!("set: desteklenmeyen Luau değeri ({})", other.type_name())),
    }
}

//! İki aday arasındaki fark yalnız bu dosyada: kurulum, kesme kancası,
//! salt okunur genel tablo, koşul derleme.
use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value};
#[cfg(feature = "lua54")]
use mlua::MultiValue;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const NAME: &str = if cfg!(feature = "jit") {
    "luau+codegen"
} else if cfg!(feature = "luau") {
    "luau"
} else {
    "lua54"
};

/// Ürün sınırları (butceler.md: 5 ms sert sınır; eski motor: 64 MiB).
pub const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
pub const HARD_LIMIT: Duration = Duration::from_millis(5);

pub struct Sandbox {
    pub lua: Lua,
    deadline: Rc<Cell<Option<Instant>>>,
}

impl Sandbox {
    pub fn new() -> mlua::Result<Sandbox> {
        let libs = StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::COROUTINE;
        let lua = Lua::new_with(libs, LuaOptions::new())?;
        lua.set_memory_limit(MEMORY_LIMIT)?;
        let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
        install_watchdog(&lua, deadline.clone())?;
        harden(&lua)?;
        Ok(Sandbox { lua, deadline })
    }

    /// Bir betik çağrısını süre sınırıyla çalıştırır.
    pub fn guarded<T>(&self, limit: Duration, f: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
        self.deadline.set(Some(Instant::now() + limit));
        let r = f();
        // Süre aşıldıysa betik pcall ile hatayı yutsa bile sonuç hatadır.
        let expired = self.deadline.take().is_some_and(|d| Instant::now() > d);
        #[cfg(feature = "lua54")]
        if expired {
            self.lua.remove_hook();
            install_watchdog(&self.lua, self.deadline.clone())?;
        }
        match r {
            Ok(_) if expired => Err(mlua::Error::runtime("süre sınırı aşıldı (yutulmuş)")),
            r => r,
        }
    }

    pub fn eval(&self, src: &str) -> mlua::Result<Value> {
        self.guarded(Duration::from_secs(2), || self.lua.load(src).eval())
    }
}

fn expired(d: &Cell<Option<Instant>>) -> mlua::Result<()> {
    match d.get() {
        Some(t) if Instant::now() > t => Err(mlua::Error::runtime("süre sınırı aşıldı")),
        _ => Ok(()),
    }
}

#[cfg(feature = "luau")]
fn install_watchdog(lua: &Lua, deadline: Rc<Cell<Option<Instant>>>) -> mlua::Result<()> {
    // Luau: kesme noktaları döngü geri atlaması ve çağrılarda.
    let d = SendCell(deadline);
    lua.set_interrupt(move |_| {
        expired(d.get())?;
        Ok(mlua::VmState::Continue)
    });
    Ok(())
}

/// Lua 5.4: komut sayacı kancası. Süre dolunca kanca her komuta indirilir;
/// yoksa `while true do pcall(sonsuz) end` hatayı hep içeride yakalar ve
/// dış döngü hiç kesilmez (ilk denemede süreç asılı kaldı).
#[cfg(feature = "lua54")]
fn install_watchdog(lua: &Lua, deadline: Rc<Cell<Option<Instant>>>) -> mlua::Result<()> {
    set_count_hook(lua, SendCell(deadline), 1000)
}

#[cfg(feature = "lua54")]
fn set_count_hook(lua: &Lua, d: SendCell, every: u32) -> mlua::Result<()> {
    lua.set_global_hook(mlua::HookTriggers::new().every_nth_instruction(every), move |lua, _| {
        if let Err(e) = expired(d.get()) {
            if every != 1 {
                set_count_hook(lua, SendCell(d.0.clone()), 1)?;
                lua.set_hook(mlua::HookTriggers::new().every_nth_instruction(1), {
                    let d = SendCell(d.0.clone());
                    move |_, _| {
                        expired(d.get())?;
                        Ok(mlua::VmState::Continue)
                    }
                })?;
            }
            return Err(e);
        }
        Ok(mlua::VmState::Continue)
    })?;
    Ok(())
}

/// `send` özelliği kapalı: kanca aynı iş parçacığında çalışır.
struct SendCell(Rc<Cell<Option<Instant>>>);
impl SendCell {
    fn get(&self) -> &Cell<Option<Instant>> {
        &self.0
    }
}

/// Tehlikeli genel adları sil; kütüphaneleri salt okunur yap.
#[cfg(feature = "luau")]
fn harden(lua: &Lua) -> mlua::Result<()> {
    for name in ["getfenv", "setfenv", "newproxy", "collectgarbage", "loadstring", "require"] {
        lua.globals().set(name, Value::Nil)?;
    }
    Ok(()) // salt okunurluk `seal` içinde: motor API'si kaydedildikten sonra
}

#[cfg(feature = "lua54")]
fn harden(lua: &Lua) -> mlua::Result<()> {
    for name in ["dofile", "loadfile", "load", "require", "collectgarbage", "print", "warn"] {
        lua.globals().set(name, Value::Nil)?;
    }
    // `string.dump` bayt kodu üretir; kaldır.
    lua.globals().get::<Table>("string")?.set("dump", Value::Nil)?;
    Ok(())
}

/// API kaydı bitince çağrılır: genel ortam dondurulur, betik kendi
/// ortamında yazar.
#[cfg(feature = "luau")]
pub fn seal(lua: &Lua) -> mlua::Result<()> {
    lua.sandbox(true)
}

/// Lua 5.4'te yerleşik karşılığı yok: her tablo için vekil + metatable.
#[cfg(feature = "lua54")]
pub fn seal(lua: &Lua) -> mlua::Result<()> {
    let globals = lua.globals();
    let deny = lua.create_function(|_, _: MultiValue| -> mlua::Result<()> {
        Err(mlua::Error::runtime("salt okunur tablo"))
    })?;
    for name in ["math", "string", "table", "rowl"] {
        let Ok(real) = globals.get::<Table>(name) else { continue };
        let proxy = readonly(lua, &real, &deny)?;
        globals.set(name, proxy)?;
    }
    // Metin metodları ("x"):rep gerçek tabloya gider; metatable'ı kilitle.
    lua.load(r#"local mt = getmetatable(""); mt.__metatable = "kilitli""#).exec()?;
    // rawset/rawget vekili delebilir.
    for name in ["rawset", "rawget", "rawequal", "rawlen"] {
        globals.set(name, Value::Nil)?;
    }
    Ok(())
}

#[cfg(feature = "lua54")]
fn readonly(lua: &Lua, real: &Table, deny: &Function) -> mlua::Result<Table> {
    let proxy = lua.create_table()?;
    let mt = lua.create_table()?;
    mt.set("__index", real)?;
    mt.set("__newindex", deny)?;
    mt.set("__metatable", "kilitli")?;
    proxy.set_metatable(Some(mt))?;
    Ok(proxy)
}

/// Veri tablosunu (değişkenler) salt okunur yapar.
#[cfg(feature = "luau")]
pub fn freeze(_lua: &Lua, t: Table) -> mlua::Result<Table> {
    for pair in t.clone().pairs::<Value, Value>() {
        if let Value::Table(child) = pair?.1 {
            freeze(_lua, child)?;
        }
    }
    t.set_readonly(true);
    Ok(t)
}

/// Lua 5.4: iç içe her tablo için vekil kurulur (kopya maliyeti ölçülür).
#[cfg(feature = "lua54")]
pub fn freeze(lua: &Lua, t: Table) -> mlua::Result<Table> {
    let mut children = Vec::new();
    for pair in t.clone().pairs::<Value, Value>() {
        let (k, v) = pair?;
        if let Value::Table(child) = v {
            children.push((k, child));
        }
    }
    for (k, child) in children {
        let p = freeze(lua, child)?;
        t.raw_set(k, p)?;
    }
    let deny = lua.create_function(|_, _: MultiValue| -> mlua::Result<()> {
        Err(mlua::Error::runtime("salt okunur tablo"))
    })?;
    let len = t.raw_len();
    let proxy = readonly(lua, &t, &deny)?;
    let mt = proxy.metatable().expect("vekil");
    mt.set("__len", lua.create_function(move |_, _: MultiValue| Ok(len))?)?;
    Ok(proxy)
}

/// Koşul ifadesini işleve derler. `env` yalnız okunur değişkenleri görür.
pub fn compile_condition(lua: &Lua, env: &Table, expr: &str) -> mlua::Result<Function> {
    lua.load(format!("return ({expr})"))
        .set_name("when")
        .set_mode(mlua::chunk::ChunkMode::Text)
        .set_environment(env.clone())
        .into_function()
}

/// Koşul ortamı: değişkenler + `has`; yazma yasak.
pub fn condition_env(lua: &Lua, vars: &Table) -> mlua::Result<Table> {
    let has = lua.create_function(|_, (list, item): (Table, mlua::LuaString)| {
        for i in 1..=list.len()? {
            if let Value::String(s) = list.get::<Value>(i)? {
                if s == item {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    })?;
    vars.set("has", has)?;
    freeze(lua, vars.clone())
}

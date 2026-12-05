//! K33/K34: mod isolation in Luau. Shared VM with one environment per mod vs one VM per mod.
//!   modiso          — leak/DoS tests in both layouts, permission (capability) tests, VM costs

use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value};
use package_spike::check_path;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const MEM_LIMIT: usize = 16 << 20;

struct Vm {
    lua: Lua,
    deadline: Rc<Cell<Option<Instant>>>,
}

fn new_vm(mem: usize) -> Vm {
    let lua = Lua::new_with(StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::COROUTINE, LuaOptions::new()).unwrap();
    lua.set_memory_limit(mem).unwrap();
    let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
    let d = deadline.clone();
    lua.set_interrupt(move |_| match d.get() {
        Some(t) if Instant::now() > t => Err(mlua::Error::runtime("süre sınırı")),
        _ => Ok(mlua::VmState::Continue),
    });
    for name in ["getfenv", "setfenv", "newproxy", "collectgarbage", "loadstring", "require"] {
        lua.globals().set(name, Value::Nil).unwrap();
    }
    Vm { lua, deadline }
}

impl Vm {
    fn run(&self, env: &Table, src: &str) -> mlua::Result<Value> {
        self.deadline.set(Some(Instant::now() + Duration::from_millis(if src.contains("1048576") { 200 } else { 5 })));
        let r = self.lua.load(src).set_environment(env.clone()).eval::<Value>();
        let expired = self.deadline.take().is_some_and(|d| Instant::now() > d);
        match r {
            Ok(_) if expired => Err(mlua::Error::runtime("süre sınırı (yutulmuş)")),
            r => r,
        }
    }
}

/// A mod's environment: reads fall through to the (sealed) globals, writes stay local.
fn mod_env(lua: &Lua, grants: &[&str], root: &str, store: Rc<std::cell::RefCell<std::collections::HashMap<String, String>>>) -> Table {
    let env = lua.create_table().unwrap();
    let mt = lua.create_table().unwrap();
    mt.set("__index", lua.globals()).unwrap();
    env.set_metatable(Some(mt)).unwrap();
    let rowl = lua.create_table().unwrap();
    rowl.set("version", 1).unwrap();
    if grants.contains(&"files") {
        // Capability: file access scoped to this mod's own folder, checked in Rust.
        let fs = lua.create_table().unwrap();
        let (r1, s1) = (root.to_string(), store.clone());
        fs.set(
            "write",
            lua.create_function(move |_, (p, v): (String, String)| {
                check_path(&p).map_err(|e| mlua::Error::runtime(format!("{e:?}")))?;
                s1.borrow_mut().insert(format!("{r1}/{p}"), v);
                Ok(())
            })
            .unwrap(),
        )
        .unwrap();
        let (r2, s2) = (root.to_string(), store);
        fs.set(
            "read",
            lua.create_function(move |_, p: String| {
                check_path(&p).map_err(|e| mlua::Error::runtime(format!("{e:?}")))?;
                Ok(s2.borrow().get(&format!("{r2}/{p}")).cloned())
            })
            .unwrap(),
        )
        .unwrap();
        fs.set_readonly(true);
        rowl.set("files", fs).unwrap();
    }
    rowl.set_readonly(true);
    env.set("rowl", rowl).unwrap();
    env
}

fn line(name: &str, ok: bool, note: &str) {
    println!("MODISO\t{}\t{name}\t{note}", if ok { "GECTI" } else { "KALDI" });
}

fn short(r: &mlua::Result<Value>) -> String {
    match r {
        Ok(v) => format!("ok:{}", v.type_name()),
        Err(e) => e.to_string().lines().next().unwrap_or("").chars().take(60).collect(),
    }
}

fn isolation() {
    let store = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
    // ---- shared VM, one env per mod
    let vm = new_vm(MEM_LIMIT);
    let a = mod_env(&vm.lua, &["files"], "mods/a", store.clone());
    let b = mod_env(&vm.lua, &[], "mods/b", store.clone());
    vm.lua.sandbox(true).unwrap(); // seal globals + libraries
    let _ = vm.run(&a, "gizli = 42");
    let r = vm.run(&b, "return gizli");
    line("ortak_vm:genel_ad_sizmaz", matches!(r, Ok(Value::Nil)), &short(&r));
    let r = vm.run(&a, "string.upper = function() return 'x' end");
    line("ortak_vm:kutuphane_salt_okunur", r.is_err(), &short(&r));
    let r = vm.run(&a, "getmetatable('').__index = {}");
    line("ortak_vm:metin_metatable_kilitli", r.is_err(), &short(&r));
    let r = vm.run(&a, "rowl.version = 9");
    line("ortak_vm:rowl_salt_okunur", r.is_err(), &short(&r));
    let r = vm.run(&b, "return rowl.files");
    line("izin:izinsiz_mod_dosya_api_gormez", matches!(r, Ok(Value::Nil)), &short(&r));
    for p in ["../b/save.json", "/etc/passwd", "x/../../b", "C:/x", "a\\..\\b"] {
        let r = vm.run(&a, &format!("rowl.files.write({p:?}, 'x')"));
        line(&format!("izin:yol_reddi:{p}"), r.is_err(), &short(&r));
    }
    let r = vm.run(&a, "rowl.files.write('save.json', 'ok') return rowl.files.read('save.json')");
    line("izin:kendi_klasorune_yazar", matches!(&r, Ok(Value::String(s)) if s.to_str().map(|s| s == "ok").unwrap_or(false)), &short(&r));
    let r = vm.run(&a, "rowl.files = nil");
    line("izin:api_tablosu_salt_okunur", r.is_err(), &short(&r));

    // Leak path 1: the engine hands the same table to two mods (event payload).
    let payload = vm.lua.create_table().unwrap();
    payload.set("gold", 10).unwrap();
    a.raw_set("olay", payload.clone()).unwrap();
    b.raw_set("olay", payload.clone()).unwrap();
    let _ = vm.run(&a, "olay.gold = 9999");
    let r = vm.run(&b, "return olay.gold");
    let leaked = matches!(r, Ok(Value::Integer(9999)) | Ok(Value::Number(9999.0)));
    line("risk:paylasilan_tablo_degisir(motor_kopyalamali)", leaked, &format!("B gördü: {}", short(&r)));
    let frozen = vm.lua.create_table().unwrap();
    frozen.set("gold", 10).unwrap();
    frozen.set_readonly(true);
    a.raw_set("olay2", frozen.clone()).unwrap();
    let r = vm.run(&a, "olay2.gold = 9999");
    line("onlem:dondurulmus_olay_tablosu", r.is_err(), &short(&r));

    // Leak path 2: B's function reaches A (e.g. through an engine callback registry).
    let _ = vm.run(&b, "function b_kaydet(v) rowl_b_ozel = v end");
    let bf: Function = b.raw_get("b_kaydet").unwrap();
    a.raw_set("b_islevi", bf).unwrap();
    let _ = vm.run(&a, "b_islevi('A yazdı')");
    let r = vm.run(&b, "return rowl_b_ozel");
    line("risk:baska_modun_islevi_onun_ortaminda_calisir(motor_islev_tasimamali)", matches!(r, Ok(Value::String(_))), &short(&r));

    // DoS: A eats the shared memory budget, B can no longer allocate.
    let _hog = vm.run(&a, "hog = {} for i = 1, 100 do hog[i] = string.rep('z', 1048576) .. i end");
    let r = vm.run(&b, "local t = {} for i = 1, 6 do t[i] = string.rep('q', 1048576) .. i end return #t");
    line("risk:ortak_vm_bellek_kotasi_paylasilir", r.is_err(), &format!("A sonrası B: {}", short(&r)));

    // ---- one VM per mod
    let va = new_vm(MEM_LIMIT);
    let vb = new_vm(MEM_LIMIT);
    let ea = mod_env(&va.lua, &[], "mods/a", store.clone());
    let eb = mod_env(&vb.lua, &[], "mods/b", store.clone());
    va.lua.sandbox(true).unwrap();
    vb.lua.sandbox(true).unwrap();
    let _ = va.run(&ea, "hog = {} for i = 1, 100 do hog[i] = string.rep('z', 1048576) .. i end");
    let r = vb.run(&eb, "local t = {} for i = 1, 6 do t[i] = string.rep('q', 1048576) .. i end return #t");
    line("ayri_vm:bellek_kotasi_ayri", r.is_ok(), &format!("A sonrası B: {}", short(&r)));
    let r = va.run(&ea, "while true do end");
    let after = vb.run(&eb, "return 1");
    line("ayri_vm:sonsuz_dongu_digerini_etkilemez", r.is_err() && after.is_ok(), &short(&r));
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
        .unwrap_or(0)
}

fn costs() {
    // VM creation + base memory.
    let rss0 = rss_kb();
    let t = Instant::now();
    let mut vms = Vec::new();
    for _ in 0..100 {
        let vm = new_vm(MEM_LIMIT);
        vm.lua.sandbox(true).unwrap();
        vms.push(vm);
    }
    let create_us = t.elapsed().as_secs_f64() * 1e6 / 100.0;
    let lua_bytes: usize = vms.iter().map(|v| v.lua.used_memory()).sum::<usize>() / 100;
    let rss_per_vm = (rss_kb().saturating_sub(rss0)) as f64 / 100.0;
    // A small mod (event handler) loaded in each VM.
    let src = "local n = 0 function on_choice(id, gold) n = n + 1 if gold > 100 then return 'rich' end return id end";
    let t = Instant::now();
    for vm in &vms {
        vm.lua.load(src).exec().unwrap();
    }
    let load_us = t.elapsed().as_secs_f64() * 1e6 / 100.0;
    let with_mod: usize = vms.iter().map(|v| v.lua.used_memory()).sum::<usize>() / 100;
    // Per-event call cost: same VM vs dispatch over 20 VMs.
    let f: Function = vms[0].lua.globals().get("on_choice").unwrap();
    let t = Instant::now();
    for i in 0..100_000 {
        let _: Value = f.call(("opt", i % 200)).unwrap();
    }
    let call_ns = t.elapsed().as_nanos() as f64 / 1e5;
    let fs: Vec<Function> = vms.iter().take(20).map(|v| v.lua.globals().get("on_choice").unwrap()).collect();
    let t = Instant::now();
    for i in 0..5_000 {
        for f in &fs {
            let _: Value = f.call(("opt", i % 200)).unwrap();
        }
    }
    let fanout_ns = t.elapsed().as_nanos() as f64 / 1e5;
    // Shared VM, env per mod: env creation cost.
    let vm = new_vm(MEM_LIMIT);
    let store = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
    vm.lua.gc_stop();
    let m0 = vm.lua.used_memory();
    let t = Instant::now();
    let envs: Vec<Table> = (0..100).map(|i| mod_env(&vm.lua, &["files"], &format!("mods/{i}"), store.clone())).collect();
    let env_us = t.elapsed().as_secs_f64() * 1e6 / 100.0;
    let env_bytes = vm.lua.used_memory().saturating_sub(m0) / 100;
    drop(envs);
    println!(
        "MODISO_COST {}",
        serde_json::json!({"arch": std::env::consts::ARCH, "vm_create_us": (create_us*10.0).round()/10.0, "vm_lua_heap_kb": lua_bytes / 1024,
            "vm_rss_kb": rss_per_vm.round(), "vm_with_small_mod_kb": with_mod / 1024, "mod_load_us": (load_us*10.0).round()/10.0,
            "call_ns": call_ns.round(), "call_20_vms_ns_each": fanout_ns.round(),
            "env_create_us": (env_us*10.0).round()/10.0, "env_bytes": env_bytes})
    );
}

fn main() {
    isolation();
    costs();
}

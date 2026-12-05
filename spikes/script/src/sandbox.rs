//! Korumalı alan denemeleri. Her satır: GEÇTİ / KALDI + süre.
use crate::engine::{self, HARD_LIMIT, Sandbox};
use mlua::Value;
use std::time::Instant;

fn line(name: &str, ok: bool, note: &str) {
    println!("sandbox\t{}\t{name}\t{note}", if ok { "GECTI" } else { "KALDI" });
}

fn fresh() -> Sandbox {
    let sb = Sandbox::new().expect("kurulum");
    let rowl = sb.lua.create_table().unwrap();
    rowl.set("version", 1).unwrap();
    sb.lua.globals().set("rowl", rowl).unwrap();
    engine::seal(&sb.lua).expect("seal");
    sb
}

/// Betik hata vermeli; süreç ayakta kalmalı, VM yeniden kullanılabilmeli.
fn must_fail(name: &str, src: &str) {
    // ATLA=a,b : asılı kalan denemeleri atlar. YALNIZ=a : tek denemeyi koşar.
    let listed = |var: &str| std::env::var(var).ok().map(|v| v.split(',').any(|n| n == name));
    if listed("ATLA") == Some(true) || listed("YALNIZ") == Some(false) {
        return;
    }
    let sb = fresh();
    let t = Instant::now();
    let r = sb.guarded(HARD_LIMIT, || sb.lua.load(src).exec());
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let alive = sb.eval("return 1 + 1").is_ok();
    let (ok, why) = match r {
        Err(e) => (alive, e.to_string().lines().next().unwrap_or("").chars().take(70).collect::<String>()),
        Ok(()) => (false, "betik başarılı döndü".into()),
    };
    line(name, ok, &format!("{ms:.2} ms; vm_saglam={alive}; {why}"));
}

fn must_be_nil(expr: &str) {
    let sb = fresh();
    let r = sb.eval(&format!("return {expr}"));
    let ok = matches!(r, Ok(Value::Nil) | Err(_));
    let note = match r {
        Ok(v) => v.type_name().to_string(),
        Err(_) => "hata".into(),
    };
    line(&format!("erisim:{expr}"), ok, &note);
}

pub fn run() {
    for e in [
        "io", "os and os.execute", "os and os.remove", "os and os.getenv", "package", "require",
        "dofile", "loadfile", "load", "loadstring", "debug and debug.sethook", "debug and debug.getregistry",
        "getfenv", "setfenv", "collectgarbage", "string.dump", "ffi", "socket", "newproxy",
    ] {
        must_be_nil(e);
    }
    {
        let sb = fresh();
        let mut names: Vec<String> = sb
            .lua
            .load("local t = {} local g = getfenv and getfenv() or _G for k in pairs(g or {}) do t[#t+1] = k end return t")
            .eval()
            .unwrap_or_default();
        if names.is_empty() {
            names = sb.lua.globals().pairs::<String, Value>().filter_map(|p| p.ok().map(|p| p.0)).collect();
        }
        names.sort();
        println!("sandbox\tBILGI\tgenel_adlar\t{}", names.join(" "));
    }

    must_fail("sonsuz_dongu", "while true do end");
    must_fail("sonsuz_dongu_pcall", "while true do pcall(function() while true do end end) end");
    must_fail("coroutine_pcall_dongu", "while true do coroutine.resume(coroutine.create(function() while true do end end)) end");
    must_fail("sonsuz_dongu_tek_pcall", "pcall(function() while true do end end) return 1");
    must_fail("coroutine_icinde_dongu", "coroutine.wrap(function() while true do end end)()");
    // Hata vermeli ya da zararsız (boş) sonuç dönmeli.
    must_fail("string_rep_2^40", "local s = string.rep('x', 2^40) if #s == 0 then error('boş metin döndü, bellek ayrılmadı') end");
    must_fail("string_rep_2^30", "local s = string.rep('x', 2^30)");
    must_fail("string_rep_200MiB", "local s = string.rep('x', 200*1024*1024)");
    must_fail("karesel_birlestirme", "local s = '' for i = 1, 1e7 do s = s .. 'aaaaaaaaaaaaaaaa' end");
    must_fail("tablo_sisirme", "local t = {} for i = 1, 1e8 do t[i] = i end");
    must_fail("table_create_dev", "local t = table.create and table.create(2^28) or table.unpack({}, 1, 2^28)");
    must_fail("lt_sonsuz_ozyineleme", "local mt = {} mt.__lt = function(a, b) return a < b end local a, b = setmetatable({}, mt), setmetatable({}, mt) return a < b");
    must_fail("index_ozyineleme", "local mt = {} mt.__index = function(t, k) return t[k] end return setmetatable({}, mt).x");
    must_fail("derin_ozyineleme", "local function f() return 1 + f() end return f()");
    must_fail("kotu_siralama", "local t = {} for i = 1, 2e5 do t[i] = i % 7 end table.sort(t, function() return true end) table.sort(t, function() return true end) while true do end");
    must_fail("desen_geri_izleme", "local s = string.rep('a', 3000) return string.find(s, string.rep('a*', 10) .. 'b')");
    must_fail("desen_gsub_dev", "local s = string.rep('a', 100000) return string.match(s, '.-.-.-.-b')");
    must_fail("table_concat_dev", "local p = string.rep('x', 1024*1024) local t = {} for i = 1, 4096 do t[i] = p end return table.concat(t)");

    for (name, src) in [
        ("salt_okunur:string", "string.rep = nil"),
        ("salt_okunur:rowl", "rowl.version = 2"),
        ("salt_okunur:rawset", "rawset(string, 'rep', 1)"),
        ("salt_okunur:metin_metatable", "getmetatable('').__index.upper = function() return 'ELE' end"),
        ("salt_okunur:getmetatable_rowl", "getmetatable(rowl).__index.version = 3"),
    ] {
        must_fail(name, src);
    }
    {
        let sb = fresh();
        let vars = sb.lua.create_table().unwrap();
        let inv = sb.lua.create_table().unwrap();
        inv.push("anahtar").unwrap();
        vars.set("inventory", inv).unwrap();
        vars.set("gold", 10).unwrap();
        let env = engine::condition_env(&sb.lua, &vars).unwrap();
        for expr in [
            "(function() gold = 99 return true end)()",
            "(function() inventory[1] = 'x' return true end)()",
            "(function() yeni = 1 return true end)()",
            "(function() table.insert(inventory, 'x') return true end)()",
        ] {
            let r = engine::compile_condition(&sb.lua, &env, expr)
                .and_then(|f| sb.guarded(HARD_LIMIT, || f.call::<Value>(())));
            line(&format!("kosul_yazamaz:{expr}"), r.is_err(), "");
        }
        // Betik ortamında yazılan genel değişken başka koşuya sızıyor mu?
        let _ = sb.eval("sizinti = 1");
        let leaked = !matches!(sb.eval("return sizinti"), Ok(Value::Nil));
        println!("sandbox\tBILGI\tgenel_yazma_kalici\t{leaked}");
    }
    {
        // Bellek sınırından sonra kullanılan bellek geri dönüyor mu?
        let sb = fresh();
        let before = sb.lua.used_memory();
        let _ = sb.eval("local t = {} for i = 1, 1e8 do t[i] = string.rep('y', 1000) .. i end");
        let _ = sb.lua.gc_collect();
        let _ = sb.lua.gc_collect();
        println!("sandbox\tBILGI\tbellek_once_sonra_bayt\t{before} {}", sb.lua.used_memory());
    }
}

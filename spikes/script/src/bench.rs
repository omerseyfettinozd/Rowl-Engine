//! Hız ölçümleri. Her satır: ad, ortanca ve p99 (ns).
use crate::engine::{self, HARD_LIMIT, Sandbox};
use mlua::{Function, Table, Value};
use std::hint::black_box;
use std::time::Instant;

const COND: &str = r#"gold >= 10 and has(inventory, "anahtar") and affinity.margot >= 5 and not met_evelyn"#;

/// `batch` çağrı birlikte ölçülür (saat çözünürlüğü), örnek başına ns.
fn sample(name: &str, samples: usize, batch: usize, mut f: impl FnMut()) {
    for _ in 0..batch * 10 {
        f();
    }
    let mut v: Vec<f64> = (0..samples)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..batch {
                f();
            }
            t.elapsed().as_nanos() as f64 / batch as f64
        })
        .collect();
    v.sort_by(f64::total_cmp);
    println!(
        "bench\t{name}\tortanca_ns={:.0}\tp99_ns={:.0}",
        v[v.len() / 2],
        v[v.len() * 99 / 100]
    );
}

fn variables(sb: &Sandbox) -> Table {
    let lua = &sb.lua;
    let vars = lua.create_table().unwrap();
    vars.set("gold", 25).unwrap();
    vars.set("met_evelyn", false).unwrap();
    let inv = lua.create_table().unwrap();
    for item in ["fener", "ip", "harita", "mektup", "anahtar"] {
        inv.push(item).unwrap();
    }
    vars.set("inventory", inv).unwrap();
    let aff = lua.create_table().unwrap();
    aff.set("margot", 7).unwrap();
    aff.set("evelyn", 2).unwrap();
    vars.set("affinity", aff).unwrap();
    vars
}

fn setup() -> (Sandbox, Table, Table) {
    let sb = Sandbox::new().unwrap();
    let lua = &sb.lua;
    // Motor API'si: Rust işlevleri.
    let rowl = lua.create_table().unwrap();
    rowl.set("add", lua.create_function(|_, (a, b): (i64, i64)| Ok(a + b)).unwrap()).unwrap();
    rowl.set("say", lua.create_function(|_, s: mlua::LuaString| Ok(s.as_bytes().len())).unwrap()).unwrap();
    lua.globals().set("rowl", rowl).unwrap();
    let state = lua.create_table().unwrap(); // betiğin yazabildiği durum
    state.set("gold", 25).unwrap();
    state.set("visits", 0).unwrap();
    let log = lua.create_table().unwrap();
    engine::seal(lua).unwrap();
    let env = engine::condition_env(lua, &variables(&sb)).unwrap();
    let _ = log;
    (sb, env, state)
}

pub fn run() {
    // VM kurulumu
    sample("vm_kurulum", 200, 1, || {
        black_box(setup());
    });

    let (sb, env, state) = setup();

    let cond = engine::compile_condition(&sb.lua, &env, COND).unwrap();
    assert!(cond.call::<bool>(()).unwrap(), "koşul doğru olmalı");
    sample("kosul_cagri", 2000, 100, || {
        black_box(cond.call::<bool>(()).unwrap());
    });
    sample("kosul_cagri_korumali", 2000, 100, || {
        black_box(sb.guarded(HARD_LIMIT, || cond.call::<bool>(())).unwrap());
    });
    let simple = engine::compile_condition(&sb.lua, &env, "gold >= 10").unwrap();
    sample("kosul_basit", 2000, 100, || {
        black_box(simple.call::<bool>(()).unwrap());
    });
    sample("kosul_derle_ve_cagir", 2000, 1, || {
        let f = engine::compile_condition(&sb.lua, &env, COND).unwrap();
        black_box(f.call::<bool>(()).unwrap());
    });

    // 1000 farklı koşul: derle + önbellek, sonra hepsini değerlendir.
    let exprs: Vec<String> = (0..1000)
        .map(|i| format!(r#"gold >= {} and has(inventory, "anahtar") and affinity.margot >= {}"#, i % 50, i % 9))
        .collect();
    let mut cache: Vec<Function> = Vec::new();
    sample("derle_1000_kosul", 50, 1, || {
        cache = exprs.iter().map(|e| engine::compile_condition(&sb.lua, &env, e).unwrap()).collect();
    });
    sample("degerlendir_1000_kosul", 200, 1, || {
        for f in &cache {
            black_box(f.call::<bool>(()).unwrap());
        }
    });
    println!("bench\tbellek_1000_kosul_sonrasi\tbayt={}", sb.lua.used_memory());

    // on_enter: yazar betiği; durum okur/yazar, motor API'si çağırır.
    let module: Table = sb
        .lua
        .load(
            r#"
            local M = {}
            function M.on_enter(state)
                state.visits = state.visits + 1
                if state.gold >= 10 then
                    state.title = "zengin " .. state.visits % 10
                end
                local total = 0
                for i = 1, 20 do total = rowl.add(total, i) end
                rowl.say(state.title)
                return total
            end
            return M
            "#,
        )
        .eval()
        .unwrap();
    let on_enter: Function = module.get("on_enter").unwrap();
    assert_eq!(on_enter.call::<i64>(&state).unwrap(), 210);
    sample("on_enter", 2000, 20, || {
        black_box(sb.guarded(HARD_LIMIT, || on_enter.call::<Value>(&state)).unwrap());
    });

    // Rust → betik → Rust: tek API çağrısı
    let one: Function = sb.lua.load("return function(a) return rowl.add(a, 1) end").eval().unwrap();
    sample("rust_betik_rust", 2000, 100, || {
        black_box(one.call::<i64>(1).unwrap());
    });
    let loop_api: Function = sb
        .lua
        .load("return function(n) local x = 0 for i = 1, n do x = rowl.add(x, 1) end return x end")
        .eval()
        .unwrap();
    sample("betik_rust_10000", 300, 1, || {
        black_box(loop_api.call::<i64>(10_000).unwrap());
    });

    // Saf yorumlayıcı yükü (JIT farkı burada görünür).
    for (name, src) in [
        (
            "saf_fib24",
            "local function f(n) if n < 2 then return n end return f(n-1) + f(n-2) end return function() return f(24) end",
        ),
        (
            "saf_tablo_dongu",
            "return function() local t = {} for i = 1, 100000 do t[i] = i * 2 end local s = 0 for i = 1, #t do s = s + t[i] % 7 end return s end",
        ),
        (
            "saf_sayi_dongu",
            "return function() local x = 0.5 for i = 1, 1000000 do x = (x * 3.9) * (1 - x) end return x end",
        ),
    ] {
        let chunk = sb.lua.load(src);
        #[cfg(feature = "jit")]
        let chunk = chunk.set_compiler(mlua::chunk::Compiler::new().set_optimization_level(2));
        let f: Function = chunk.eval().unwrap();
        sample(name, 60, 1, || {
            black_box(f.call::<Value>(()).unwrap());
        });
    }

    #[cfg(feature = "jit")]
    {
        // Aynı ikilide codegen kapalı: yüklenen yeni işlevler yorumlanır.
        sb.lua.enable_jit(false);
        let f: Function = sb
            .lua
            .load("local function f(n) if n < 2 then return n end return f(n-1) + f(n-2) end return function() return f(24) end")
            .eval()
            .unwrap();
        sample("saf_fib24_jit_calisma_aninda_kapali", 60, 1, || {
            black_box(f.call::<Value>(()).unwrap());
        });
    }
}

//! K7 betik dili denemesi. Aynı görevler Luau ve Lua 5.4 ile koşulur.
//! Kullanım: script-spike [sandbox|bench|all]
//! Derleme: --features luau | jit | lua54

#[cfg(not(any(feature = "luau", feature = "lua54")))]
compile_error!("--features luau, jit ya da lua54 seçin");

mod bench;
mod engine;
mod sandbox;

fn main() {
    let what = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    println!("# motor={}", engine::NAME);
    if what == "all" || what == "sandbox" {
        sandbox::run();
    }
    if what == "all" || what == "bench" {
        bench::run();
    }
}

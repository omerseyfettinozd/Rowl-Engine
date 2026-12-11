//! Android + Luau kod üretimi: `__clear_cache` NDK'nın builtins kitaplığında,
//! mlua-sys 0.14 onu bağlamıyor.
fn main() {
    println!("cargo:rerun-if-env-changed=NDK_CLANG_RT_DIR");
    let android = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "android");
    if android && std::env::var_os("CARGO_FEATURE_JIT").is_some() {
        if let Ok(dir) = std::env::var("NDK_CLANG_RT_DIR") {
            println!("cargo:rustc-link-search=native={dir}");
            println!("cargo:rustc-link-lib=static=clang_rt.builtins-aarch64-android");
        }
    }
}

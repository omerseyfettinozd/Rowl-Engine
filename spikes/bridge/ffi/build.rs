// İki üretici aynı `extern "C"` yüzeyinden çalışır:
//  (a) csbindgen → C# P/Invoke (dotnet/BridgeBench/Generated/NativeMethods.g.cs)
//  (b) cbindgen  → C başlığı (include/rowl_bridge.h); C# tarafı elle yazılır.
fn main() {
    println!("cargo:rerun-if-changed=src/lib.rs");
    println!("cargo:rerun-if-changed=cbindgen.toml");

    csbindgen::Builder::default()
        .input_extern_file("src/lib.rs")
        .csharp_dll_name("rowl_bridge")
        .csharp_namespace("Rowl.Bridge.Generated")
        .csharp_class_name("NativeMethods")
        .csharp_use_function_pointer(true)
        .generate_csharp_file("../dotnet/BridgeBench/Generated/NativeMethods.g.cs")
        .expect("csbindgen");

    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    cbindgen::Builder::new()
        .with_crate(&dir)
        .with_config(cbindgen::Config::from_file("cbindgen.toml").unwrap())
        .generate()
        .expect("cbindgen")
        .write_to_file("include/rowl_bridge.h");
}

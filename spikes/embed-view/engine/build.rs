// csbindgen 1.9.8 ile C# P/Invoke kodunu üretir.
fn main() {
    println!("cargo:rerun-if-changed=src/lib.rs");

    csbindgen::Builder::default()
        .input_extern_file("src/lib.rs")
        .csharp_dll_name("rowl_embed")
        .csharp_namespace("Rowl.Embed.Generated")
        .csharp_class_name("NativeMethods")
        .csharp_use_function_pointer(true)
        .generate_csharp_file("../host/Shared/Generated/NativeMethods.g.cs")
        .expect("csbindgen");
}

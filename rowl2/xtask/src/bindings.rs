//! Writes the C# side of the bridge from `rowl-ffi`, or looks whether it is up to date.

use std::fs;
use std::path::Path;

const SOURCES: [&str; 2] = ["bridge.rs", "abi.rs"];
const TARGET: &str = "editor/src/Rowl.Bridge/NativeMethods.g.cs";

/// Tells whether the file was as it should be. With `write` it is so afterwards.
pub fn run(write: bool) -> Result<bool, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let told = |what: &Path, error: std::io::Error| format!("{}: {error}", what.display());
    let mut builder = csbindgen::Builder::default()
        .csharp_dll_name("rowl_ffi")
        .csharp_namespace("Rowl.Bridge")
        .csharp_class_name("NativeMethods")
        .csharp_class_accessibility("internal")
        .csharp_use_function_pointer(true);
    for source in SOURCES {
        builder = builder.input_extern_file(root.join("crates/bridge/rowl-ffi/src").join(source));
    }
    let new = std::env::temp_dir().join(format!("rowl-bindings-{}.cs", std::process::id()));
    builder
        .generate_csharp_file(&new)
        .map_err(|error| error.to_string())?;
    let text = fs::read_to_string(&new).map_err(|error| told(&new, error))?;
    fs::remove_file(&new).map_err(|error| told(&new, error))?;
    let target = root.join(TARGET);
    let same = fs::read_to_string(&target).is_ok_and(|old| old == text);
    if write && !same {
        fs::write(&target, text).map_err(|error| told(&target, error))?;
    }
    Ok(same)
}

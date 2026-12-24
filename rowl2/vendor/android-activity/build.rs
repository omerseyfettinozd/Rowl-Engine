fn main() {
    // Enable Cargo's change-detection to avoid re-running build script if
    // irrelvant parts changed. Using build.rs here is just a dummy used to
    // disable the default "rerun on every change" behaviour Cargo has.
    println!("cargo:rerun-if-changed=build.rs");

    // Whether this is used directly in or as a dependency on docs.rs.
    //
    // `cfg(docsrs)` cannot be used, since it's only set for the crate being
    // built, and not for any dependent crates.
    println!("cargo:rustc-check-cfg=cfg(used_on_docsrs)");
    if std::env::var("DOCS_RS").is_ok() {
        println!("cargo:rustc-cfg=used_on_docsrs");
    }
}

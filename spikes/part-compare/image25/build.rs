fn main() {
    println!("cargo:rerun-if-changed=src/wrap.cpp");
    cc::Build::new()
        .cpp(true).std("c++17").opt_level(3).warnings(false)
        .define("BASISD_SUPPORT_KTX2_ZSTD", "0")
        .include("../gen/basis_universal/transcoder")
        .file("../gen/basis_universal/transcoder/basisu_transcoder.cpp")
        .file("src/wrap.cpp")
        .compile("basis25");
}

//! Builds Basis Universal; `vendor/basis_universal/ROWL.md` tells which.

use std::env;
use std::path::PathBuf;

const ENCODER: [&str; 29] = [
    "basisu_backend.cpp",
    "basisu_basis_file.cpp",
    "basisu_comp.cpp",
    "basisu_enc.cpp",
    "basisu_etc.cpp",
    "basisu_frontend.cpp",
    "basisu_gpu_texture.cpp",
    "basisu_pvrtc1_4.cpp",
    "basisu_resampler.cpp",
    "basisu_resample_filters.cpp",
    "basisu_ssim.cpp",
    "basisu_uastc_enc.cpp",
    "basisu_bc7e_scalar.cpp",
    "basisu_dds_export.cpp",
    "basisu_bc7enc.cpp",
    "jpgd.cpp",
    "basisu_bc15_spmd.cpp",
    "basisu_opencl.cpp",
    "pvpngreader.cpp",
    "basisu_uastc_hdr_4x4_enc.cpp",
    "basisu_astc_hdr_6x6_enc.cpp",
    "basisu_astc_hdr_common.cpp",
    "basisu_astc_ldr_common.cpp",
    "basisu_astc_ldr_encode.cpp",
    "basisu_xbc7_encode.cpp",
    "basisu_astc_ldr_fencode.cpp",
    "basisu_tinyexr.cpp",
    "basisu_kernels_sse.cpp",
    "3rdparty/android_astc_decomp.cpp",
];

fn main() {
    let root = PathBuf::from("../../../vendor/basis_universal");
    println!("cargo:rerun-if-changed=src/bridge.cpp");
    println!("cargo:rerun-if-changed={}", root.display());
    let writes = env::var_os("CARGO_FEATURE_ENCODER").is_some();

    let mut zstd = cc::Build::new();
    // Slow code would make tests of pictures take minutes.
    zstd.opt_level(3).warnings(false);
    zstd.flag_if_supported("-fvisibility=hidden");
    let zstd_file = if writes { "zstd.c" } else { "zstddeclib.c" };
    zstd.file(root.join("zstd").join(zstd_file));
    zstd.compile("rowl_basis_zstd");

    let mut cpp = cc::Build::new();
    cpp.cpp(true).std("c++17").opt_level(3).warnings(false);
    // The code needs the first flag to be right.
    for flag in ["-fno-strict-aliasing", "-fvisibility=hidden"] {
        cpp.flag_if_supported(flag);
    }
    for off in [
        "BASISU_SUPPORT_SSE",
        "BASISU_SUPPORT_OPENCL",
        "BASISU_SUPPORT_ASTCENC",
        "BASISU_USE_WUFFS_LDR_LOADER",
    ] {
        cpp.define(off, "0");
    }
    cpp.define("BASISD_SUPPORT_KTX2_ZSTD", "1");
    cpp.include(&root).include(root.join("transcoder"));
    cpp.file(root.join("transcoder/basisu_transcoder.cpp"));
    if writes {
        cpp.define("ROWL_ENCODER", "1");
        for file in ENCODER {
            cpp.file(root.join("encoder").join(file));
        }
    }
    cpp.file("src/bridge.cpp");
    cpp.compile("rowl_basis");
}

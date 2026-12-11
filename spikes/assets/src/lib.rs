//! Shared helpers for the K14 asset-pipeline spike.
//!
//! API notes (verified 2026-12 against ~/.cargo/registry sources and
//! docs.rs, since neither ktx2 0.5 nor basis-universal 0.3.1 is unpacked
//! in the local registry):
//! - ktx2 0.5 is a parser only: `Reader::new(bytes)` validates the header,
//!   DFD bounds and the level index; `reader.levels()` yields
//!   `Level { data, uncompressed_byte_length }`;
//!   `reader.header().supercompression_scheme` is
//!   `Option<SupercompressionScheme>` with `value() -> u32`
//!   (1 = BasisLZ, 2 = Zstandard, 3 = ZLIB; None = 0 = none).
//! - basis-universal 0.3 `Compressor::basis_file()` returns a `.basis`
//!   blob, not a KTX2 file, and the crate exposes no KTX2 writer. The
//!   minimal container written here therefore carries the whole blob as
//!   the single BasisLZ level payload (vkFormat = 0,
//!   supercompressionScheme = 1, uncompressedByteLength = 0 as the KTX2
//!   spec prescribes for BasisLZ) behind an 80-byte header, one 24-byte
//!   level index entry and an empty (4-byte) DFD. This is a spike-local
//!   container layout, not the spec BasisLZ SGD/slice layout; the blob is
//!   the measured payload either way and the container overhead is
//!   112 bytes.
//! - zstd 0.14.5 (verified in ~/.cargo/registry zstd-0.14.5/src/bulk):
//!   `zstd::bulk::compress(data: &[u8], level: i32) -> io::Result<Vec<u8>>`
//!   and `zstd::bulk::decompress(data: &[u8], capacity: usize)
//!   -> io::Result<Vec<u8>>`. The compressor records the frame content
//!   size, so decompressing with capacity = the KTX2
//!   uncompressedByteLength is exact.
//!
//! Zstd supercompression (T1/K14): `write_ktx2_uastc_zstd` writes the
//! same spike container with supercompressionScheme = 2 (Zstandard),
//! level byteLength = compressed length and uncompressedByteLength =
//! the `.basis` blob length, per the KTX2 level-index rules for
//! scheme 2. The decompressed payload is still the `.basis` blob
//! (vkFormat stays 0, "universal/transcode at load"), so the existing
//! basis transcoder path consumes it unchanged and the decoded image
//! is bit-identical to the plain UASTC variant. This is deliberately
//! NOT a toktx/libktx-compatible file (real BasisLZ uses the SGD
//! section); it measures zstd over exactly the bytes the plain spike
//! files carry, which is the quantity K14 asks for.

use std::time::Instant;

use serde::{Deserialize, Serialize};

/// One reference texture of the deterministic test set (prep output).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceEntry {
    pub asset: String,
    pub rgba_file: String,
    pub width: u32,
    pub height: u32,
}

/// One encoded file of the test set (prep output, bench input).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetFile {
    /// Logical asset role: background | character1..3 | ui.
    pub asset: String,
    /// File name inside the set directory.
    pub file: String,
    /// png | webp-lossless | ktx2-uastc | ktx2-etc1s | ktx2-uastc-zstd.
    pub format: String,
    pub width: u32,
    pub height: u32,
    /// True when the encoded payload carries a full mip chain.
    pub mipmaps: bool,
    /// UASTC RDO on/off; None for non-KTX2-UASTC files.
    pub rdo: Option<bool>,
    /// ETC1S quality level; None for non-ETC1S files.
    pub quality: Option<u32>,
    /// zstd supercompression level (3/9/19); None = no zstd layer
    /// (plain KTX2/PNG/WebP). Missing in older set.json files -> None.
    #[serde(default)]
    pub zstd_level: Option<i32>,
    pub bytes: u64,
    /// Production time measured by assets-prep, milliseconds. For zstd
    /// variants this is the marginal zstd-compress + wrap + write time
    /// (the `.basis` blob itself is produced once per plain variant).
    pub encode_ms: f64,
}

/// results/set/set.json written by assets-prep, read by assets-bench.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetManifest {
    pub sources: Vec<SourceEntry>,
    pub files: Vec<SetFile>,
    pub notes: Vec<String>,
}

/// (median, p99, min, max) in the caller's unit; all zeros for empty input.
pub fn stats_ms(samples: &[f64]) -> (f64, f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mut v: Vec<f64> = samples.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let at = |p: f64| v[((v.len() as f64 - 1.0) * p).round() as usize];
    (at(0.5), at(0.99), v[0], v[v.len() - 1])
}

/// Current resident set size in KiB from /proc/self/status (Linux/Android).
pub fn rss_kb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

/// Number of mip levels for a full chain down to 1x1, or 1 without mips.
pub fn mip_level_count(width: u32, height: u32, mipmaps: bool) -> u32 {
    if !mipmaps {
        return 1;
    }
    let m = width.min(height).max(1);
    32 - m.leading_zeros()
}

/// Theoretical GPU bytes of a texture: per-level ceil blocks times the
/// format block byte size, summed over all mip levels.
pub fn gpu_texture_bytes(format: wgpu::TextureFormat, width: u32, height: u32, levels: u32) -> u64 {
    let (bw, bh) = format.block_dimensions();
    let block = format.block_copy_size(None).unwrap_or(4) as u64;
    let (mut w, mut h) = (width.max(1), height.max(1));
    let mut total = 0u64;
    for _ in 0..levels.max(1) {
        total += (w.div_ceil(bw) as u64) * (h.div_ceil(bh) as u64) * block;
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    total
}

fn align_up(v: u32, align: u32) -> u32 {
    v.div_ceil(align) * align
}

/// Shared container writer behind `write_ktx2_basis` and
/// `write_ktx2_uastc_zstd`. Layout: 80 B header, 24 B level index,
/// 4 B DFD total length (empty DFD), padding to 8, then the payload.
/// `scheme` is the raw supercompressionScheme value (1 or 2);
/// `uncompressed_len` is written to the level index verbatim
/// (0 for BasisLZ, the blob length for Zstandard).
fn write_ktx2_container(
    payload: &[u8],
    uncompressed_len: u64,
    scheme: u32,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let header_len: u32 = 80;
    let level_index_len: u32 = 24;
    let dfd_offset = header_len + level_index_len;
    let dfd_len: u32 = 4;
    let data_offset = align_up(dfd_offset + dfd_len, 8);

    let mut out = Vec::with_capacity(data_offset as usize + payload.len());
    out.extend_from_slice(&ktx2::MAGIC);
    // vkFormat=0 (undefined/universal), typeSize=1, w, h, depth=0,
    // layerCount=1, faceCount=1, levelCount=1, supercompression=scheme.
    for v in [0u32, 1, width, height, 0, 1, 1, 1, scheme] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    // Index: DFD offset/length, KVD (absent), SGD (absent).
    out.extend_from_slice(&dfd_offset.to_le_bytes());
    out.extend_from_slice(&dfd_len.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    // Level index entry 0: offset, byte length (stored), uncompressed length.
    out.extend_from_slice(&(data_offset as u64).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(&uncompressed_len.to_le_bytes());
    // DFD section: only its total-length field (empty DFD block list).
    out.extend_from_slice(&dfd_len.to_le_bytes());
    out.resize(data_offset as usize, 0);
    out.extend_from_slice(payload);
    debug_assert_eq!(out.len(), data_offset as usize + payload.len());
    out
}

/// Wrap a `.basis` blob in the spike KTX2 container described at the top
/// of this file (supercompressionScheme = 1, BasisLZ).
pub fn write_ktx2_basis(blob: &[u8], width: u32, height: u32) -> Vec<u8> {
    write_ktx2_container(blob, 0, 1, width, height)
}

/// zstd levels measured for the K14 supercompression spike.
pub const KTX2_ZSTD_LEVELS: [i32; 3] = [3, 9, 19];

/// Wrap a `.basis` blob in the spike KTX2 container with zstd
/// supercompression: the blob is compressed as the single level
/// payload, supercompressionScheme = 2 (Zstandard), level byteLength
/// = compressed length, uncompressedByteLength = blob length.
/// `zstd_level` is passed to zstd verbatim (3, 9 and 19 are measured).
pub fn write_ktx2_uastc_zstd(
    blob: &[u8],
    width: u32,
    height: u32,
    zstd_level: i32,
) -> Result<Vec<u8>, String> {
    let compressed = zstd::bulk::compress(blob, zstd_level)
        .map_err(|e| format!("zstd sıkıştırma başarısız (seviye {zstd_level}): {e}"))?;
    Ok(write_ktx2_container(&compressed, blob.len() as u64, 2, width, height))
}

/// Level-index facts of a spike KTX2 file, for bench reporting.
#[derive(Debug, Clone, Copy)]
pub struct Ktx2LevelInfo {
    /// Raw supercompressionScheme: 0 none, 1 BasisLZ, 2 Zstandard.
    pub scheme: u32,
    /// Stored (possibly compressed) level payload length in bytes.
    pub byte_length: u64,
    /// Level length after supercompression removal (0 for BasisLZ).
    pub uncompressed_byte_length: u64,
}

/// Read the level-index facts of the first level of a spike KTX2 file.
pub fn ktx2_level_info(bytes: &[u8]) -> Result<Ktx2LevelInfo, String> {
    let reader = ktx2::Reader::new(bytes)
        .map_err(|_| "KTX2 kapsayıcısı ayrıştırılamadı".to_string())?;
    let level = reader
        .levels()
        .next()
        .ok_or_else(|| "KTX2 kayıtlarında düzey yok".to_string())?;
    Ok(Ktx2LevelInfo {
        scheme: reader
            .header()
            .supercompression_scheme
            .map(|s| s.value())
            .unwrap_or(0),
        byte_length: level.data.len() as u64,
        uncompressed_byte_length: level.uncompressed_byte_length,
    })
}

/// Extract the basis blob from a spike KTX2 container via the ktx2
/// parser, removing zstd supercompression when scheme = 2. Returns
/// the blob plus the time spent inside zstd decompression itself
/// (milliseconds; None for plain BasisLZ/none payloads, where there
/// is nothing to decompress). The ktx2 parse cost is not included in
/// either figure; the caller's outer decode timer covers it.
pub fn basis_blob_timed(bytes: &[u8]) -> Result<(Vec<u8>, Option<f64>), String> {
    let reader = ktx2::Reader::new(bytes)
        .map_err(|_| "KTX2 kapsayıcısı ayrıştırılamadı".to_string())?;
    let scheme = reader
        .header()
        .supercompression_scheme
        .map(|s| s.value())
        .unwrap_or(0);
    let level = reader
        .levels()
        .next()
        .ok_or_else(|| "KTX2 kayıtlarında düzey yok".to_string())?;
    match scheme {
        2 => {
            let expected = level.uncompressed_byte_length;
            if expected == 0 {
                return Err(
                    "KTX2 Zstandard düzeyinde uncompressedByteLength 0 olamaz".to_string(),
                );
            }
            let t = Instant::now();
            let blob = zstd::bulk::decompress(level.data, expected as usize)
                .map_err(|e| format!("KTX2 zstd çözme başarısız: {e}"))?;
            let ms = t.elapsed().as_secs_f64() * 1e3;
            if blob.len() as u64 != expected {
                return Err(format!(
                    "KTX2 zstd çözme boyutu uyumsuz: {} bayt, beklenen {expected}",
                    blob.len()
                ));
            }
            Ok((blob, Some(ms)))
        }
        // 1 = BasisLZ (spike plain files), 0 = none: payload is the blob.
        0 | 1 => Ok((level.data.to_vec(), None)),
        other => Err(format!(
            "desteklenmeyen KTX2 süper sıkıştırma şeması: {other} (beklenen 1 BasisLZ veya 2 Zstandard)"
        )),
    }
}

/// Extract the basis blob from a spike KTX2 container via the ktx2
/// parser (zstd-decompressed when scheme = 2; see `basis_blob_timed`).
pub fn basis_blob(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(basis_blob_timed(bytes)?.0)
}

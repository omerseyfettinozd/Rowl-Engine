//! Shared helpers for the K14 asset-pipeline spike.
//!
//! API notes (verified 2026-12 against ~/.cargo/registry sources and
//! docs.rs, since neither ktx2 0.5 nor basis-universal 0.3.1 is unpacked
//! in the local registry):
//! - ktx2 0.5 is a parser only: `Reader::new(bytes)` validates the header,
//!   DFD bounds and the level index; `reader.levels()` yields
//!   `Level { data, uncompressed_byte_length }`.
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
    /// png | webp-lossless | ktx2-uastc | ktx2-etc1s.
    pub format: String,
    pub width: u32,
    pub height: u32,
    /// True when the encoded payload carries a full mip chain.
    pub mipmaps: bool,
    /// UASTC RDO on/off; None for non-KTX2-UASTC files.
    pub rdo: Option<bool>,
    /// ETC1S quality level; None for non-ETC1S files.
    pub quality: Option<u32>,
    pub bytes: u64,
    /// Production time measured by assets-prep, milliseconds.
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

/// Wrap a `.basis` blob in the spike KTX2 container described at the top
/// of this file. Layout: 80 B header, 24 B level index, 4 B DFD total
/// length (empty DFD), padding to 8, then the blob.
pub fn write_ktx2_basis(blob: &[u8], width: u32, height: u32) -> Vec<u8> {
    let header_len: u32 = 80;
    let level_index_len: u32 = 24;
    let dfd_offset = header_len + level_index_len;
    let dfd_len: u32 = 4;
    let data_offset = align_up(dfd_offset + dfd_len, 8);

    let mut out = Vec::with_capacity(data_offset as usize + blob.len());
    out.extend_from_slice(&ktx2::MAGIC);
    // vkFormat=0 (undefined/universal), typeSize=1, w, h, depth=0,
    // layerCount=1, faceCount=1, levelCount=1, supercompression=1 (BasisLZ).
    for v in [0u32, 1, width, height, 0, 1, 1, 1, 1] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    // Index: DFD offset/length, KVD (absent), SGD (absent).
    out.extend_from_slice(&dfd_offset.to_le_bytes());
    out.extend_from_slice(&dfd_len.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    // Level index entry 0: offset, byte length, uncompressed length (0 = BasisLZ).
    out.extend_from_slice(&(data_offset as u64).to_le_bytes());
    out.extend_from_slice(&(blob.len() as u64).to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    // DFD section: only its total-length field (empty DFD block list).
    out.extend_from_slice(&dfd_len.to_le_bytes());
    out.resize(data_offset as usize, 0);
    out.extend_from_slice(blob);
    debug_assert_eq!(out.len(), data_offset as usize + blob.len());
    out
}

/// Extract the basis blob from a spike KTX2 container via the ktx2 parser.
pub fn basis_blob(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let reader = ktx2::Reader::new(bytes.to_vec())
        .map_err(|_| "KTX2 kapsayıcısı ayrıştırılamadı".to_string())?;
    let level = reader
        .levels()
        .next()
        .ok_or_else(|| "KTX2 kayıtlarında düzey yok".to_string())?;
    Ok(level.data.to_vec())
}

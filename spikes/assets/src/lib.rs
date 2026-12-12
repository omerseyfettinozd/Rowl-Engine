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
//!
//! AVIF candidate (K14, second round): encoding is ravif 0.13
//! (pure Rust / rav1e, `BitDepth::Eight`, 4:4:4, full range, the
//! image crate's cavif defaults q80/speed 4) and decoding is rav1d
//! 1.1 (pure Rust dav1d port, same build as spikes/video) behind a
//! item (v0 pitm/iloc, absolute extents in mdat) plus, for
//! non-opaque input, one alpha item (monochrome AV1, `auxl` iref
//! from the alpha item to the primary and an `auxC` property with
//! the alpha URN), `avif_items` extracts both items' AV1 payloads
//! and `decode_avif_rgba` converts the rav1d pictures (color:
//! 8-bit I444, full range, BT.601/BT.709 or Identity/GBR only;
//! alpha: 8-bit I400 luma plane) to tight RGBA8. Opaque files
//! (single item, no auxl/auxC) keep decoding exactly as before
//! (alpha 255). Encoding uses UnassociatedDirty, not ravif's
//! default UnassociatedClean: the clean mode rewrites RGB in
//! transparent pixels (measured on character1: PSNR-RGB 15.4 dB
//! vs 41.7 dB with dirty, file 77 KB vs 108 KB at q80), which
//! would make the bench's RGB PSNR against the source reference
//! incomparable with the PNG/WebP/KTX2 formats.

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
    /// png | webp-lossless | avif | ktx2-uastc | ktx2-etc1s | ktx2-uastc-zstd.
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

// ---------------------------------------------------------------------------
// AVIF candidate (see module header): ravif encode, rav1d decode.
// ---------------------------------------------------------------------------

/// ravif quality (1..=100) for the AVIF variants. 80 is the cavif /
/// image-crate AVIF encoder default.
pub const AVIF_QUALITY: f32 = 80.0;
/// rav1e speed preset (1 = slowest/best, 10 = fastest). 4 is the
/// cavif / image-crate AVIF encoder default.
pub const AVIF_SPEED: u8 = 4;

/// Encode tight RGBA8 pixels as a ravif AVIF file (8-bit, 4:4:4,
/// full range). Non-opaque input additionally writes a monochrome
/// alpha AV1 item (ravif encodes it whenever any pixel has
/// alpha != 255 and omits it for fully opaque input, so opaque
/// files stay single-item as before). Alpha uses the same quality
/// as colour (`AVIF_QUALITY`); `UnassociatedDirty` keeps the
/// source RGB in transparent pixels so bench PSNR stays
/// comparable across formats (see module header).
/// `decode_avif_rgba` below reads the alpha item back.
pub fn encode_avif_rgba(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(format!(
            "AVIF kodlama girdisi uyumsuz: {} bayt, beklenen {expected} ({width}x{height} RGBA)",
            rgba.len()
        ));
    }
    let pixels: Vec<ravif::RGBA8> = rgba
        .chunks_exact(4)
        .map(|px| ravif::RGBA8::new(px[0], px[1], px[2], px[3]))
        .collect();
    let img = ravif::Img::new(pixels.as_slice(), width as usize, height as usize);
    let encoded = ravif::Encoder::new()
        .with_quality(AVIF_QUALITY)
        .with_alpha_quality(AVIF_QUALITY)
        .with_alpha_color_mode(ravif::AlphaColorMode::UnassociatedDirty)
        .with_speed(AVIF_SPEED)
        .with_bit_depth(ravif::BitDepth::Eight)
        .encode_rgba(img)
        .map_err(|e| format!("AVIF kodlanamadı: {e}"))?;
    Ok(encoded.avif_file)
}

fn be_u16(bytes: &[u8], off: usize) -> Result<u16, String> {
    bytes
        .get(off..off + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| "AVIF kutusu kesik: kutu başlığı okunamadı".to_string())
}

fn be_u32(bytes: &[u8], off: usize) -> Result<u32, String> {
    bytes
        .get(off..off + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| "AVIF kutusu kesik: kutu başlığı okunamadı".to_string())
}

/// One box header: payload range is `data` and type bytes are in
/// `bytes[start - 4..start]` (callers compare `typ` instead).
struct AvifBox {
    typ: [u8; 4],
    data: std::ops::Range<usize>,
    end: usize,
}

fn next_avif_box(bytes: &[u8], off: usize, limit: usize) -> Result<Option<AvifBox>, String> {
    if off >= limit {
        return Ok(None);
    }
    let size32 = be_u32(bytes, off)?;
    let typ = bytes
        .get(off + 4..off + 8)
        .ok_or_else(|| "AVIF kutusu kesik: kutu türü yok".to_string())?;
    let mut typ_arr = [0u8; 4];
    typ_arr.copy_from_slice(typ);
    let (header, total) = if size32 == 1 {
        // 64-bit largesize follows the type.
        let large = bytes
            .get(off + 8..off + 16)
            .ok_or_else(|| "AVIF kutusu kesik: 64 bit boyutu yok".to_string())?;
        let mut b = [0u8; 8];
        b.copy_from_slice(large);
        (16usize, u64::from_be_bytes(b))
    } else if size32 == 0 {
        (8usize, (limit - off) as u64)
    } else {
        (8usize, size32 as u64)
    };
    if total < header as u64 || off as u64 + total > limit as u64 {
        return Err(format!(
            "AVIF kutusu sınır dışı: {:?} (ofset {off}, boyut {total}, sınır {limit})",
            String::from_utf8_lossy(&typ_arr)
        ));
    }
    let total = total as usize;
    Ok(Some(AvifBox {
        typ: typ_arr,
        data: off + header..off + total,
        end: off + total,
    }))
}

fn read_be_uint(bytes: &[u8], pos: &mut usize, size: usize) -> Result<u64, String> {
    if size > 8 {
        return Err(format!("desteklenmeyen AVIF alan boyutu: {size}"));
    }
    let raw = bytes
        .get(*pos..*pos + size)
        .ok_or_else(|| "AVIF iloc kutusu kesik".to_string())?;
    *pos += size;
    Ok(raw.iter().fold(0u64, |v, b| (v << 8) | *b as u64))
}

/// URNs that mark an `auxC` property as the alpha channel (the
/// mpegB CIC derivation used by ravif/avif-serialize, and the
/// older HEVC aux-id form other encoders write).
const AVIF_ALPHA_URNS: [&[u8]; 2] = [
    b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha",
    b"urn:mpeg:hevc:2015:auxid:1",
];

/// The AV1 payloads of one AVIF file: the primary (colour) item
/// and, for non-opaque files, the alpha auxiliary item.
struct AvifItems {
    primary: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

/// Extract the primary and alpha items' AV1 payloads from a
/// ravif-written AVIF file: find `meta`, read its v0 `pitm`
/// (primary item id) and v0 `iloc` (absolute file-offset extents,
/// as avif-serialize writes them) for every item, then resolve
/// the alpha item three ways that must agree: the `auxl` iref
/// (alpha item -> primary item) and the `auxC` URN property
/// assigned to an item via `ipma`/`ipco` (`AVIF_ALPHA_URNS`).
/// Single-item files have no alpha item. A `prem` iref
/// (premultiplied alpha) is refused: this decoder returns the
/// stored (unassociated) samples, never a premultiplied decode.
fn avif_items(bytes: &[u8]) -> Result<AvifItems, String> {
    let mut meta: Option<AvifBox> = None;
    let mut off = 0usize;
    while let Some(b) = next_avif_box(bytes, off, bytes.len())? {
        if &b.typ == b"meta" {
            meta = Some(b);
            break;
        }
        off = b.end;
    }
    let meta = meta.ok_or_else(|| "AVIF meta kutusu bulunamadı".to_string())?;

    // meta is a FullBox: skip version/flags, then scan child boxes.
    let (mut pitm, mut iloc, mut iref, mut iprp) = (
        None::<std::ops::Range<usize>>,
        None::<std::ops::Range<usize>>,
        None::<std::ops::Range<usize>>,
        None::<std::ops::Range<usize>>,
    );
    let mut off = meta.data.start + 4;
    while let Some(b) = next_avif_box(bytes, off, meta.data.end)? {
        match &b.typ {
            b"pitm" => pitm = Some(b.data.clone()),
            b"iloc" => iloc = Some(b.data.clone()),
            b"iref" => iref = Some(b.data.clone()),
            b"iprp" => iprp = Some(b.data.clone()),
            _ => {}
        }
        off = b.end;
    }
    let pitm = pitm.ok_or_else(|| "AVIF pitm kutusu bulunamadı".to_string())?;
    let primary_id = match bytes.get(pitm.start) {
        Some(0) => be_u16(bytes, pitm.start + 4)? as u32,
        Some(1) => be_u32(bytes, pitm.start + 4)?,
        other => {
            return Err(format!(
                "desteklenmeyen pitm sürümü: {:?} (ravif v0 yazar)",
                other
            ))
        }
    };
    let iloc = iloc.ok_or_else(|| "AVIF iloc kutusu bulunamadı".to_string())?;
    if bytes.get(iloc.start) != Some(&0) {
        return Err("desteklenmeyen iloc sürümü (ravif v0 yazar)".to_string());
    }
    let mut pos = iloc.start + 4;
    let sizes = *bytes
        .get(pos)
        .ok_or_else(|| "AVIF iloc kutusu kesik".to_string())?;
    let (offset_size, length_size) = ((sizes >> 4) as usize, (sizes & 0xF) as usize);
    pos += 1;
    let base_size = (*bytes
        .get(pos)
        .ok_or_else(|| "AVIF iloc kutusu kesik".to_string())? >> 4) as usize;
    pos += 1;
    let item_count = be_u16(bytes, pos)? as usize;
    pos += 2;
    let mut coded_items: Vec<(u32, Vec<u8>)> = Vec::with_capacity(item_count);
    for _ in 0..item_count {
        let item_id = be_u16(bytes, pos)? as u32;
        pos += 2;
        let data_ref = be_u16(bytes, pos)?;
        pos += 2;
        if data_ref != 0 {
            return Err(format!("harici veri başvurulu iloc öğesi desteklenmiyor: {data_ref}"));
        }
        let base_offset = read_be_uint(bytes, &mut pos, base_size)?;
        let extent_count = be_u16(bytes, pos)? as usize;
        pos += 2;
        let mut coded = Vec::new();
        for _ in 0..extent_count {
            let extent_off = read_be_uint(bytes, &mut pos, offset_size)?;
            let extent_len = read_be_uint(bytes, &mut pos, length_size)? as usize;
            let start = (base_offset + extent_off) as usize;
            let slice = bytes
                .get(start..start + extent_len)
                .ok_or_else(|| "AVIF öğe uzantısı dosya sınırları dışında".to_string())?;
            coded.extend_from_slice(slice);
        }
        if coded.is_empty() {
            return Err(format!("AVIF iloc öğesi {item_id} uzantısı yok"));
        }
        coded_items.push((item_id, coded));
    }
    let primary = coded_items
        .iter()
        .find(|(id, _)| *id == primary_id)
        .map(|(_, coded)| coded.clone())
        .ok_or_else(|| "AVIF birincil öğe iloc içinde yok".to_string())?;

    // auxl/prem references (iref is a FullBox of reference boxes).
    let (mut alpha_auxl, mut premultiplied) = (None::<u32>, false);
    if let Some(iref) = &iref {
        if bytes.get(iref.start) != Some(&0) {
            return Err("desteklenmeyen iref sürümü (ravif v0 yazar)".to_string());
        }
        let mut off = iref.start + 4;
        while let Some(b) = next_avif_box(bytes, off, iref.end)? {
            let from_id = be_u16(bytes, b.data.start)? as u32;
            let ref_count = be_u16(bytes, b.data.start + 2)? as usize;
            let mut targets = Vec::with_capacity(ref_count);
            for i in 0..ref_count {
                targets.push(be_u16(bytes, b.data.start + 4 + i * 2)? as u32);
            }
            if &b.typ == b"auxl" && targets.contains(&primary_id) {
                if alpha_auxl.is_some_and(|prev| prev != from_id) {
                    return Err("AVIF içinde birden çok auxl alfa öğesi var".to_string());
                }
                alpha_auxl = Some(from_id);
            }
            // ravif writes prem as primary -> alpha when set.
            if &b.typ == b"prem" && (from_id == primary_id || targets.contains(&primary_id)) {
                premultiplied = true;
            }
            off = b.end;
        }
    }
    if premultiplied {
        return Err(
            "önceden çarpılmış (premultiplied) alfa AVIF desteklenmiyor (prem başvurusu var)"
                .to_string(),
        );
    }

    // auxC URN properties (ipco order, 1-based) and their ipma
    // assignments: the alpha item is the one carrying an alpha URN.
    let mut alpha_auxc: Option<u32> = None;
    if let Some(iprp) = &iprp {
        let (mut ipco, mut ipma) = (None::<std::ops::Range<usize>>, None::<std::ops::Range<usize>>);
        let mut off = iprp.start;
        while let Some(b) = next_avif_box(bytes, off, iprp.end)? {
            match &b.typ {
                b"ipco" => ipco = Some(b.data.clone()),
                b"ipma" => ipma = Some(b.data.clone()),
                _ => {}
            }
            off = b.end;
        }
        let mut alpha_prop_ids: Vec<u32> = Vec::new();
        if let Some(ipco) = &ipco {
            let mut off = ipco.start;
            let mut prop_id = 0u32;
            while let Some(b) = next_avif_box(bytes, off, ipco.end)? {
                prop_id += 1;
                if &b.typ == b"auxC" {
                    // FullBox: NUL-terminated URN follows version/flags.
                    let urn = bytes
                        .get(b.data.start + 4..b.data.end)
                        .ok_or_else(|| "AVIF auxC kutusu kesik".to_string())?;
                    let urn = urn.strip_suffix(&[0]).unwrap_or(urn);
                    if AVIF_ALPHA_URNS.contains(&urn) {
                        alpha_prop_ids.push(prop_id);
                    }
                }
                off = b.end;
            }
        }
        if !alpha_prop_ids.is_empty() {
            let ipma = ipma.ok_or_else(|| "AVIF ipma kutusu bulunamadı (auxC var)".to_string())?;
            let version = *bytes
                .get(ipma.start)
                .ok_or_else(|| "AVIF ipma kutusu kesik".to_string())?;
            // flags bit 0: 2-byte property indices, else 1-byte.
            let prop_size = if bytes.get(ipma.start + 3).is_some_and(|f| f & 1 != 0) {
                2usize
            } else {
                1usize
            };
            let entry_count = be_u32(bytes, ipma.start + 4)? as usize;
            let mut pos = ipma.start + 8;
            for _ in 0..entry_count {
                let item_id = if version == 1 {
                    let v = be_u32(bytes, pos)? as u32;
                    pos += 4;
                    v
                } else if version == 0 {
                    let v = be_u16(bytes, pos)? as u32;
                    pos += 2;
                    v
                } else {
                    return Err(format!("desteklenmeyen ipma sürümü: {version}"));
                };
                let assoc_count = *bytes
                    .get(pos)
                    .ok_or_else(|| "AVIF ipma kutusu kesik".to_string())? as usize;
                pos += 1;
                let mut has_alpha_prop = false;
                for _ in 0..assoc_count {
                    let raw = read_be_uint(bytes, &mut pos, prop_size)?;
                    let prop = if prop_size == 2 { raw & 0x7FFF } else { raw & 0x7F } as u32;
                    if alpha_prop_ids.contains(&prop) {
                        has_alpha_prop = true;
                    }
                }
                if has_alpha_prop {
                    if alpha_auxc.is_some_and(|prev| prev != item_id) {
                        return Err("AVIF içinde birden çok auxC alfa öğesi var".to_string());
                    }
                    alpha_auxc = Some(item_id);
                }
            }
        }
    }

    let alpha_id = match (alpha_auxl, alpha_auxc) {
        (Some(a), Some(b)) if a != b => {
            return Err(format!(
                "AVIF alfa öğesi uyumsuz: auxl {a}, auxC {b}"
            ));
        }
        (Some(a), _) => Some(a),
        (_, Some(b)) => Some(b),
        (None, None) => None,
    };
    let alpha = alpha_id
        .map(|id| {
            coded_items
                .iter()
                .find(|(item_id, _)| *item_id == id)
                .map(|(_, coded)| coded.clone())
                .ok_or_else(|| format!("AVIF alfa öğesi ({id}) iloc içinde yok"))
        })
        .transpose()?;
    Ok(AvifItems { primary, alpha })
}

/// rav1d dav1d_* C-ABI wrapper, copied from spikes/video's rav1d_ffi
/// (same 1.1 API and usage, trimmed to open/send/get/unref/close).
mod avif_rav1d {
    use rav1d::include::dav1d::data::Dav1dData;
    use rav1d::include::dav1d::dav1d::Dav1dSettings;
    use rav1d::include::dav1d::picture::Dav1dPicture;
    use std::ffi::{c_int, c_void};
    use std::ptr::{self, NonNull};

    const EAGAIN: c_int = -11;

    unsafe extern "C" {
        fn dav1d_default_settings(s: NonNull<Dav1dSettings>);
        fn dav1d_open(c_out: *mut *mut c_void, s: *mut Dav1dSettings) -> c_int;
        fn dav1d_send_data(c: *mut c_void, inp: *mut Dav1dData) -> c_int;
        fn dav1d_get_picture(c: *mut c_void, out: *mut Dav1dPicture) -> c_int;
        fn dav1d_picture_unref(p: *mut Dav1dPicture);
        fn dav1d_close(c_out: *mut *mut c_void);
        fn dav1d_data_create(buf: *mut Dav1dData, sz: usize) -> *mut u8;
        fn dav1d_data_unref(buf: *mut Dav1dData);
    }

    pub struct Decoder {
        ctx: *mut c_void,
    }

    impl Decoder {
        pub fn open_auto_threads() -> Result<Self, String> {
            unsafe {
                let mut settings = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
                let sp = NonNull::new(settings.as_mut_ptr()).unwrap();
                dav1d_default_settings(sp);
                // n_threads stays at the dav1d default (0 = auto).
                let mut ctx: *mut c_void = ptr::null_mut();
                let rc = dav1d_open(&mut ctx, settings.as_mut_ptr());
                if rc != 0 || ctx.is_null() {
                    return Err(format!("rav1d dav1d_open hata kodu {rc}"));
                }
                Ok(Self { ctx })
            }
        }

        pub fn send_whole(&mut self, pkt: &[u8]) -> Result<(), String> {
            unsafe {
                let mut data = Dav1dData::default();
                let dst = dav1d_data_create(&mut data, pkt.len());
                if dst.is_null() {
                    return Err("rav1d dav1d_data_create başarısız".to_string());
                }
                ptr::copy_nonoverlapping(pkt.as_ptr(), dst, pkt.len());
                let rc = dav1d_send_data(self.ctx, &mut data);
                let left = data.sz;
                dav1d_data_unref(&mut data);
                if rc != 0 && rc != EAGAIN {
                    return Err(format!("rav1d dav1d_send_data hata kodu {rc}"));
                }
                if left > 0 {
                    return Err("rav1d kısmi gönderim (beklenmedik)".to_string());
                }
                Ok(())
            }
        }

        pub fn get_picture(&mut self, pic: &mut Dav1dPicture) -> Result<bool, String> {
            unsafe {
                *pic = Dav1dPicture::default();
                let rc = dav1d_get_picture(self.ctx, pic);
                if rc == 0 {
                    Ok(true)
                } else if rc == EAGAIN {
                    Ok(false)
                } else {
                    Err(format!("rav1d dav1d_get_picture hata kodu {rc}"))
                }
            }
        }

        pub fn unref_picture(&self, pic: &mut Dav1dPicture) {
            unsafe {
                dav1d_picture_unref(pic);
            }
        }
    }

    impl Drop for Decoder {
        fn drop(&mut self) {
            unsafe {
                dav1d_close(&mut self.ctx);
            }
        }
    }
}

//? Decode one AV1 item with rav1d and hand the live picture to
//? `f`; the picture is unreferenced after `f` returns (converted
//? values must be copied out inside the closure).
fn decode_av1_item<T, F>(coded: &[u8], f: F) -> Result<T, String>
where
    F: FnOnce(&rav1d::include::dav1d::picture::Dav1dPicture) -> Result<T, String>,
{
    use rav1d::include::dav1d::picture::Dav1dPicture;

    let mut dec = avif_rav1d::Decoder::open_auto_threads()?;
    dec.send_whole(coded)?;
    let mut pic = Dav1dPicture::default();
    // dav1d_get_picture is non-blocking (EAGAIN while frame threads
    // finish); poll briefly until the still picture is ready.
    let mut got = false;
    for _ in 0..10_000 {
        if dec.get_picture(&mut pic)? {
            got = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    if !got {
        return Err("AVIF çözme: rav1d resim döndürmedi (EAGAIN)".to_string());
    }
    let converted = f(&pic);
    dec.unref_picture(&mut pic);
    converted
}

/// Decode a ravif-written AVIF file to tight RGBA8 via rav1d.
/// The rav1d pictures are converted before they are unreferenced.
/// Colour: only 8-bit I444 full-range pictures are accepted
/// (everything `encode_avif_rgba` writes); BT.601 and BT.709
/// matrices and the Identity (GBR plane order) matrix are
/// converted, anything else is an explicit error, not a
/// best-effort decode. Alpha: when the file carries an alpha
/// auxiliary item, it must decode as an 8-bit I400 (monochrome)
/// picture of the same size as the colour picture and its luma
/// plane becomes the alpha channel; opaque files get alpha 255.
pub fn decode_avif_rgba(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    use rav1d::include::dav1d::headers::{
        DAV1D_MC_BT601, DAV1D_MC_BT709, DAV1D_MC_IDENTITY, DAV1D_PIXEL_LAYOUT_I400,
        DAV1D_PIXEL_LAYOUT_I444,
    };

    let items = avif_items(bytes)?;
    let (rgb, w, h) = decode_av1_item(&items.primary, |pic| {
        let (pw, ph) = (pic.p.w, pic.p.h);
        if pw <= 0 || ph <= 0 {
            return Err(format!("AVIF çözme: geçersiz resim boyutu {pw}x{ph}"));
        }
        if pic.p.bpc != 8 {
            return Err(format!("AVIF çözme: yalnız 8 bit desteklenir, gelen {}", pic.p.bpc));
        }
        if pic.p.layout != DAV1D_PIXEL_LAYOUT_I444 {
            return Err(format!(
                "AVIF çözme: yalnız 4:4:4 desteklenir, gelen düzen kodu {}",
                pic.p.layout
            ));
        }
        let seq = pic
            .seq_hdr
            .ok_or_else(|| "AVIF çözme: dizi başlığı yok".to_string())?;
        // SAFETY: seq_hdr is owned by the live rav1d picture; the
        // header fields are read (copied out) before unref below.
        let (mtrx, color_range) = unsafe {
            let s = &*seq.as_ptr();
            (s.mtrx, s.color_range)
        };
        if color_range != 1 {
            return Err(format!(
                "AVIF çözme: yalnız tam aralık desteklenir, gelen color_range {color_range}"
            ));
        }
        // None = Identity matrix (GBR plane order, handled below).
        let kr_kb = if mtrx == DAV1D_MC_BT601 {
            Some((0.299f32, 0.114f32))
        } else if mtrx == DAV1D_MC_BT709 {
            Some((0.2126, 0.0722))
        } else if mtrx == DAV1D_MC_IDENTITY {
            None
        } else {
            return Err(format!(
                "AVIF çözme: desteklenmeyen renk matrisi kodu {mtrx}"
            ));
        };
        let (w, h) = (pw as usize, ph as usize);
        let mut planes: [*const u8; 3] = [std::ptr::null(); 3];
        for i in 0..3 {
            planes[i] = pic.data[i]
                .map(|p| p.as_ptr() as *const u8)
                .ok_or_else(|| format!("AVIF çözme: {} düzlemi yok", i + 1))?;
        }
        let (stride_y, stride_uv) = (pic.stride[0], pic.stride[1]);
        if stride_y <= 0 || stride_uv <= 0 {
            return Err(format!(
                "AVIF çözme: geçersiz düzlem adım değeri {stride_y}/{stride_uv}"
            ));
        }
        let (stride_y, stride_uv) = (stride_y as usize, stride_uv as usize);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            // SAFETY: dav1d allocated each plane for w*h samples at
            // the reported strides; indices stay inside one row.
            unsafe {
                let row = |plane: *const u8, stride: usize, x: usize| *plane.add(y * stride + x);
                for x in 0..w {
                    let (r, g, b) = if mtrx == DAV1D_MC_IDENTITY {
                        (
                            row(planes[2], stride_uv, x),
                            row(planes[0], stride_y, x),
                            row(planes[1], stride_uv, x),
                        )
                    } else {
                        let (kr, kb) = kr_kb.unwrap();
                        let kg = 1.0f32 - kr - kb;
                        let yy = row(planes[0], stride_y, x) as f32;
                        let cb = row(planes[1], stride_uv, x) as f32 - 128.0;
                        let cr = row(planes[2], stride_uv, x) as f32 - 128.0;
                        let conv = |v: f32| v.round().clamp(0.0, 255.0) as u8;
                        (
                            conv(yy + 2.0 * (1.0 - kr) * cr),
                            conv(yy - 2.0 * (1.0 - kb) * kb / kg * cb
                                - 2.0 * (1.0 - kr) * kr / kg * cr),
                            conv(yy + 2.0 * (1.0 - kb) * cb),
                        )
                    };
                    rgb.extend_from_slice(&[r, g, b]);
                }
            }
        }
        Ok((rgb, w as u32, h as u32))
    })?;

    let alpha: Vec<u8> = match &items.alpha {
        None => vec![255u8; w as usize * h as usize],
        Some(coded) => decode_av1_item(coded, |pic| {
            if pic.p.w != w as i32 || pic.p.h != h as i32 {
                return Err(format!(
                    "AVIF alfa boyutu uyumsuz: {}x{}, renk {w}x{h}",
                    pic.p.w, pic.p.h
                ));
            }
            if pic.p.bpc != 8 {
                return Err(format!(
                    "AVIF alfa: yalnız 8 bit desteklenir, gelen {}",
                    pic.p.bpc
                ));
            }
            if pic.p.layout != DAV1D_PIXEL_LAYOUT_I400 {
                return Err(format!(
                    "AVIF alfa: yalnız tek düzlem (I400) desteklenir, gelen düzen kodu {}",
                    pic.p.layout
                ));
            }
            let plane = pic.data[0]
                .map(|p| p.as_ptr() as *const u8)
                .ok_or_else(|| "AVIF alfa: düzlem yok".to_string())?;
            let stride = pic.stride[0];
            if stride <= 0 {
                return Err(format!("AVIF alfa: geçersiz düzlem adımı {stride}"));
            }
            let (w, h, stride) = (w as usize, h as usize, stride as usize);
            let mut alpha = Vec::with_capacity(w * h);
            for y in 0..h {
                // SAFETY: dav1d allocated the plane for w*h samples
                // at the reported stride; indices stay inside one row.
                unsafe {
                    let row = std::slice::from_raw_parts(plane.add(y * stride), w);
                    alpha.extend_from_slice(row);
                }
            }
            Ok(alpha)
        })?,
    };

    let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
    for (px, a) in rgb.chunks_exact(3).zip(alpha.iter()) {
        rgba.extend_from_slice(px);
        rgba.push(*a);
    }
    Ok((rgba, w, h))
}

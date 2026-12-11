//! K35/H emoji probe: find out why colored emoji do not draw on Honor (Android 16).
//!
//! Verified against the local registry sources, so no API is guessed:
//! - cosmic-text 0.19.0 `SwashCache::get_image_uncached` (src/swash.rs) tries, in order,
//!   `Source::ColorOutline(0)`, `Source::ColorBitmap(StrikeWith::BestFit)`, `Source::Outline`.
//! - swash 0.2.10 `scale/color.rs` parses only the COLRv0 base/layer records (header fields
//!   at byte offsets 2, 4 and 8); it never reads the version field or the COLRv1 paint
//!   offsets starting at byte 14. `strike.rs` accepts only CBLC/CBDT or sbix bitmap strikes.
//!   Conclusion: swash supports COLRv0 and CBDT/sbix, but not COLRv1 paint graphs.
//! - skrifa 0.40.0 (cosmic-text dependency) and 0.44.0 both expose `color::ColorPainter`,
//!   `ColorGlyphCollection::get_with_format(.., ColorGlyphFormat::ColrV1)` and
//!   `ColorGlyph::paint(.., &mut impl ColorPainter)`; skrifa walks the COLRv1 paint graph
//!   but does not rasterize it. A client `ColorPainter` backed by an outline rasterizer is
//!   required to draw COLRv1 (see NOTLAR in the spike report).
//! - Font loading mirrors src/bin/layout.rs and spikes/render-text/common: an isolated
//!   fontdb built with `Database::new()` plus `load_font_data`, wrapped by
//!   `FontSystem::new_with_locale_and_db`, so system fonts cannot mask a missing glyph.
//! Only crates already in Cargo.toml are used (cosmic-text, png, serde_json).

use cosmic_text::{
    fontdb, Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache,
    SwashContent,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Probe text: grinning face, thumbs-up with medium skin tone, flag of Turkey,
/// heavy black heart plus variation selector-16.
const TEXT: &str = "\u{1F600}\u{1F44D}\u{1F3FD}\u{1F1F9}\u{1F1F7}\u{2764}\u{FE0F}";
const USAGE: &str = "emoji_probe: renkli emoji olcusunu yapar (K35/H).\n\
  Kullanim: emoji_probe [--out-dir <dizin>] [--device <ad>] [--size <px>] [yazi-tipi-dosya-veya-dizin ...]\n\
  Argumansiz: Android'de /system/fonts altindaki *Emoji* dosyalari, PC'de /usr/share/fonts altindaki Noto Color Emoji.\n\
  Cikti: PNG dosyalarina yazilir, tek parca JSON stdout'a basilir (insan okunur satirlar stderr'e).\n";

#[derive(Default)]
struct Opts {
    fonts: Vec<PathBuf>,
    out_dir: PathBuf,
    device: Option<String>,
    size: f32,
}

#[derive(Default, Clone, Copy)]
struct TableFlags {
    cbdt: bool,
    cblc: bool,
    cpal: bool,
    svg: bool,
    sbix: bool,
    colr_present: bool,
    colr_v0: bool,
    colr_v1: bool,
    colr_version_raw: u16,
}

struct OwnedGlyph {
    cluster: String,
    start: usize,
    end: usize,
    glyph_id: u16,
    font_family: String,
    cache_key: CacheKey,
    x: i32,
    y: i32,
    line_y: f32,
}

struct Img {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

impl Img {
    fn blend_over(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h || a <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let ia = 1.0 - a;
        for k in 0..3 {
            self.px[i + k] = (rgb[k] as f32 * a + self.px[i + k] as f32 * ia) as u8;
        }
    }
}

fn sanitize(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
            out.push(c);
        } else {
            out.push('-');
        }
    }
    let t = out.trim_matches('-').to_string();
    if t.is_empty() {
        "font".to_string()
    } else {
        t
    }
}

fn default_device() -> String {
    if let Ok(v) = std::env::var("EMOJI_DEVICE") {
        let s = sanitize(&v);
        if s != "font" {
            return s;
        }
    }
    if cfg!(target_os = "android") {
        "android".to_string()
    } else {
        "pc".to_string()
    }
}

fn be_u16(data: &[u8], off: usize) -> Option<u16> {
    let b = data.get(off..off + 2)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn be_u32(data: &[u8], off: usize) -> Option<u32> {
    let b = data.get(off..off + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn is_font_ext(p: &Path) -> bool {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()) {
        Some(e) => matches!(e.as_str(), "ttf" | "otf" | "ttc" | "otc"),
        None => false,
    }
}

fn collect_fonts_where<F: Fn(&str) -> bool>(root: &Path, pred: F) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
            } else if is_font_ext(&p) {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if pred(&name) {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn default_font_files() -> Vec<PathBuf> {
    if cfg!(target_os = "android") {
        collect_fonts_where(Path::new("/system/fonts"), |n| n.contains("emoji"))
    } else {
        let mut v = collect_fonts_where(Path::new("/usr/share/fonts"), |n| {
            n.contains("noto") && n.contains("emoji")
        });
        if v.is_empty() {
            v = collect_fonts_where(Path::new("/usr/share/fonts"), |n| n.contains("emoji"));
        }
        v
    }
}

fn expand_user_fonts(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut push = |p: PathBuf, out: &mut Vec<PathBuf>| {
        if seen.insert(p.clone()) {
            out.push(p);
        }
    };
    for p in paths {
        if p.is_dir() {
            for f in collect_fonts_where(p, |_| true) {
                push(f, &mut out);
            }
        } else {
            push(p.clone(), &mut out);
        }
    }
    out
}

/// Parse the sfnt table directory at byte level. Handles TTC collections: every face
/// offset is read, and table offsets are absolute file offsets (per the TTC spec).
fn parse_faces(data: &[u8]) -> (Vec<Value>, TableFlags) {
    let mut flags = TableFlags::default();
    let mut faces: Vec<Value> = Vec::new();
    let face_offsets: Vec<usize> = if data.starts_with(b"ttcf") {
        let n = be_u32(data, 8).unwrap_or(0) as usize;
        (0..n)
            .filter_map(|i| be_u32(data, 12 + i * 4).map(|o| o as usize))
            .collect()
    } else {
        vec![0]
    };
    for (idx, &base) in face_offsets.iter().enumerate() {
        let num_tables = be_u16(data, base + 4).unwrap_or(0);
        let mut map: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        for i in 0..num_tables as usize {
            let rec = base + 12 + i * 16;
            let tag_bytes = match data.get(rec..rec + 4) {
                Some(b) => b,
                None => continue,
            };
            let tag = String::from_utf8_lossy(tag_bytes).into_owned();
            let off = be_u32(data, rec + 8).unwrap_or(0);
            let len = be_u32(data, rec + 12).unwrap_or(0);
            map.insert(tag, (off, len));
        }
        let has = |t: &str| map.contains_key(t);
        let length = |t: &str| map.get(t).map(|v| v.1);
        flags.cbdt |= has("CBDT");
        flags.cblc |= has("CBLC");
        flags.cpal |= has("CPAL");
        flags.svg |= has("SVG ");
        flags.sbix |= has("sbix");
        // COLR header: u16 version, u16 numBaseGlyphRecords, u32 baseGlyphRecordsOffset,
        // u32 layerRecordsOffset, u16 numLayers, then COLRv1 offsets from byte 14 on.
        let colr_json = match map.get("COLR") {
            Some(&(off, len)) => {
                let o = off as usize;
                let version = be_u16(data, o).unwrap_or(0);
                let num_base = be_u16(data, o + 2).unwrap_or(0);
                let base_off = be_u32(data, o + 4).unwrap_or(0);
                let layer_off = be_u32(data, o + 8).unwrap_or(0);
                let num_layers = be_u16(data, o + 12).unwrap_or(0);
                let v1_field = |rel: usize| -> u32 {
                    if len as usize >= rel + 4 {
                        be_u32(data, o + rel).unwrap_or(0)
                    } else {
                        0
                    }
                };
                let base_paint = v1_field(14);
                let layer_paint = v1_field(18);
                let clip_list = v1_field(22);
                let has_v0 = num_base > 0 && base_off != 0 && layer_off != 0;
                let has_v1 = version == 1 || base_paint != 0 || layer_paint != 0;
                flags.colr_present = true;
                flags.colr_v0 |= has_v0;
                flags.colr_v1 |= has_v1;
                if flags.colr_version_raw == 0 {
                    flags.colr_version_raw = version;
                }
                json!({
                    "present": true,
                    "table_offset": off,
                    "table_length": len,
                    "version_raw": version,
                    "has_v0": has_v0,
                    "has_v1": has_v1,
                    "num_base_glyph_records": num_base,
                    "num_layers": num_layers,
                    "base_glyph_records_offset": base_off,
                    "layer_records_offset": layer_off,
                    "base_glyph_paint_offset": base_paint,
                    "layer_paint_offset": layer_paint,
                    "clip_list_offset": clip_list,
                })
            }
            None => json!({"present": false, "version_raw": 0, "has_v0": false, "has_v1": false}),
        };
        let mut tables_obj = serde_json::Map::new();
        for (tag, (off, len)) in &map {
            tables_obj.insert(tag.clone(), json!({"offset": off, "length": len}));
        }
        faces.push(json!({
            "index": idx,
            "offset": base,
            "num_tables": num_tables,
            "tags": map.keys().cloned().collect::<Vec<String>>(),
            "tables": tables_obj,
            "present": {
                "CBDT": has("CBDT"),
                "CBLC": has("CBLC"),
                "COLR": has("COLR"),
                "CPAL": has("CPAL"),
                "SVG": has("SVG "),
                "sbix": has("sbix"),
                "EBDT": has("EBDT"),
                "EBLC": has("EBLC"),
            },
            "lengths": {
                "CBDT": length("CBDT"),
                "CBLC": length("CBLC"),
                "COLR": length("COLR"),
                "CPAL": length("CPAL"),
                "SVG": length("SVG "),
                "sbix": length("sbix"),
            },
            "colr": colr_json,
        }));
    }
    (faces, flags)
}

fn layout_once(fs: &mut FontSystem, size: f32) -> Buffer {
    let mut buf = Buffer::new(fs, Metrics::new(size, size * 1.3));
    buf.set_size(Some(4096.0), None);
    buf.set_text(
        TEXT,
        &Attrs::new().family(Family::SansSerif),
        Shaping::Advanced,
        None,
    );
    buf.shape_until_scroll(fs, false);
    buf
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        0.0
    } else {
        sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
    }
}

fn stats_json(times: &[f64], warmup: usize) -> Value {
    let mut v: Vec<f64> = times.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = percentile(&v, 0.5);
    json!({
        "median_us": median,
        "p50_us": median,
        "p99_us": percentile(&v, 0.99),
        "min_us": v.first().copied().unwrap_or(0.0),
        "max_us": v.last().copied().unwrap_or(0.0),
        "n": v.len(),
        "warmup_skipped": warmup,
    })
}

/// Returns (colored, colored_strict_pairwise, alpha_nonzero, opaque).
/// Colored means alpha > 0 and R, G, B are not all equal (a grey mask is not color).
/// The strict variant counts pixels whose three channels are pairwise different.
/// Mask and SubpixelMask carry no real RGB: their alpha is the mask byte, and for
/// SubpixelMask the green subpixel channel (the convention used by the render-text
/// spike atlas code).
fn count_pixels(content: SwashContent, data: &[u8], w: u32, h: u32) -> (usize, usize, usize, usize) {
    let n = (w as usize) * (h as usize);
    let (mut colored, mut strict, mut alpha_nz, mut opaque) = (0usize, 0usize, 0usize, 0usize);
    match content {
        SwashContent::Mask => {
            for i in 0..n {
                let a = data.get(i).copied().unwrap_or(0);
                if a > 0 {
                    alpha_nz += 1;
                }
                if a == 255 {
                    opaque += 1;
                }
            }
        }
        SwashContent::SubpixelMask => {
            for i in 0..n {
                let a = data.get(i * 4 + 1).copied().unwrap_or(0);
                if a > 0 {
                    alpha_nz += 1;
                }
                if a == 255 {
                    opaque += 1;
                }
            }
        }
        SwashContent::Color => {
            for i in 0..n {
                let s = i * 4;
                if s + 3 >= data.len() {
                    break;
                }
                let (r, g, b, a) = (data[s], data[s + 1], data[s + 2], data[s + 3]);
                if a > 0 {
                    alpha_nz += 1;
                    if !(r == g && g == b) {
                        colored += 1;
                    }
                    if r != g && g != b && r != b {
                        strict += 1;
                    }
                }
                if a == 255 {
                    opaque += 1;
                }
            }
        }
    }
    (colored, strict, alpha_nz, opaque)
}

fn content_name(c: SwashContent) -> &'static str {
    match c {
        SwashContent::Mask => "Mask",
        SwashContent::Color => "Color",
        SwashContent::SubpixelMask => "SubpixelMask",
    }
}

fn raster_round(fs: &mut FontSystem, cache: &mut SwashCache, owned: &[OwnedGlyph]) {
    for g in owned {
        let n = cache
            .get_image_uncached(fs, g.cache_key)
            .map(|im| im.data.len())
            .unwrap_or(0);
        std::hint::black_box(n);
    }
}

fn write_png(path: &Path, img: &Img) -> Result<(), String> {
    let f = std::fs::File::create(path)
        .map_err(|e| format!("PNG yazilamadi {}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.w, img.h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .map_err(|e| format!("PNG basligi yazilamadi: {e}"))?
        .write_image_data(&img.px)
        .map_err(|e| format!("PNG verisi yazilamadi: {e}"))?;
    Ok(())
}

fn probe_font(path: &Path, opts: &Opts, device: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("{} okunamadi: {e}", path.display()))?;
    if bytes.len() < 12 {
        return Err(format!("{} cok kucuk, sfnt basligi yok", path.display()));
    }
    let (faces_json, flags) = parse_faces(&bytes);
    eprintln!(
        "TABLO {} CBDT={} CBLC={} COLR(v0={} v1={} version_raw={}) CPAL={} SVG={} sbix={}",
        path.display(),
        flags.cbdt,
        flags.cblc,
        flags.colr_v0,
        flags.colr_v1,
        flags.colr_version_raw,
        flags.cpal,
        flags.svg,
        flags.sbix,
    );

    // Isolated database: only this font file, so a missing glyph cannot be
    // silently supplied by some other system font.
    let mut db = fontdb::Database::new();
    db.load_font_data(bytes.clone());
    let face_families: Vec<String> = db
        .faces()
        .map(|f| {
            f.families
                .first()
                .map(|(n, _)| n.clone())
                .unwrap_or_default()
        })
        .collect();
    if face_families.is_empty() {
        return Err(format!(
            "{} fontdb ile yuklenemedi (bozuk ya da desteklenmeyen yazi tipi)",
            path.display()
        ));
    }
    let first_family = face_families[0].clone();
    if !first_family.is_empty() {
        db.set_sans_serif_family(first_family);
    }
    let mut fs = FontSystem::new_with_locale_and_db("tr-TR".to_string(), db);
    let size = opts.size;

    // Layout timing: warmups skipped, median and p99 over the measured runs.
    const WARMUP_LAYOUT: usize = 10;
    const LAYOUT_RUNS: usize = 100;
    for _ in 0..WARMUP_LAYOUT {
        std::hint::black_box(layout_once(&mut fs, size));
    }
    let mut layout_times: Vec<f64> = Vec::new();
    let mut last_buf: Option<Buffer> = None;
    for _ in 0..LAYOUT_RUNS {
        let t = Instant::now();
        let buf = layout_once(&mut fs, size);
        let elapsed = t.elapsed().as_secs_f64() * 1e6;
        std::hint::black_box(&buf);
        layout_times.push(elapsed);
        last_buf = Some(buf);
    }
    let buf = last_buf.ok_or_else(|| "yerlesim tamponu bos".to_string())?;

    let mut owned: Vec<OwnedGlyph> = Vec::new();
    for run in buf.layout_runs() {
        for g in run.glyphs {
            let cluster: String = if g.start <= g.end
                && g.end <= TEXT.len()
                && TEXT.is_char_boundary(g.start)
                && TEXT.is_char_boundary(g.end)
            {
                TEXT[g.start..g.end].to_string()
            } else {
                String::new()
            };
            let fam = fs
                .db()
                .face(g.font_id)
                .and_then(|f| f.families.first())
                .map(|(n, _)| n.clone())
                .unwrap_or_else(|| "?".to_string());
            let pg = g.physical((0.0, 0.0), 1.0);
            owned.push(OwnedGlyph {
                cluster,
                start: g.start,
                end: g.end,
                glyph_id: g.glyph_id,
                font_family: fam,
                cache_key: pg.cache_key,
                x: pg.x,
                y: pg.y,
                line_y: run.line_y,
            });
        }
    }

    // Raster timing through the same swash path cosmic-text uses.
    let mut cache = SwashCache::new();
    const WARMUP_RASTER: usize = 3;
    const RASTER_RUNS: usize = 50;
    for _ in 0..WARMUP_RASTER {
        raster_round(&mut fs, &mut cache, &owned);
    }
    let mut raster_times: Vec<f64> = Vec::new();
    for _ in 0..RASTER_RUNS {
        let t = Instant::now();
        raster_round(&mut fs, &mut cache, &owned);
        raster_times.push(t.elapsed().as_secs_f64() * 1e6);
    }

    // Final pass: per-glyph content kind and colored counts, plus PNG composite.
    let mut img = Img {
        w: 1024,
        h: 512,
        px: vec![0u8; 1024 * 512 * 4],
    };
    for p in img.px.chunks_mut(4) {
        p.copy_from_slice(&[24, 26, 34, 255]);
    }
    let (ox, oy) = (16i32, 64i32);
    let mut glyph_json: Vec<Value> = Vec::new();
    let (mut found_n, mut color_n) = (0usize, 0usize);
    for g in &owned {
        let found = g.glyph_id != 0;
        if found {
            found_n += 1;
        }
        let codepoints: Vec<String> = g
            .cluster
            .chars()
            .map(|c| format!("U+{:04X}", c as u32))
            .collect();
        let (cname, source_debug, colored, strict, alpha_nz, opaque, iw, ih, left, top, data_len) =
            match cache.get_image_uncached(&mut fs, g.cache_key) {
                Some(image) => {
                    let (colored, strict, alpha_nz, opaque) = count_pixels(
                        image.content,
                        &image.data,
                        image.placement.width,
                        image.placement.height,
                    );
                    let gx = g.x + image.placement.left;
                    let gy = g.line_y.round() as i32 + g.y - image.placement.top;
                    for row in 0..image.placement.height {
                        for col in 0..image.placement.width {
                            let idx = (row * image.placement.width + col) as usize;
                            let (r, gg, b, a) = match image.content {
                                SwashContent::Mask => (
                                    235u8,
                                    235u8,
                                    240u8,
                                    image.data.get(idx).copied().unwrap_or(0),
                                ),
                                SwashContent::SubpixelMask => (
                                    235u8,
                                    235u8,
                                    240u8,
                                    image.data.get(idx * 4 + 1).copied().unwrap_or(0),
                                ),
                                SwashContent::Color => {
                                    let s = idx * 4;
                                    if s + 3 >= image.data.len() {
                                        continue;
                                    }
                                    (
                                        image.data[s],
                                        image.data[s + 1],
                                        image.data[s + 2],
                                        image.data[s + 3],
                                    )
                                }
                            };
                            img.blend_over(
                                ox + gx + col as i32,
                                oy + gy + row as i32,
                                [r, gg, b],
                                a as f32 / 255.0,
                            );
                        }
                    }
                    (
                        content_name(image.content),
                        format!("{:?}", image.source),
                        colored,
                        strict,
                        alpha_nz,
                        opaque,
                        image.placement.width,
                        image.placement.height,
                        image.placement.left,
                        image.placement.top,
                        image.data.len(),
                    )
                }
                None => ("None", "None".to_string(), 0, 0, 0, 0, 0, 0, 0, 0, 0),
            };
        if cname == "Color" && colored > 0 {
            color_n += 1;
        }
        glyph_json.push(json!({
            "cluster": g.cluster,
            "codepoints": codepoints,
            "start": g.start,
            "end": g.end,
            "glyph_id": g.glyph_id,
            "found": found,
            "font_family": g.font_family,
            "content": cname,
            "source_debug": source_debug,
            "image_width": iw,
            "image_height": ih,
            "placement_left": left,
            "placement_top": top,
            "colored_pixels": colored,
            "colored_pixels_strict_pairwise": strict,
            "alpha_pixels": alpha_nz,
            "opaque_pixels": opaque,
            "data_len": data_len,
        }));
    }

    std::fs::create_dir_all(&opts.out_dir)
        .map_err(|e| format!("cikti dizini acilamadi {}: {e}", opts.out_dir.display()))?;
    let stem_raw = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "font".to_string());
    let stem = sanitize(&stem_raw);
    let png_name = format!("emoji-{device}-{stem}.png");
    let png_path = opts.out_dir.join(&png_name);
    write_png(&png_path, &img)?;

    let verdict = if color_n > 0 {
        "COLOR_OK"
    } else if found_n > 0 {
        "MASK_ONLY"
    } else {
        "NOTDEF"
    };
    let expectation = if flags.cbdt || flags.sbix {
        "swash: CBDT/CBLC ya da sbix renkli bitmap var, Content::Color bekleniyor"
    } else if flags.colr_v0 {
        "swash: COLRv0 katmanlari var, Content::Color bekleniyor"
    } else if flags.colr_v1 {
        "swash: COLRv1 tablosu var ama swash COLRv1 paint grafini cizemez (yalniz v0 kayitlarini okur); renkli bitmap yoksa Outline yoluna duser"
    } else {
        "swash: renkli kaynak yok, yalniz Mask/Outline bekleniyor"
    };
    eprintln!(
        "SONUC {} glyph={} found={} color={} verdict={} png={}",
        path.display(),
        owned.len(),
        found_n,
        color_n,
        verdict,
        png_path.display(),
    );

    Ok(json!({
        "path": path.display().to_string(),
        "file_name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "stem": stem,
        "file_bytes": bytes.len(),
        "faces": faces_json,
        "tables": {
            "CBDT": flags.cbdt,
            "CBLC": flags.cblc,
            "COLR_present": flags.colr_present,
            "COLR_v0": flags.colr_v0,
            "COLR_v1": flags.colr_v1,
            "COLR_version_raw": flags.colr_version_raw,
            "CPAL": flags.cpal,
            "SVG": flags.svg,
            "sbix": flags.sbix,
        },
        "loaded_faces": face_families.len(),
        "loaded_families": face_families,
        "glyphs": glyph_json,
        "summary": {
            "glyphs": owned.len(),
            "found": found_n,
            "notdef": owned.len() - found_n,
            "color_glyphs": color_n,
            "verdict": verdict,
        },
        "swash_expectation_tr": expectation,
        "timing": {
            "layout_us": stats_json(&layout_times, WARMUP_LAYOUT),
            "raster_us": stats_json(&raster_times, WARMUP_RASTER),
            "size_px": size,
        },
        "png": png_path.display().to_string(),
    }))
}

fn take_value(
    args: &[String],
    i: &mut usize,
    inline: Option<String>,
    name: &str,
) -> Result<String, String> {
    if let Some(v) = inline {
        return Ok(v);
    }
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{name} icin deger gerekli"))
}

fn parse_args() -> Result<Opts, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = Opts {
        fonts: Vec::new(),
        out_dir: PathBuf::from("results"),
        device: None,
        size: 64.0,
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].clone();
        if arg == "--help" || arg == "-h" {
            print!("{USAGE}");
            std::process::exit(0);
        }
        let (key, inline): (&str, Option<String>) = match arg.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (arg.as_str(), None),
        };
        match key {
            "--out-dir" => {
                let v = take_value(&args, &mut i, inline, "--out-dir")?;
                opts.out_dir = PathBuf::from(v);
            }
            "--device" => {
                let v = take_value(&args, &mut i, inline, "--device")?;
                opts.device = Some(v);
            }
            "--size" => {
                let v = take_value(&args, &mut i, inline, "--size")?;
                let parsed: f32 = v
                    .parse()
                    .map_err(|_| format!("--size sayi olmali, verilen: {v}"))?;
                if !(parsed > 0.0 && parsed.is_finite()) {
                    return Err(format!("--size pozitif sonlu olmali, verilen: {v}"));
                }
                opts.size = parsed;
            }
            _ if key.starts_with('-') => {
                return Err(format!("bilinmeyen secenek {key} (yardim: --help)"));
            }
            _ => opts.fonts.push(PathBuf::from(arg.clone())),
        }
        i += 1;
    }
    Ok(opts)
}

fn run() -> Result<(), String> {
    let opts = parse_args()?;
    let device = opts
        .device
        .as_deref()
        .map(sanitize)
        .unwrap_or_else(default_device);
    let defaults_used = opts.fonts.is_empty();
    let fonts: Vec<PathBuf> = if defaults_used {
        default_font_files()
    } else {
        expand_user_fonts(&opts.fonts)
    };
    if fonts.is_empty() {
        return Err(
            "olc\u{00fc}lecek yazi tipi bulunamadi; Android icin /system/fonts alt\u{0131}nda *Emoji* dosyasi, \
             PC icin /usr/share/fonts alt\u{0131}nda Noto Color Emoji arandi. Yolu arg\u{00fc}man olarak verin."
                .to_string(),
        );
    }
    std::fs::create_dir_all(&opts.out_dir)
        .map_err(|e| format!("cikti dizini acilamadi {}: {e}", opts.out_dir.display()))?;

    let mut fonts_json: Vec<Value> = Vec::new();
    let (mut ok_n, mut color_n, mut mask_n, mut notdef_n, mut err_n) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for p in &fonts {
        eprintln!("OLCUM {} basliyor (yalitilmis fontdb, metin 64 px)...", p.display());
        match probe_font(p, &opts, &device) {
            Ok(v) => {
                ok_n += 1;
                match v["summary"]["verdict"].as_str().unwrap_or("") {
                    "COLOR_OK" => color_n += 1,
                    "MASK_ONLY" => mask_n += 1,
                    _ => notdef_n += 1,
                }
                fonts_json.push(v);
            }
            Err(e) => {
                err_n += 1;
                eprintln!("HATA {}: {e}", p.display());
                fonts_json.push(json!({"path": p.display().to_string(), "error": e}));
            }
        }
    }

    let generated_unix_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let root = json!({
        "probe": "emoji",
        "version": 1,
        "generated_unix_s": generated_unix_s,
        "device": device,
        "platform_os": std::env::consts::OS,
        "platform_arch": std::env::consts::ARCH,
        "text": TEXT,
        "size_px": opts.size,
        "defaults_used": defaults_used,
        "swash_note_tr": "swash 0.2.10 yalniz COLRv0 katmanlarini (scale/color.rs, baslik baytlari 2/4/8) ve CBDT/CBLC ya da sbix bitmaplerini cizer; COLRv1 paint grafini okumaz. cosmic-text SwashCache sirasi: ColorOutline(0), ColorBitmap(BestFit), Outline.",
        "fonts": fonts_json,
        "summary": {
            "fonts_total": fonts.len(),
            "fonts_ok": ok_n,
            "color_ok": color_n,
            "mask_only": mask_n,
            "notdef": notdef_n,
            "errors": err_n,
        },
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&root).expect("JSON uretilemedi")
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("HATA: {e}");
        std::process::exit(2);
    }
}

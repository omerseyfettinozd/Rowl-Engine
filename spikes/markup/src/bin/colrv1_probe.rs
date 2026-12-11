//! K35/T5: COLRv1 color emoji probe for the Honor system font
//! (/system/fonts/NotoColorEmoji.ttf, version_raw=1, CPAL present, no CBDT).
//!
//! Verified against the local registry sources, so no API is guessed:
//! - skrifa 0.44.0 `color::ColorPainter` (src/color/mod.rs): push_transform,
//!   pop_transform, push_clip_glyph, push_clip_box, pop_clip, fill(Brush),
//!   push_layer/pop_layer; `ColorGlyphCollection::get_with_format(.., ColrV1)`,
//!   `ColorGlyph::paint(location, painter)`, `ColorGlyph::bounding_box(..)`.
//!   CPAL palette 0 comes from `MetadataProvider::color_palettes` (ColorRecord
//!   fields red/green/blue/alpha).
//! - Glyph outlines: `MetadataProvider::outline_glyphs().get(gid)` drawn with
//!   `DrawSettings::unhinted(Size::unscaled(), ..)` into an `OutlinePen` at
//!   font units (Y up), then replayed through zeno with the current transform.
//! - skrifa `Transform` is read-fonts `Matrix<f32>` {xx,yx,xy,yy,dx,dy} with
//!   x' = xx*x + xy*y + dx, y' = yx*x + yy*y + dy. zeno `Transform::new` takes
//!   (xx,xy,yx,yy,x,y) and computes x' = x*xx + y*yx + x_t, y' = x*xy + y*yy + y_t,
//!   so the conversion below swaps the xy/yx roles on purpose.
//! - Rasterizer: tiny-skia is not in ~/.cargo/registry, so zeno 0.3.3 is used
//!   (already a transitive dependency of swash 0.2.10 in Cargo.lock).
//!   `Mask::new(&path).size(..).transform(..).render_into(..)` yields an Alpha
//!   coverage mask; gradients and clipping are evaluated per pixel here.
//! - The default `fill_glyph` implementation is kept: it pushes the glyph clip
//!   first, then the brush transform, then fills. Gradient geometry is
//!   therefore evaluated in the user space established at fill time.
//! - Skin-tone ligatures (U+1F44D U+1F3FD) and other multi-codepoint emoji
//!   sequences are not resolvable through the cmap alone; skrifa's charmap
//!   only offers single codepoints plus cmap14 variants. For multi-codepoint
//!   clusters the glyph id is resolved with cosmic-text shaping (GSUB) on an
//!   isolated fontdb that contains only this font, mirroring emoji_probe.rs.
//!   The final colour painting always goes through skrifa's COLRv1 painter.
//!
//! Output: results/colrv1-<device>-<size>.png (transparent cells on a dark
//! sheet), an optional side-by-side compare sheet with CBDT rendering through
//! cosmic-text/swash (the emoji_probe path), and one combined
//! results/colrv1-<device>.json that is also printed to stdout.

use cosmic_text::{
    fontdb, Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache,
    SwashContent,
};
use serde_json::{json, Value};
use skrifa::charmap::MapVariant;
use skrifa::color::{
    Brush, ColorGlyphFormat, ColorPainter, ColorStop, CompositeMode, Extend,
    Transform as SkrifTransform,
};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::types::BoundingBox;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Probe clusters: grinning face, thumbs-up with medium skin tone, red heart
/// with VS16, party popper, fire.
const GLYPH_CLUSTERS: [&str; 5] = [
    "\u{1F600}",
    "\u{1F44D}\u{1F3FD}",
    "\u{2764}\u{FE0F}",
    "\u{1F389}",
    "\u{1F525}",
];
const WARMUP: usize = 3;
const RUNS: usize = 30;
const USAGE: &str = "colrv1_probe: COLRv1 renkli emoji olcusunu yapar (K35/T5).\n\
  Kullanim: colrv1_probe [--font <dosya>] [--compare-font <CBDT dosyasi>] [--device <ad>] [--out-dir <dizin>] [--sizes 64,128] [yazi-tipi]\n\
  Argumansiz: Android'de /system/fonts/NotoColorEmoji.ttf, PC'de /usr/share/fonts altindaki NotoColorEmoji.ttf.\n\
  Cikti: results/colrv1-<cihaz>-<boyut>.png, results/colrv1-<cihaz>-<boyut>-compare.png (varsa) ve results/colrv1-<cihaz>.json; JSON ayrica stdout'a basilir.\n";

/// Affine matrix in skrifa convention: x' = a*x + c*y + e, y' = b*x + d*y + f.
#[derive(Clone, Copy, Debug)]
struct Mat {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Mat {
    fn identity() -> Self {
        Mat { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 }
    }

    fn from_skrifa(t: &SkrifTransform) -> Self {
        Mat { a: t.xx, b: t.yx, c: t.xy, d: t.yy, e: t.dx, f: t.dy }
    }

    /// Composition self after inner: result(p) = self(inner(p)).
    fn then(&self, inner: &Mat) -> Mat {
        Mat {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    fn apply(&self, p: (f32, f32)) -> (f32, f32) {
        (self.a * p.0 + self.c * p.1 + self.e, self.b * p.0 + self.d * p.1 + self.f)
    }

    fn invert(&self) -> Option<Mat> {
        let det = self.a * self.d - self.b * self.c;
        if !det.is_finite() || det == 0.0 {
            return None;
        }
        let s = 1.0 / det;
        Some(Mat {
            a: self.d * s,
            b: -self.b * s,
            c: -self.c * s,
            d: self.a * s,
            e: (self.c * self.f - self.d * self.e) * s,
            f: (self.b * self.e - self.a * self.f) * s,
        })
    }

    /// zeno Transform::new(xx, xy, yx, yy, x, y) with x' = x*xx + y*yx + x_t
    /// and y' = x*xy + y*yy + y_t, hence (a, b, c, d, e, f) in our terms.
    fn to_zeno(&self) -> zeno::Transform {
        zeno::Transform::new(self.a, self.b, self.c, self.d, self.e, self.f)
    }
}

#[derive(Default, Clone, Debug)]
struct Stats {
    fills_total: u64,
    fills_solid: u64,
    fills_linear: u64,
    fills_radial: u64,
    fills_sweep: u64,
    palette_misses: u64,
    extend_unknown: u64,
    radial_degenerate: u64,
    sweep_degenerate: u64,
    empty_gradients: u64,
    clips_glyph: u64,
    clips_box: u64,
    transforms_pushed: u64,
    layers_pushed: u64,
    layers_leaked: u64,
    composite_src_over: u64,
    composite_fallback: u64,
    composite_by_mode: BTreeMap<String, u64>,
    outline_missing: u64,
    outline_errors: u64,
    transform_underflow: u64,
    clip_underflow: u64,
    layer_underflow: u64,
    clip_box_singular: u64,
}

impl Stats {
    fn unsupported_paint_total(&self) -> u64 {
        self.palette_misses
            + self.extend_unknown
            + self.radial_degenerate
            + self.sweep_degenerate
            + self.empty_gradients
            + self.outline_missing
            + self.outline_errors
    }

    fn to_json(&self) -> Value {
        json!({
            "fills_total": self.fills_total,
            "fills_solid": self.fills_solid,
            "fills_linear_gradient": self.fills_linear,
            "fills_radial_gradient": self.fills_radial,
            "fills_sweep_gradient": self.fills_sweep,
            "palette_misses": self.palette_misses,
            "extend_unknown": self.extend_unknown,
            "radial_degenerate": self.radial_degenerate,
            "sweep_degenerate": self.sweep_degenerate,
            "empty_gradients": self.empty_gradients,
            "unsupported_paint_total": self.unsupported_paint_total(),
            "clips_glyph": self.clips_glyph,
            "clips_box": self.clips_box,
            "transforms_pushed": self.transforms_pushed,
            "layers_pushed": self.layers_pushed,
            "layers_leaked": self.layers_leaked,
            "composite_src_over": self.composite_src_over,
            "composite_fallback_total": self.composite_fallback,
            "composite_fallback_by_mode": self.composite_by_mode.clone(),
            "outline_missing": self.outline_missing,
            "outline_errors": self.outline_errors,
            "transform_underflow": self.transform_underflow,
            "clip_underflow": self.clip_underflow,
            "layer_underflow": self.layer_underflow,
            "clip_box_singular": self.clip_box_singular,
        })
    }
}

fn composite_name(mode: CompositeMode) -> &'static str {
    match mode {
        CompositeMode::Clear => "Clear",
        CompositeMode::Src => "Src",
        CompositeMode::Dest => "Dest",
        CompositeMode::SrcOver => "SrcOver",
        CompositeMode::DestOver => "DestOver",
        CompositeMode::SrcIn => "SrcIn",
        CompositeMode::DestIn => "DestIn",
        CompositeMode::SrcOut => "SrcOut",
        CompositeMode::DestOut => "DestOut",
        CompositeMode::SrcAtop => "SrcAtop",
        CompositeMode::DestAtop => "DestAtop",
        CompositeMode::Xor => "Xor",
        CompositeMode::Plus => "Plus",
        CompositeMode::Screen => "Screen",
        CompositeMode::Overlay => "Overlay",
        CompositeMode::Darken => "Darken",
        CompositeMode::Lighten => "Lighten",
        CompositeMode::ColorDodge => "ColorDodge",
        CompositeMode::ColorBurn => "ColorBurn",
        CompositeMode::HardLight => "HardLight",
        CompositeMode::SoftLight => "SoftLight",
        CompositeMode::Difference => "Difference",
        CompositeMode::Exclusion => "Exclusion",
        CompositeMode::Multiply => "Multiply",
        CompositeMode::HslHue => "HslHue",
        CompositeMode::HslSaturation => "HslSaturation",
        CompositeMode::HslColor => "HslColor",
        CompositeMode::HslLuminosity => "HslLuminosity",
        CompositeMode::Unknown => "Unknown",
    }
}

#[derive(Clone, Copy)]
struct RStop {
    offset: f32,
    color: [f32; 4],
}

enum PaintKind {
    Solid([f32; 4]),
    Linear { p0: (f32, f32), p1: (f32, f32), stops: Vec<RStop>, extend: Extend },
    Radial {
        c0: (f32, f32),
        r0: f32,
        c1: (f32, f32),
        r1: f32,
        stops: Vec<RStop>,
        extend: Extend,
    },
    Sweep {
        c0: (f32, f32),
        start_angle: f32,
        end_angle: f32,
        stops: Vec<RStop>,
        extend: Extend,
    },
}

/// Collects an unscaled glyph outline (font units, Y up) as zeno commands.
struct ZenoPen {
    cmds: Vec<zeno::Command>,
}

impl OutlinePen for ZenoPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.cmds.push(zeno::Command::MoveTo(zeno::Vector::new(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.cmds.push(zeno::Command::LineTo(zeno::Vector::new(x, y)));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.cmds.push(zeno::Command::QuadTo(
            zeno::Vector::new(cx0, cy0),
            zeno::Vector::new(x, y),
        ));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.cmds.push(zeno::Command::CurveTo(
            zeno::Vector::new(cx0, cy0),
            zeno::Vector::new(cx1, cy1),
            zeno::Vector::new(x, y),
        ));
    }
    fn close(&mut self) {
        self.cmds.push(zeno::Command::Close);
    }
}

fn extend_t(t: f32, extend: Extend) -> f32 {
    match extend {
        Extend::Pad | Extend::Unknown => t.clamp(0.0, 1.0),
        Extend::Repeat => t.rem_euclid(1.0),
        Extend::Reflect => {
            let m = t.rem_euclid(2.0);
            if m <= 1.0 { m } else { 2.0 - m }
        }
    }
}

fn sample_stops(stops: &[RStop], t: f32, extend: Option<Extend>) -> [f32; 4] {
    if stops.is_empty() {
        return [0.0, 0.0, 0.0, 0.0];
    }
    if stops.len() == 1 {
        return stops[0].color;
    }
    let tt = match extend {
        Some(e) => extend_t(t, e),
        None => t,
    };
    if tt <= stops[0].offset {
        return stops[0].color;
    }
    let last = stops[stops.len() - 1];
    if tt >= last.offset {
        return last.color;
    }
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if tt <= b.offset {
            let span = b.offset - a.offset;
            if span <= 0.0 {
                return b.color;
            }
            let f = ((tt - a.offset) / span).clamp(0.0, 1.0);
            let mut out = [0.0f32; 4];
            for k in 0..4 {
                out[k] = a.color[k] + (b.color[k] - a.color[k]) * f;
            }
            return out;
        }
    }
    last.color
}

fn linear_t(p: (f32, f32), p0: (f32, f32), p1: (f32, f32)) -> f32 {
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let denom = dx * dx + dy * dy;
    if denom <= 1e-12 {
        0.0
    } else {
        ((p.0 - p0.0) * dx + (p.1 - p0.1) * dy) / denom
    }
}

/// Two-point radial gradient: solves |p - (c0 + t*d)| = r0 + t*dr and takes
/// the larger root (correct for the concentric case and the outer cone in
/// general). Returns (t, degenerate).
fn radial_t(p: (f32, f32), c0: (f32, f32), r0: f32, c1: (f32, f32), r1: f32) -> (f32, bool) {
    let dx = c1.0 - c0.0;
    let dy = c1.1 - c0.1;
    let dr = r1 - r0;
    let fx = p.0 - c0.0;
    let fy = p.1 - c0.1;
    let a = dx * dx + dy * dy - dr * dr;
    let b = -2.0 * (fx * dx + fy * dy + r0 * dr);
    let c = fx * fx + fy * fy - r0 * r0;
    if a.abs() < 1e-12 {
        if b.abs() < 1e-12 {
            return (0.0, true);
        }
        return (-c / b, false);
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        if dr.abs() > 1e-12 {
            let dist = (fx * fx + fy * fy).sqrt();
            return ((dist - r0) / dr, true);
        }
        return (0.0, true);
    }
    let sq = disc.sqrt();
    let t1 = (-b + sq) / (2.0 * a);
    let t2 = (-b - sq) / (2.0 * a);
    (t1.max(t2), false)
}

/// Sweep gradient in the space skrifa intends: angles arrive in degrees and
/// are to be read clockwise (see traversal.rs conversion of the COLR sweep
/// angles). Our user space is Y up, and a clockwise angle there is
/// 360 - atan2(dy, dx). Returns (t in 0..1, degenerate).
fn sweep_t(
    p: (f32, f32),
    c0: (f32, f32),
    start_angle: f32,
    end_angle: f32,
    extend: Extend,
) -> (f32, bool) {
    let vx = p.0 - c0.0;
    let vy = p.1 - c0.1;
    if vx * vx + vy * vy < 1e-12 {
        return (0.0, true);
    }
    let mut ccw = vy.atan2(vx) * 180.0 / std::f32::consts::PI;
    if ccw < 0.0 {
        ccw += 360.0;
    }
    let cw = (360.0 - ccw) % 360.0;
    let span = end_angle - start_angle;
    if !span.is_finite() || span <= 1e-6 {
        return (0.0, true);
    }
    let rel = (cw - start_angle).rem_euclid(360.0);
    if rel <= span {
        return (rel / span, false);
    }
    match extend {
        Extend::Repeat => ((rel / span).rem_euclid(1.0), false),
        Extend::Reflect => {
            let m = (rel / span).rem_euclid(2.0);
            (if m <= 1.0 { m } else { 2.0 - m }, false)
        }
        Extend::Pad | Extend::Unknown => {
            let beyond = rel - span;
            let before = 360.0 - rel;
            (if beyond <= before { 1.0 } else { 0.0 }, false)
        }
    }
}

/// Premultiplied f32 layers, cumulative alpha clip stack, transform stack.
struct Painter<'a> {
    w: u32,
    h: u32,
    outlines: skrifa::OutlineGlyphCollection<'a>,
    outline_cache: HashMap<u32, Vec<zeno::Command>>,
    missing_outlines: HashSet<u32>,
    palette: Vec<[u8; 4]>,
    layers: Vec<Vec<f32>>,
    layer_modes: Vec<CompositeMode>,
    clips: Vec<Vec<u8>>,
    transforms: Vec<Mat>,
    stats: Stats,
}

impl<'a> Painter<'a> {
    fn new(
        outlines: skrifa::OutlineGlyphCollection<'a>,
        palette: Vec<[u8; 4]>,
        w: u32,
        h: u32,
        base: Mat,
    ) -> Self {
        let mut p = Painter {
            w,
            h,
            outlines,
            outline_cache: HashMap::new(),
            missing_outlines: HashSet::new(),
            palette,
            layers: Vec::new(),
            layer_modes: Vec::new(),
            clips: Vec::new(),
            transforms: Vec::new(),
            stats: Stats::default(),
        };
        p.reset(w, h, base);
        p
    }

    fn reset(&mut self, w: u32, h: u32, base: Mat) {
        self.w = w;
        self.h = h;
        let n = (w as usize) * (h as usize);
        self.layers = vec![vec![0.0f32; n * 4]];
        self.layer_modes = vec![CompositeMode::SrcOver];
        self.clips = vec![vec![255u8; n]];
        self.transforms = vec![base];
        self.stats = Stats::default();
    }

    fn current(&self) -> Mat {
        self.transforms.last().copied().unwrap_or_else(Mat::identity)
    }

    fn ensure_outline(&mut self, gid: GlyphId) {
        let key = gid.to_u32();
        if self.outline_cache.contains_key(&key) {
            return;
        }
        if self.missing_outlines.contains(&key) {
            self.stats.outline_missing += 1;
            return;
        }
        let mut pen = ZenoPen { cmds: Vec::new() };
        match self.outlines.get(gid) {
            Some(glyph) => {
                let settings =
                    DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
                match glyph.draw(settings, &mut pen) {
                    Ok(_) => {}
                    Err(_) => {
                        self.stats.outline_errors += 1;
                    }
                }
                self.outline_cache.insert(key, pen.cmds);
            }
            None => {
                self.stats.outline_missing += 1;
                self.missing_outlines.insert(key);
            }
        }
    }

    fn intersect_clip(&mut self, mask: Vec<u8>) {
        let mut next = match self.clips.last() {
            Some(cur) => cur
                .iter()
                .zip(mask.iter())
                .map(|(c, m)| (*c).min(*m))
                .collect::<Vec<u8>>(),
            None => mask,
        };
        if next.len() != (self.w as usize) * (self.h as usize) {
            next = vec![0u8; (self.w as usize) * (self.h as usize)];
        }
        self.clips.push(next);
    }

    fn rasterize_path(&self, path: &[zeno::Command], transform: Mat) -> Vec<u8> {
        let mut buf = vec![0u8; (self.w as usize) * (self.h as usize)];
        if path.is_empty() || self.w == 0 || self.h == 0 {
            return buf;
        }
        let mut m = zeno::Mask::new(path);
        m.size(self.w, self.h);
        m.transform(Some(transform.to_zeno()));
        let _ = m.render_into(&mut buf, None);
        buf
    }

    fn palette_rgba(&mut self, palette_index: u16, alpha_mult: f32) -> [f32; 4] {
        let a = alpha_mult.clamp(0.0, 1.0);
        match self.palette.get(palette_index as usize) {
            Some(c) => {
                let (r, g, b, pa) = (c[0], c[1], c[2], c[3]);
                [
                    r as f32 / 255.0,
                    g as f32 / 255.0,
                    b as f32 / 255.0,
                    a * (pa as f32 / 255.0),
                ]
            }
            None => {
                self.stats.palette_misses += 1;
                [1.0, 0.0, 1.0, a]
            }
        }
    }

    fn resolve_stops(&mut self, stops: &[ColorStop]) -> Vec<RStop> {
        stops
            .iter()
            .map(|s| RStop {
                offset: s.offset,
                color: self.palette_rgba(s.palette_index, s.alpha),
            })
            .collect()
    }

    fn to_rgba(&mut self) -> Vec<u8> {
        if self.layers.len() > 1 {
            self.stats.layers_leaked = (self.layers.len() - 1) as u64;
            while self.layers.len() > 1 {
                self.pop_layer();
            }
        }
        let base = match self.layers.first() {
            Some(b) => b.clone(),
            None => Vec::new(),
        };
        let mut out = vec![0u8; base.len()];
        for i in (0..base.len()).step_by(4) {
            let a = base[i + 3].clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            for k in 0..3 {
                out[i + k] = (base[i + k] / a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out[i + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        out
    }
}

impl<'a> ColorPainter for Painter<'a> {
    fn push_transform(&mut self, transform: SkrifTransform) {
        self.stats.transforms_pushed += 1;
        let inner = Mat::from_skrifa(&transform);
        let cur = self.current();
        self.transforms.push(cur.then(&inner));
    }

    fn pop_transform(&mut self) {
        if self.transforms.len() > 1 {
            self.transforms.pop();
        } else {
            self.stats.transform_underflow += 1;
        }
    }

    fn push_clip_glyph(&mut self, glyph_id: GlyphId) {
        self.stats.clips_glyph += 1;
        self.ensure_outline(glyph_id);
        let path = self
            .outline_cache
            .get(&glyph_id.to_u32())
            .cloned()
            .unwrap_or_default();
        let mask = self.rasterize_path(&path, self.current());
        self.intersect_clip(mask);
    }

    fn push_clip_box(&mut self, clip_box: BoundingBox<f32>) {
        self.stats.clips_box += 1;
        let n = (self.w as usize) * (self.h as usize);
        let mut mask = vec![0u8; n];
        match self.current().invert() {
            Some(inv) => {
                for y in 0..self.h {
                    for x in 0..self.w {
                        let (ux, uy) = inv.apply((x as f32 + 0.5, y as f32 + 0.5));
                        if ux >= clip_box.x_min
                            && ux <= clip_box.x_max
                            && uy >= clip_box.y_min
                            && uy <= clip_box.y_max
                        {
                            mask[(y * self.w + x) as usize] = 255;
                        }
                    }
                }
            }
            None => {
                self.stats.clip_box_singular += 1;
            }
        }
        self.intersect_clip(mask);
    }

    fn pop_clip(&mut self) {
        if self.clips.len() > 1 {
            self.clips.pop();
        } else {
            self.stats.clip_underflow += 1;
        }
    }

    fn fill(&mut self, brush: Brush<'_>) {
        self.stats.fills_total += 1;
        let kind = match brush {
            Brush::Solid { palette_index, alpha } => {
                self.stats.fills_solid += 1;
                PaintKind::Solid(self.palette_rgba(palette_index, alpha))
            }
            Brush::LinearGradient { p0, p1, color_stops, extend } => {
                self.stats.fills_linear += 1;
                if color_stops.is_empty() {
                    self.stats.empty_gradients += 1;
                }
                if extend == Extend::Unknown {
                    self.stats.extend_unknown += 1;
                }
                let stops = self.resolve_stops(color_stops);
                PaintKind::Linear { p0: (p0.x, p0.y), p1: (p1.x, p1.y), stops, extend }
            }
            Brush::RadialGradient { c0, r0, c1, r1, color_stops, extend } => {
                self.stats.fills_radial += 1;
                if color_stops.is_empty() {
                    self.stats.empty_gradients += 1;
                }
                if extend == Extend::Unknown {
                    self.stats.extend_unknown += 1;
                }
                let stops = self.resolve_stops(color_stops);
                PaintKind::Radial {
                    c0: (c0.x, c0.y),
                    r0,
                    c1: (c1.x, c1.y),
                    r1,
                    stops,
                    extend,
                }
            }
            Brush::SweepGradient { c0, start_angle, end_angle, color_stops, extend } => {
                self.stats.fills_sweep += 1;
                if color_stops.is_empty() {
                    self.stats.empty_gradients += 1;
                }
                if extend == Extend::Unknown {
                    self.stats.extend_unknown += 1;
                }
                let stops = self.resolve_stops(color_stops);
                PaintKind::Sweep {
                    c0: (c0.x, c0.y),
                    start_angle,
                    end_angle,
                    stops,
                    extend,
                }
            }
        };

        let clip = self.clips.last().cloned().unwrap_or_default();
        let inv = self.current().invert();
        let (w, h) = (self.w, self.h);
        let mut radial_deg = false;
        let mut sweep_deg = false;
        let layer = match self.layers.last_mut() {
            Some(l) => l,
            None => return,
        };
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                let ca = clip.get(idx).copied().unwrap_or(0) as f32 / 255.0;
                if ca <= 0.0 {
                    continue;
                }
                let color: [f32; 4] = match &kind {
                    PaintKind::Solid(c) => *c,
                    PaintKind::Linear { p0, p1, stops, extend } => {
                        let uv = inv
                            .map(|m| m.apply((x as f32 + 0.5, y as f32 + 0.5)))
                            .unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
                        sample_stops(stops, linear_t(uv, *p0, *p1), Some(*extend))
                    }
                    PaintKind::Radial { c0, r0, c1, r1, stops, extend } => {
                        let uv = inv
                            .map(|m| m.apply((x as f32 + 0.5, y as f32 + 0.5)))
                            .unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
                        let (t, deg) = radial_t(uv, *c0, *r0, *c1, *r1);
                        if deg {
                            radial_deg = true;
                        }
                        sample_stops(stops, t, Some(*extend))
                    }
                    PaintKind::Sweep { c0, start_angle, end_angle, stops, extend } => {
                        let uv = inv
                            .map(|m| m.apply((x as f32 + 0.5, y as f32 + 0.5)))
                            .unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
                        let (t, deg) = sweep_t(uv, *c0, *start_angle, *end_angle, *extend);
                        if deg {
                            sweep_deg = true;
                        }
                        sample_stops(stops, t, None)
                    }
                };
                let a_eff = color[3].clamp(0.0, 1.0) * ca;
                if a_eff <= 0.0 {
                    continue;
                }
                let i = idx * 4;
                if i + 3 >= layer.len() {
                    continue;
                }
                let ia = 1.0 - a_eff;
                for k in 0..3 {
                    layer[i + k] = color[k] * a_eff + layer[i + k] * ia;
                }
                layer[i + 3] = a_eff + layer[i + 3] * ia;
            }
        }
        if radial_deg {
            self.stats.radial_degenerate += 1;
        }
        if sweep_deg {
            self.stats.sweep_degenerate += 1;
        }
    }

    fn push_layer(&mut self, composite_mode: CompositeMode) {
        self.stats.layers_pushed += 1;
        if composite_mode == CompositeMode::SrcOver {
            self.stats.composite_src_over += 1;
        } else {
            // Only SrcOver is implemented; every other mode falls back to it
            // and is counted here and per-mode.
            self.stats.composite_fallback += 1;
            *self
                .stats
                .composite_by_mode
                .entry(composite_name(composite_mode).to_string())
                .or_insert(0) += 1;
        }
        let n = (self.w as usize) * (self.h as usize) * 4;
        self.layers.push(vec![0.0f32; n]);
        self.layer_modes.push(composite_mode);
    }

    fn pop_layer(&mut self) {
        if self.layers.len() <= 1 {
            self.stats.layer_underflow += 1;
            return;
        }
        let src = self.layers.pop().unwrap_or_default();
        self.layer_modes.pop();
        let dst = match self.layers.last_mut() {
            Some(d) => d,
            None => return,
        };
        for i in (0..src.len().min(dst.len())).step_by(4) {
            let sa = src[i + 3];
            let ia = 1.0 - sa;
            dst[i] = src[i] + dst[i] * ia;
            dst[i + 1] = src[i + 1] + dst[i + 1] * ia;
            dst[i + 2] = src[i + 2] + dst[i + 2] * ia;
            dst[i + 3] = sa + dst[i + 3] * ia;
        }
    }
}

/// Isolated cosmic-text helper: shaping (GSUB ligature resolution) and the
/// CBDT/swash path used by emoji_probe.rs, on a fontdb with only this font.
struct CosmicHelper {
    fs: FontSystem,
}

impl CosmicHelper {
    fn new(font_bytes: &[u8]) -> Option<Self> {
        let mut db = fontdb::Database::new();
        db.load_font_data(font_bytes.to_vec());
        let first_family = db
            .faces()
            .next()
            .and_then(|f| f.families.first().map(|(n, _)| n.clone()))?;
        if !first_family.is_empty() {
            db.set_sans_serif_family(first_family);
        }
        Some(Self {
            fs: FontSystem::new_with_locale_and_db("tr-TR".to_string(), db),
        })
    }

    fn layout(&mut self, text: &str, size: f32) -> Buffer {
        let mut buf = Buffer::new(&mut self.fs, Metrics::new(size, size * 1.3));
        buf.set_size(Some(4096.0), None);
        buf.set_text(text, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fs, false);
        buf
    }

    /// First shaped glyph of `cluster`: (glyph id, byte start, byte end).
    fn first_glyph(&mut self, cluster: &str) -> Option<(u16, usize, usize)> {
        let buf = self.layout(cluster, 64.0);
        let run = buf.layout_runs().next();
        if std::env::var("COLRV1_DEBUG").is_ok() {
            eprintln!("DEBUG shape {cluster:?}: run={} glyphs={:?}", run.is_some(),
                run.as_ref().map(|r| r.glyphs.iter().map(|g| (g.glyph_id, g.start, g.end, g.font_id)).collect::<Vec<_>>()));
        }
        let g = run?.glyphs.first()?;
        Some((g.glyph_id as u16, g.start, g.end))
    }

    /// Cache key of the first shaped glyph of `cluster` at `size` px, plus its id.
    fn first_cached_glyph(&mut self, cluster: &str, size: f32) -> Option<(CacheKey, u16)> {
        let buf = self.layout(cluster, size);
        let run = buf.layout_runs().next()?;
        let g = run.glyphs.first()?;
        Some((g.physical((0.0, 0.0), 1.0).cache_key, g.glyph_id as u16))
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
    if let Ok(v) = std::env::var("COLRV1_DEVICE") {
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

fn has_table(bytes: &[u8], tag: &str) -> bool {
    let base = if bytes.starts_with(b"ttcf") {
        be_u32(bytes, 8).unwrap_or(0) as usize
    } else {
        0
    };
    let n = be_u16(bytes, base + 4).unwrap_or(0) as usize;
    for i in 0..n {
        let rec = base + 12 + i * 16;
        if let Some(t) = bytes.get(rec..rec + 4) {
            if t == tag.as_bytes() {
                return true;
            }
        }
    }
    false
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

fn discover_default_font() -> Option<PathBuf> {
    if let Ok(v) = std::env::var("COLRV1_FONT") {
        if !v.trim().is_empty() {
            return Some(PathBuf::from(v));
        }
    }
    if cfg!(target_os = "android") {
        let p = PathBuf::from("/system/fonts/NotoColorEmoji.ttf");
        if p.is_file() {
            return Some(p);
        }
        collect_fonts_where(Path::new("/system/fonts"), |n| n.contains("emoji"))
            .into_iter()
            .next()
    } else {
        let mut v = collect_fonts_where(Path::new("/usr/share/fonts"), |n| {
            n.contains("noto") && n.contains("emoji")
        });
        v.sort();
        v.into_iter().next()
    }
}

fn find_cbdt_font(exclude: &Path) -> Option<PathBuf> {
    if let Ok(v) = std::env::var("COLRV1_CBDT_FONT") {
        if !v.trim().is_empty() {
            return Some(PathBuf::from(v));
        }
    }
    if cfg!(target_os = "android") {
        return None;
    }
    let mut cands = collect_fonts_where(Path::new("/usr/share/fonts"), |n| {
        n.contains("noto") && n.contains("emoji")
    });
    cands.sort();
    for p in cands {
        if p == exclude {
            continue;
        }
        if let Ok(b) = std::fs::read(&p) {
            if has_table(&b, "CBDT") {
                return Some(p);
            }
        }
    }
    None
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

fn count_colored(rgba: &[u8]) -> (usize, usize, usize) {
    let (mut colored, mut alpha_nz, mut opaque) = (0usize, 0usize, 0usize);
    for px in rgba.chunks_exact(4) {
        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
        if a > 0 {
            alpha_nz += 1;
            if !(r == g && g == b) {
                colored += 1;
            }
        }
        if a == 255 {
            opaque += 1;
        }
    }
    (colored, alpha_nz, opaque)
}

struct Img {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

impl Img {
    fn new(w: u32, h: u32, bg: [u8; 4]) -> Self {
        let mut px = vec![0u8; (w as usize) * (h as usize) * 4];
        for p in px.chunks_mut(4) {
            p.copy_from_slice(&bg);
        }
        Img { w, h, px }
    }

    fn blend_pixel(&mut self, x: i32, y: i32, src: [u8; 4]) {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return;
        }
        let sa = src[3] as f32 / 255.0;
        if sa <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let da = self.px[i + 3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 {
            return;
        }
        for k in 0..3 {
            let sc = src[k] as f32;
            let dc = self.px[i + k] as f32;
            self.px[i + k] = ((sc * sa + dc * da * (1.0 - sa)) / oa)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
        self.px[i + 3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    fn blit_cell(&mut self, cell: &[u8], cell_size: u32, ox: i32, oy: i32) {
        for y in 0..cell_size {
            for x in 0..cell_size {
                let i = ((y * cell_size + x) * 4) as usize;
                if i + 3 >= cell.len() {
                    continue;
                }
                self.blend_pixel(
                    ox + x as i32,
                    oy + y as i32,
                    [cell[i], cell[i + 1], cell[i + 2], cell[i + 3]],
                );
            }
        }
    }
}

/// Scales src (nearest neighbour) into the padded dst rect, centred.
fn blit_scaled_fit(dst: &mut Img, src: &Img) {
    if src.w == 0 || src.h == 0 || dst.w == 0 || dst.h == 0 {
        return;
    }
    let pad: i32 = 4.min((dst.w / 4).max(1) as i32).min((dst.h / 4).max(1) as i32);
    let avail_w = dst.w as i32 - 2 * pad;
    let avail_h = dst.h as i32 - 2 * pad;
    if avail_w <= 0 || avail_h <= 0 {
        return;
    }
    let scale = (avail_w as f32 / src.w as f32).min(avail_h as f32 / src.h as f32);
    if !(scale > 0.0 && scale.is_finite()) {
        return;
    }
    let disp_w = ((src.w as f32 * scale).round() as i32).max(1);
    let disp_h = ((src.h as f32 * scale).round() as i32).max(1);
    let ox = (dst.w as i32 - disp_w) / 2;
    let oy = (dst.h as i32 - disp_h) / 2;
    for dy in 0..disp_h {
        let sy = (dy as i64 * src.h as i64 / disp_h as i64).min(src.h as i64 - 1) as u32;
        for dx in 0..disp_w {
            let sx = (dx as i64 * src.w as i64 / disp_w as i64).min(src.w as i64 - 1) as u32;
            let i = ((sy * src.w + sx) * 4) as usize;
            if i + 3 >= src.px.len() {
                continue;
            }
            dst.blend_pixel(
                ox + dx,
                oy + dy,
                [src.px[i], src.px[i + 1], src.px[i + 2], src.px[i + 3]],
            );
        }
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

struct ResolvedGlyph {
    gid: Option<GlyphId>,
    resolution: String,
}

fn resolve_gid(font: &FontRef, cosmic: &mut Option<CosmicHelper>, cluster: &str) -> ResolvedGlyph {
    let chars: Vec<char> = cluster.chars().collect();
    if chars.is_empty() {
        return ResolvedGlyph { gid: None, resolution: "empty_cluster".to_string() };
    }
    let first = chars[0];
    // cmap14 Unicode variation sequences (for example U+2764 U+FE0F).
    if chars.len() >= 2 {
        let second = chars[1] as u32;
        if (0xFE00..=0xFE0F).contains(&second) || (0xE0100..=0xE01EF).contains(&second) {
            if let Some(v) = font.charmap().map_variant(first, chars[1]) {
                if let MapVariant::Variant(g) = v {
                    return ResolvedGlyph {
                        gid: Some(g),
                        resolution: "cmap14_variant".to_string(),
                    };
                }
            }
        }
    }
    // Multi-codepoint clusters (skin tones, ZWJ sequences) need GSUB shaping.
    if chars.len() >= 2 {
        if let Some(helper) = cosmic.as_mut() {
            if let Some((gid, start, end)) = helper.first_glyph(cluster) {
                let resolution = if start == 0 && end == cluster.len() {
                    "gsub_shaping_whole_cluster"
                } else {
                    "gsub_shaping_partial_cluster"
                };
                return ResolvedGlyph {
                    gid: Some(GlyphId::new(gid as u32)),
                    resolution: resolution.to_string(),
                };
            }
        }
    }
    if let Some(g) = font.charmap().map(first) {
        let resolution = if chars.len() >= 2 {
            "cmap_first_codepoint_fallback"
        } else {
            "cmap"
        };
        return ResolvedGlyph { gid: Some(g), resolution: resolution.to_string() };
    }
    if let Some(helper) = cosmic.as_mut() {
        if let Some((gid, _, _)) = helper.first_glyph(cluster) {
            return ResolvedGlyph {
                gid: Some(GlyphId::new(gid as u32)),
                resolution: "gsub_shaping_fallback".to_string(),
            };
        }
    }
    ResolvedGlyph { gid: None, resolution: "not_found".to_string() }
}

/// Fits the glyph clip/bounding box (font units, Y up) into a size x size
/// cell with padding, keeping aspect ratio. Falls back to the full em box.
fn fit_transform(bbox: Option<(f32, f32, f32, f32)>, upem: u16, size: u32) -> Mat {
    let (x_min, y_min, x_max, y_max) = match bbox {
        Some(b) if b.is_finite_all() && b.2 > b.0 && b.3 > b.1 => b,
        _ => (0.0, 0.0, upem.max(1) as f32, upem.max(1) as f32),
    };
    let bw = x_max - x_min;
    let bh = y_max - y_min;
    let mut pad = (size / 16).max(2);
    if size >= 4 {
        pad = pad.min(size / 4);
    } else {
        pad = 0;
    }
    let avail = (size.saturating_sub(2 * pad).max(1)) as f32;
    let mut scale = (avail / bw).min(avail / bh);
    if !(scale > 0.0 && scale.is_finite()) {
        scale = size as f32 / upem.max(1) as f32;
    }
    let cx = (x_min + x_max) / 2.0;
    let cy = (y_min + y_max) / 2.0;
    let half = size as f32 / 2.0;
    Mat {
        a: scale,
        b: 0.0,
        c: 0.0,
        d: -scale,
        e: half - cx * scale,
        f: half + cy * scale,
    }
}

trait FiniteAll {
    fn is_finite_all(&self) -> bool;
}

impl FiniteAll for (f32, f32, f32, f32) {
    fn is_finite_all(&self) -> bool {
        self.0.is_finite() && self.1.is_finite() && self.2.is_finite() && self.3.is_finite()
    }
}

fn codepoints_json(cluster: &str) -> Vec<String> {
    cluster.chars().map(|c| format!("U+{:04X}", c as u32)).collect()
}

fn paint_glyph(
    font: &FontRef,
    color_glyphs: &skrifa::color::ColorGlyphCollection,
    painter: &mut Painter,
    resolved: &ResolvedGlyph,
    cluster: &str,
    size: u32,
    upem: u16,
) -> (Vec<u8>, Value) {
    let _ = font;
    let mut cell = vec![0u8; (size as usize) * (size as usize) * 4];
    let mut stats = Stats::default();
    let mut timing = stats_json(&[], WARMUP);
    let mut bbox_json = Value::Null;
    let mut has_colrv1 = false;
    let mut error: Option<String> = None;

    match resolved.gid {
        None => {
            error = Some("glif bulunamadi: cmap ve GSUB cozumunun ikisi de bos".to_string());
        }
        Some(gid) => {
            match color_glyphs.get_with_format(gid, ColorGlyphFormat::ColrV1) {
                None => {
                    error = Some(
                        "COLRv1 ColorGlyph yok (gid bulundu ama paint grafigi yok; V0/CBDT olabilir)"
                            .to_string(),
                    );
                }
                Some(cg) => {
                    has_colrv1 = true;
                    let bbox = cg.bounding_box(LocationRef::default(), Size::unscaled());
                    let bbox_t = bbox.map(|b| (b.x_min, b.y_min, b.x_max, b.y_max));
                    bbox_json = match bbox_t {
                        Some((a, b, c, d)) => json!([a, b, c, d]),
                        None => Value::Null,
                    };
                    let base = fit_transform(bbox_t, upem, size);
                    for _ in 0..WARMUP {
                        painter.reset(size, size, base);
                        if let Err(e) = cg.paint(LocationRef::default(), painter) {
                            error = Some(format!("paint hatasi (isinma): {e}"));
                        }
                    }
                    let mut times: Vec<f64> = Vec::new();
                    for _ in 0..RUNS {
                        painter.reset(size, size, base);
                        let t = Instant::now();
                        let r = cg.paint(LocationRef::default(), painter);
                        times.push(t.elapsed().as_secs_f64() * 1e6);
                        if let Err(e) = r {
                            error = Some(format!("paint hatasi: {e}"));
                        }
                        std::hint::black_box(painter.stats.fills_total);
                    }
                    cell = painter.to_rgba();
                    stats = painter.stats.clone();
                    timing = stats_json(&times, WARMUP);
                }
            }
        }
    }

    let (colored, alpha_nz, opaque) = count_colored(&cell);
    let v = json!({
        "cluster": cluster,
        "codepoints": codepoints_json(cluster),
        "glyph_id": resolved.gid.map(|g| g.to_u32()),
        "resolution": resolved.resolution,
        "colrv1_present": has_colrv1,
        "bounding_box_font_units": bbox_json,
        "colored_pixels": colored,
        "alpha_pixels": alpha_nz,
        "opaque_pixels": opaque,
        "paint_counts": stats.to_json(),
        "unsupported_paint_total": stats.unsupported_paint_total(),
        "timing_us": timing,
        "error": error,
    });
    (cell, v)
}

fn content_name(c: SwashContent) -> &'static str {
    match c {
        SwashContent::Mask => "Mask",
        SwashContent::Color => "Color",
        SwashContent::SubpixelMask => "SubpixelMask",
    }
}

struct CbdtRenderer {
    helper: CosmicHelper,
    cache: SwashCache,
}

impl CbdtRenderer {
    fn new(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            helper: CosmicHelper::new(bytes)?,
            cache: SwashCache::new(),
        })
    }

    /// Renders one cluster through the cosmic-text/swash CBDT path (the same
    /// route emoji_probe uses) into a transparent size x size RGBA cell.
    fn render(&mut self, cluster: &str, size: u32) -> (Vec<u8>, Value) {
        let mut cell_img = Img::new(size, size, [0, 0, 0, 0]);
        let mut gid: Option<u16> = None;
        let mut cname = "None";
        let mut iw = 0u32;
        let mut ih = 0u32;
        let mut found = false;
        if let Some((cache_key, g)) = self.helper.first_cached_glyph(cluster, size as f32) {
            gid = Some(g);
            found = true;
            let cache_key: CacheKey = cache_key;
            if let Some(image) = self.cache.get_image_uncached(&mut self.helper.fs, cache_key) {
                cname = content_name(image.content);
                iw = image.placement.width;
                ih = image.placement.height;
                let mut src = Img::new(iw, ih, [0, 0, 0, 0]);
                for row in 0..ih {
                    for col in 0..iw {
                        let idx = (row * iw + col) as usize;
                        let px: [u8; 4] = match image.content {
                            SwashContent::Color => {
                                let s = idx * 4;
                                if s + 3 < image.data.len() {
                                    [
                                        image.data[s],
                                        image.data[s + 1],
                                        image.data[s + 2],
                                        image.data[s + 3],
                                    ]
                                } else {
                                    [0, 0, 0, 0]
                                }
                            }
                            SwashContent::Mask => {
                                let a = image.data.get(idx).copied().unwrap_or(0);
                                [235, 235, 240, a]
                            }
                            SwashContent::SubpixelMask => {
                                let a = image.data.get(idx * 4 + 1).copied().unwrap_or(0);
                                [235, 235, 240, a]
                            }
                        };
                        let o = idx * 4;
                        if o + 3 < src.px.len() {
                            src.px[o..o + 4].copy_from_slice(&px);
                        }
                    }
                }
                blit_scaled_fit(&mut cell_img, &src);
            }
        }
        let (colored, alpha_nz, _opaque) = count_colored(&cell_img.px);
        let v = json!({
            "cluster": cluster,
            "codepoints": codepoints_json(cluster),
            "glyph_id": gid,
            "found": found,
            "content": cname,
            "image_width": iw,
            "image_height": ih,
            "colored_pixels": colored,
            "alpha_pixels": alpha_nz,
        });
        (cell_img.px, v)
    }
}

fn build_sheet(
    cells: &[Vec<u8>],
    compare_cells: Option<&[Vec<u8>]>,
    cell: u32,
) -> Img {
    let gap: u32 = 8;
    let pad: u32 = 8;
    let n = cells.len() as u32;
    let cols = if compare_cells.is_some() { n * 2 } else { n };
    let w = pad * 2 + cols * cell + cols.saturating_sub(1) * gap;
    let h = pad * 2 + cell;
    let mut img = Img::new(w, h, [24, 26, 34, 255]);
    let mut seq: u32 = 0;
    for i in 0..cells.len() {
        let ox = (pad + seq * (cell + gap)) as i32;
        img.blit_cell(&cells[i], cell, ox, pad as i32);
        seq += 1;
        if let Some(comp) = compare_cells {
            let ox2 = (pad + seq * (cell + gap)) as i32;
            img.blit_cell(&comp[i], cell, ox2, pad as i32);
            seq += 1;
        }
    }
    img
}

#[derive(Default)]
struct Opts {
    font: Option<PathBuf>,
    compare_font: Option<PathBuf>,
    out_dir: PathBuf,
    device: Option<String>,
    sizes: Vec<u32>,
}

fn take_value(args: &[String], i: &mut usize, inline: Option<String>, name: &str) -> Result<String, String> {
    if let Some(v) = inline {
        return Ok(v);
    }
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{name} icin deger gerekli"))
}

fn parse_sizes(v: &str) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for part in v.split(',') {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        let n: u32 = t
            .parse()
            .map_err(|_| format!("--sizes pozitif tam sayi olmali, verilen: {v}"))?;
        if n == 0 || n > 4096 {
            return Err(format!("--sizes 1..4096 araliginda olmali, verilen: {v}"));
        }
        out.push(n);
    }
    if out.is_empty() {
        return Err("--sizes bos olamaz".to_string());
    }
    Ok(out)
}

fn parse_args() -> Result<Opts, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = Opts {
        font: None,
        compare_font: None,
        out_dir: PathBuf::from("results"),
        device: None,
        sizes: vec![64, 128],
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
            "--font" => {
                let v = take_value(&args, &mut i, inline, "--font")?;
                opts.font = Some(PathBuf::from(v));
            }
            "--compare-font" | "--cbdt-font" => {
                let v = take_value(&args, &mut i, inline, "--compare-font")?;
                opts.compare_font = Some(PathBuf::from(v));
            }
            "--out-dir" => {
                let v = take_value(&args, &mut i, inline, "--out-dir")?;
                opts.out_dir = PathBuf::from(v);
            }
            "--device" => {
                let v = take_value(&args, &mut i, inline, "--device")?;
                opts.device = Some(v);
            }
            "--sizes" => {
                let v = take_value(&args, &mut i, inline, "--sizes")?;
                opts.sizes = parse_sizes(&v)?;
            }
            _ if key.starts_with('-') => {
                return Err(format!("bilinmeyen secenek {key} (yardim: --help)"));
            }
            _ => {
                if opts.font.is_some() {
                    return Err(format!(
                        "birden fazla yazi tipi verildi: {} (yardim: --help)",
                        arg
                    ));
                }
                opts.font = Some(PathBuf::from(arg.clone()));
            }
        }
        i += 1;
    }
    Ok(opts)
}

fn resolve_font_path(arg: Option<PathBuf>) -> Result<PathBuf, String> {
    let path = match arg {
        Some(p) => p,
        None => discover_default_font().ok_or_else(|| {
            "olc\u{00fc}lecek yazi tipi bulunamadi; --font ile yol verin \
             (Android: /system/fonts/NotoColorEmoji.ttf, PC: /usr/share/fonts altindaki NotoColorEmoji.ttf)"
                .to_string()
        })?,
    };
    if path.is_dir() {
        let files = collect_fonts_where(&path, |n| n.contains("emoji"));
        files.into_iter().next().ok_or_else(|| {
            format!(
                "{} dizininde *Emoji* dosyasi bulunamadi",
                path.display()
            )
        })
    } else {
        Ok(path)
    }
}

fn run() -> Result<(), String> {
    let opts = parse_args()?;
    let device = opts
        .device
        .as_deref()
        .map(sanitize)
        .unwrap_or_else(default_device);
    let font_path = resolve_font_path(opts.font.clone())?;
    let bytes = std::fs::read(&font_path)
        .map_err(|e| format!("{} okunamadi: {e}", font_path.display()))?;
    if bytes.len() < 12 {
        return Err(format!("{} cok kucuk, sfnt basligi yok", font_path.display()));
    }
    let font = FontRef::new(&bytes)
        .map_err(|e| format!("{} skrifa ile acilamadi: {e}", font_path.display()))?;
    let upem = font
        .metrics(Size::unscaled(), LocationRef::default())
        .units_per_em;
    if upem == 0 {
        return Err(format!(
            "{}: units_per_em sifir",
            font_path.display()
        ));
    }

    let palettes = font.color_palettes();
    let palette_count = palettes.len();
    let palette: Vec<[u8; 4]> = palettes
        .get(0)
        .map(|p| {
            p.colors()
                .iter()
                .map(|c| {
                    let (r, g, b, a) = (c.red, c.green, c.blue, c.alpha);
                    [r, g, b, a]
                })
                .collect::<Vec<[u8; 4]>>()
        })
        .unwrap_or_default();

    let outlines = font.outline_glyphs();
    let color_glyphs = font.color_glyphs();
    let mut cosmic: Option<CosmicHelper> = CosmicHelper::new(&bytes);

    // Optional CBDT comparison render (emoji_probe path: cosmic-text/swash).
    let compare_path: Option<PathBuf> = match opts.compare_font.clone() {
        Some(p) => Some(p),
        None => find_cbdt_font(&font_path),
    };
    let mut cbdt_note: Option<String> = None;
    let mut cbdt_renderer: Option<CbdtRenderer> = None;
    let mut cbdt_path_json = Value::Null;
    if let Some(cp) = compare_path.clone() {
        cbdt_path_json = json!(cp.display().to_string());
        match std::fs::read(&cp) {
            Ok(cbytes) => match CbdtRenderer::new(&cbytes) {
                Some(r) => cbdt_renderer = Some(r),
                None => {
                    cbdt_note = Some(format!(
                        "CBDT yazitipisi cosmic-text ile yuklenemedi: {}",
                        cp.display()
                    ));
                }
            },
            Err(e) => {
                cbdt_note = Some(format!("CBDT yazitipisi okunamadi {}: {e}", cp.display()));
            }
        }
    } else {
        cbdt_note = Some(
            "CBDT karsilastirma yazitipisi bulunamadi (PC'de /usr/share/fonts altinda Noto Color Emoji gerekir ya da --compare-font verin)"
                .to_string(),
        );
    }

    std::fs::create_dir_all(&opts.out_dir)
        .map_err(|e| format!("cikti dizini acilamadi {}: {e}", opts.out_dir.display()))?;

    let mut sizes_json: Vec<Value> = Vec::new();
    for &size in &opts.sizes {
        let mut painter = Painter::new(
            outlines.clone(),
            palette.clone(),
            size,
            size,
            Mat::identity(),
        );
        let mut cells: Vec<Vec<u8>> = Vec::new();
        let mut glyphs_json: Vec<Value> = Vec::new();
        for cluster in GLYPH_CLUSTERS {
            eprintln!(
                "COLRV1 {} boyut={} glif={}",
                font_path.display(),
                size,
                cluster
            );
            let resolved = resolve_gid(&font, &mut cosmic, cluster);
            let (cell, v) = paint_glyph(
                &font,
                &color_glyphs,
                &mut painter,
                &resolved,
                cluster,
                size,
                upem,
            );
            cells.push(cell);
            glyphs_json.push(v);
        }

        let (mut cbdt_cells, mut cbdt_glyphs_json): (Vec<Vec<u8>>, Vec<Value>) = (Vec::new(), Vec::new());
        if let Some(renderer) = cbdt_renderer.as_mut() {
            for cluster in GLYPH_CLUSTERS {
                let (cell, v) = renderer.render(cluster, size);
                cbdt_cells.push(cell);
                cbdt_glyphs_json.push(v);
            }
        }
        let has_compare = cbdt_renderer.is_some() && cbdt_cells.len() == cells.len();

        let sheet = build_sheet(&cells, if has_compare { Some(&cbdt_cells) } else { None }, size);
        let png_name = format!("colrv1-{device}-{size}.png");
        let png_path = opts.out_dir.join(&png_name);
        write_png(&png_path, &sheet)?;
        let mut compare_png_json = Value::Null;
        if has_compare {
            let cmp_sheet = build_sheet(&cells, Some(&cbdt_cells), size);
            let cmp_name = format!("colrv1-{device}-{size}-compare.png");
            let cmp_path = opts.out_dir.join(&cmp_name);
            write_png(&cmp_path, &cmp_sheet)?;
            compare_png_json = json!(cmp_path.display().to_string());
        }

        let colored_glyphs = glyphs_json
            .iter()
            .filter(|v| v["colored_pixels"].as_u64().unwrap_or(0) > 0)
            .count();
        sizes_json.push(json!({
            "size_px": size,
            "png": png_path.display().to_string(),
            "compare_png": compare_png_json,
            "glyphs": glyphs_json,
            "cbdt": {
                "path": cbdt_path_json.clone(),
                "present": cbdt_renderer.is_some(),
                "note_tr": cbdt_note,
                "glyphs": cbdt_glyphs_json,
            },
            "summary": {
                "glyphs": GLYPH_CLUSTERS.len(),
                "colrv1_colored_glyphs": colored_glyphs,
            },
        }));
    }

    let generated_unix_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let root = json!({
        "probe": "colrv1",
        "version": 1,
        "generated_unix_s": generated_unix_s,
        "device": device,
        "platform_os": std::env::consts::OS,
        "platform_arch": std::env::consts::ARCH,
        "text": "\u{1F600}\u{1F44D}\u{1F3FD}\u{2764}\u{FE0F}\u{1F389}\u{1F525}",
        "clusters": GLYPH_CLUSTERS,
        "sizes_px": opts.sizes,
        "rasterizer": "zeno 0.3.3 Mask Alpha (NonZero), per-pixel gradient evaluation in this binary",
        "skrifa": "0.44.0",
        "font": {
            "path": font_path.display().to_string(),
            "file_name": font_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            "file_bytes": bytes.len(),
            "units_per_em": upem,
            "tables": {
                "COLR": has_table(&bytes, "COLR"),
                "CPAL": has_table(&bytes, "CPAL"),
                "CBDT": has_table(&bytes, "CBDT"),
                "CBLC": has_table(&bytes, "CBLC"),
                "SVG ": has_table(&bytes, "SVG "),
                "sbix": has_table(&bytes, "sbix"),
            },
            "cpal_palette_count": palette_count,
            "cpal_palette0_entries": palette.len(),
        },
        "sizes": sizes_json,
        "timing_note_tr": "olcum basina bir paint cagrisi; isinma kosulari (3) atildi, medyan/p99/min/max 30 kosudan; outline onbellegi kosular arasi korunur",
    });

    let json_text = serde_json::to_string_pretty(&root).expect("JSON uretilemedi");
    let json_path = opts.out_dir.join(format!("colrv1-{device}.json"));
    std::fs::write(&json_path, &json_text)
        .map_err(|e| format!("JSON yazilamadi {}: {e}", json_path.display()))?;
    eprintln!("COLRV1_TAMAM json={}", json_path.display());
    println!("{json_text}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("HATA: {e}");
        std::process::exit(2);
    }
}

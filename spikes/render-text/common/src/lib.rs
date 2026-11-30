//! K4/K5 denemesi — iki arka ucun ortak sahnesi.
//!
//! Sahne 1920×1080 sanal pikselde tanımlanır: arka plan, 3 karakter, yarı saydam metin
//! kutusu, iki sahne arası 0,5 sn solma ve cosmic-text ile dizilen (Türkçe + Arapça + emoji)
//! daktilo efektli, satır kaydırmalı metin. Arka uç yalnız dokuları yükler ve her karede
//! `build_frame` çıktısını (köşe dizisi + doku grupları) çizer.

use std::time::Instant;

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Wrap,
    fontdb,
};

pub const W: f32 = 1920.0;
pub const H: f32 = 1080.0;

pub const TEXT: &str = "Işığı söndür, çğıöşü! Yaşlı adam kapıyı araladı ve fısıldadı: \
«مرحبا بالعالم، كيف حالك اليوم؟» 😀🎉 Sonra sessizlik çöktü; ağaçların arasından ılık \
bir rüzgâr esti ve gece ağır ağır ilerledi. 🌙✨";

/// Daktilo hızı (karakter/sn) ve sahne süresi.
const CPS: f32 = 80.0;
const SCENE_LEN: f32 = 3.0;
const FADE: f32 = 0.5;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Doku kimlikleri; `textures()` bu sırayla döner.
pub const TEX_BG: usize = 0;
pub const TEX_SPRITE: usize = 1;
pub const TEX_WHITE: usize = 2;
pub const TEX_ATLAS: usize = 3;

pub struct Texture {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct Batch {
    pub tex: usize,
    pub first: u32,
    pub count: u32,
}

#[derive(Default)]
pub struct Frame {
    pub verts: Vec<Vertex>,
    pub batches: Vec<Batch>,
}

impl Frame {
    fn quad(&mut self, tex: usize, rect: [f32; 4], uv: [f32; 4], color: [f32; 4]) {
        let [x, y, w, h] = rect;
        let [u0, v0, u1, v1] = uv;
        let first = self.verts.len() as u32;
        let v = |px, py, u, vv| Vertex { pos: [px, py], uv: [u, vv], color };
        self.verts.extend_from_slice(&[
            v(x, y, u0, v0),
            v(x + w, y, u1, v0),
            v(x, y + h, u0, v1),
            v(x + w, y, u1, v0),
            v(x + w, y + h, u1, v1),
            v(x, y + h, u0, v1),
        ]);
        match self.batches.last_mut() {
            Some(b) if b.tex == tex && b.first + b.count == first => b.count += 6,
            _ => self.batches.push(Batch { tex, first, count: 6 }),
        }
    }
}

struct Glyph {
    /// Mantıksal (kaynak metin) bayt konumu — daktilo bununla açılır, sağdan sola da doğru olur.
    start: usize,
    rect: [f32; 4],
    uv: [f32; 4],
    color_glyph: bool,
}

/// Metin dizgi ölçümleri (mikrosaniye).
#[derive(Debug, Clone, Default)]
pub struct TextStats {
    pub font_load_us: f64,
    pub layout_cold_us: f64,
    pub layout_warm_median_us: f64,
    pub layout_warm_p99_us: f64,
    pub raster_us: f64,
    pub lines: usize,
    pub glyphs: usize,
    /// Durum bazlı dizgi süreleri + yedek yazı tipi/sağdan sola doğrulaması (JSON parçası).
    pub cases_json: String,
}

pub struct Assets {
    pub fonts: Vec<Vec<u8>>,
    pub bg: Vec<u8>,
    pub sprite: Vec<u8>,
}

impl Assets {
    #[cfg(feature = "embed")]
    pub fn load() -> Self {
        Assets {
            fonts: vec![
                include_bytes!("../../../../samples/first_light/Assets/fonts/default.ttf").to_vec(),
                include_bytes!("/usr/share/fonts/noto/NotoSansArabic-Regular.ttf").to_vec(),
                include_bytes!("/usr/share/fonts/noto/NotoColorEmoji.ttf").to_vec(),
            ],
            bg: include_bytes!("../../../../samples/first_light/Assets/images/meadow.jpg").to_vec(),
            sprite: include_bytes!("../../../../samples/first_light/Assets/images/margot.jpg")
                .to_vec(),
        }
    }

    #[cfg(not(feature = "embed"))]
    pub fn load() -> Self {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../samples/first_light/Assets");
        let rd = |p: &str| std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
        Assets {
            fonts: vec![
                rd(&format!("{root}/fonts/default.ttf")),
                rd("/usr/share/fonts/noto/NotoSansArabic-Regular.ttf"),
                rd("/usr/share/fonts/noto/NotoColorEmoji.ttf"),
            ],
            bg: rd(&format!("{root}/images/meadow.jpg")),
            sprite: rd(&format!("{root}/images/margot.jpg")),
        }
    }
}

pub struct Scene {
    textures: Vec<Texture>,
    glyphs: Vec<Glyph>,
    bg_uv: [f32; 4],
    pub text_stats: TextStats,
    /// RT_FREEZE ile zaman sabitlenir (ekran görüntüsü için).
    freeze: Option<f32>,
}

const BOX: [f32; 4] = [80.0, 790.0, 1760.0, 250.0];
const TEXT_PAD: f32 = 40.0;
const FONT_PX: f32 = 40.0;
const ATLAS: u32 = 2048;

fn decode(bytes: &[u8]) -> image::RgbaImage {
    image::load_from_memory(bytes).expect("görsel çözülemedi").to_rgba8()
}

fn attrs() -> Attrs<'static> {
    Attrs::new().family(Family::Name("Liberation Sans"))
}

/// Tek bir metin kutusunu dizer (kaydırma dahil). Ölçümün konusu budur.
pub fn layout(fs: &mut FontSystem, text: &str) -> Buffer {
    let mut buf = Buffer::new(fs, Metrics::new(FONT_PX, FONT_PX * 1.3));
    buf.set_wrap(Wrap::WordOrGlyph);
    buf.set_size(Some(BOX[2] - 2.0 * TEXT_PAD), None);
    buf.set_text(text, &attrs(), Shaping::Advanced, None);
    buf.shape_until_scroll(fs, false);
    buf
}

pub fn font_system(assets: &Assets) -> FontSystem {
    let mut db = fontdb::Database::new();
    for f in &assets.fonts {
        db.load_font_data(f.clone());
    }
    FontSystem::new_with_locale_and_db("tr-TR".into(), db)
}

/// K5: her yazı durumu ayrı ölçülür; yedek yazı tipi ve sağdan sola seviyesi doğrulanır.
fn measure_cases(fs: &mut FontSystem) -> String {
    let cases: [(&str, &str); 4] = [
        ("tr", "Işığı söndür, çğıöşü! İĞÜŞÖÇ ığüşöç"),
        ("ar_rtl", "مرحبا بالعالم، كيف حالك اليوم؟"),
        ("emoji", "😀🎉🌙✨👍🏽👨‍👩‍👧"),
        ("mixed", TEXT),
    ];
    let mut out = Vec::new();
    for (name, text) in cases {
        let mut v: Vec<f64> = (0..200)
            .map(|_| {
                let t = Instant::now();
                std::hint::black_box(layout(fs, text));
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        let buf = layout(fs, text);
        let mut fonts: Vec<String> = Vec::new();
        let (mut rtl_glyphs, mut glyphs, mut notdef) = (0, 0, 0);
        for run in buf.layout_runs() {
            for g in run.glyphs {
                glyphs += 1;
                if g.level.is_rtl() {
                    rtl_glyphs += 1;
                }
                if g.glyph_id == 0 {
                    notdef += 1;
                }
                let fam = fs
                    .db()
                    .face(g.font_id)
                    .map_or("?".to_string(), |f| f.families[0].0.clone());
                if !fonts.contains(&fam) {
                    fonts.push(fam);
                }
            }
        }
        out.push(format!(
            "\"{name}\": {{\"median_us\": {:.1}, \"p99_us\": {:.1}, \"glyphs\": {glyphs}, \"rtl_glyphs\": {rtl_glyphs}, \"notdef\": {notdef}, \"fonts\": {:?}}}",
            percentile(&mut v, 0.5),
            percentile(&mut v, 0.99),
            fonts
        ));
    }
    format!("{{{}}}", out.join(", "))
}

fn percentile(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 - 1.0) * p).round() as usize]
}

impl Scene {
    pub fn new() -> Self {
        let assets = Assets::load();
        let mut stats = TextStats::default();

        let t = Instant::now();
        let mut fs = font_system(&assets);
        stats.font_load_us = t.elapsed().as_secs_f64() * 1e6;

        let t = Instant::now();
        let buf = layout(&mut fs, TEXT);
        stats.layout_cold_us = t.elapsed().as_secs_f64() * 1e6;

        let mut warm: Vec<f64> = (0..200)
            .map(|_| {
                let t = Instant::now();
                let b = layout(&mut fs, TEXT);
                std::hint::black_box(&b);
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        stats.layout_warm_median_us = percentile(&mut warm, 0.5);
        stats.layout_warm_p99_us = percentile(&mut warm, 0.99);
        stats.cases_json = measure_cases(&mut fs);
        tracing::info!(
            target: "rowl.text",
            cold_us = stats.layout_cold_us,
            warm_median_us = stats.layout_warm_median_us,
            "text.layout"
        );

        // Glifleri atlasa bas (raf paketleme).
        let t = Instant::now();
        let mut cache = SwashCache::new();
        let mut atlas = vec![0u8; (ATLAS * ATLAS * 4) as usize];
        // (0,0)'daki 2×2 beyaz alan kullanılmaz; raf 4. pikselden başlar.
        let (mut sx, mut sy, mut shelf_h) = (4u32, 0u32, 0u32);
        let mut placed: std::collections::HashMap<cosmic_text::CacheKey, Option<([u32; 4], [i32; 2], bool)>> =
            Default::default();
        let mut glyphs = Vec::new();
        let ox = BOX[0] + TEXT_PAD;
        let oy = BOX[1] + TEXT_PAD * 0.6;
        for run in buf.layout_runs() {
            stats.lines += 1;
            for g in run.glyphs {
                let pg = g.physical((0.0, 0.0), 1.0);
                let entry = placed.entry(pg.cache_key).or_insert_with(|| {
                    let img = cache.get_image_uncached(&mut fs, pg.cache_key)?;
                    let (w, h) = (img.placement.width, img.placement.height);
                    if w == 0 || h == 0 {
                        return None;
                    }
                    if sx + w + 1 > ATLAS {
                        sx = 0;
                        sy += shelf_h + 1;
                        shelf_h = 0;
                    }
                    assert!(sy + h < ATLAS, "atlas doldu");
                    let color = matches!(img.content, SwashContent::Color);
                    for yy in 0..h {
                        for xx in 0..w {
                            let d = (((sy + yy) * ATLAS + sx + xx) * 4) as usize;
                            let px = match img.content {
                                SwashContent::Mask => {
                                    let a = img.data[(yy * w + xx) as usize];
                                    [255, 255, 255, a]
                                }
                                SwashContent::Color => {
                                    let s = ((yy * w + xx) * 4) as usize;
                                    [img.data[s], img.data[s + 1], img.data[s + 2], img.data[s + 3]]
                                }
                                SwashContent::SubpixelMask => {
                                    let s = ((yy * w + xx) * 4) as usize;
                                    [255, 255, 255, img.data[s + 1]]
                                }
                            };
                            atlas[d..d + 4].copy_from_slice(&px);
                        }
                    }
                    let r = [sx, sy, w, h];
                    sx += w + 1;
                    shelf_h = shelf_h.max(h);
                    Some((r, [img.placement.left, img.placement.top], color))
                });
                if let Some((r, [left, top], color)) = *entry {
                    let a = ATLAS as f32;
                    glyphs.push(Glyph {
                        start: g.start,
                        rect: [
                            ox + (pg.x + left) as f32,
                            oy + run.line_y + (pg.y - top) as f32,
                            r[2] as f32,
                            r[3] as f32,
                        ],
                        uv: [
                            r[0] as f32 / a,
                            r[1] as f32 / a,
                            (r[0] + r[2]) as f32 / a,
                            (r[1] + r[3]) as f32 / a,
                        ],
                        color_glyph: color,
                    });
                }
            }
        }
        // Beyaz piksel (düz renkli dörtgenler için) atlasın köşesinde de dursun.
        for i in 0..4 {
            atlas[i * 4..i * 4 + 4].copy_from_slice(&[255; 4]);
        }
        stats.raster_us = t.elapsed().as_secs_f64() * 1e6;
        stats.glyphs = glyphs.len();

        // Arka plan: "cover" kırpması.
        let bg = decode(&assets.bg);
        let (bw, bh) = (bg.width() as f32, bg.height() as f32);
        let s = (W / bw).max(H / bh);
        let (vw, vh) = (W / s / bw, H / s / bh);
        let bg_uv = [(1.0 - vw) / 2.0, (1.0 - vh) / 2.0, (1.0 + vw) / 2.0, (1.0 + vh) / 2.0];

        // Karakter: margot.jpg'den yumuşak kenarlı oval sprite (saydamlık maskesi).
        let mut spr = decode(&assets.sprite);
        let (sw, sh) = (spr.width() as f32, spr.height() as f32);
        for (x, y, p) in spr.enumerate_pixels_mut() {
            let dx = (x as f32 / sw - 0.5) / 0.42;
            let dy = (y as f32 / sh - 0.5) / 0.5;
            let d = (dx * dx + dy * dy).sqrt();
            p.0[3] = ((1.0 - d) * 12.0).clamp(0.0, 1.0).mul_add(255.0, 0.0) as u8;
        }

        let textures = vec![
            Texture { w: bg.width(), h: bg.height(), rgba: bg.into_raw() },
            Texture { w: spr.width(), h: spr.height(), rgba: spr.into_raw() },
            Texture { w: 2, h: 2, rgba: vec![255; 16] },
            Texture { w: ATLAS, h: ATLAS, rgba: atlas },
        ];

        let freeze = std::env::var("RT_FREEZE").ok().and_then(|s| s.parse().ok());
        Scene { textures, glyphs, bg_uv, text_stats: stats, freeze }
    }

    pub fn textures(&self) -> &[Texture] {
        &self.textures
    }

    /// Bir sahne katmanı: `which` 0/1, `alpha` tüm katmanın saydamlığı, `lt` sahne içi zaman.
    fn layer(&self, f: &mut Frame, which: usize, alpha: f32, lt: f32) {
        let tint = if which == 0 { [1.0, 1.0, 1.0] } else { [0.55, 0.45, 0.75] };
        f.quad(TEX_BG, [0.0, 0.0, W, H], self.bg_uv, [tint[0], tint[1], tint[2], alpha]);
        let xs: [f32; 3] = if which == 0 { [180.0, 770.0, 1360.0] } else { [330.0, 860.0, 1300.0] };
        for (i, x) in xs.iter().enumerate() {
            let bob = ((lt * 2.0 + i as f32) * 1.3).sin() * 6.0;
            let c = [[1.0, 1.0, 1.0], [0.85, 0.95, 1.0], [1.0, 0.9, 0.85]][i];
            f.quad(TEX_SPRITE, [*x, 340.0 + bob, 380.0, 450.0], [0.0, 0.0, 1.0, 1.0], [c[0], c[1], c[2], alpha]);
        }
        f.quad(TEX_WHITE, BOX, [0.25, 0.25, 0.75, 0.75], [0.03, 0.03, 0.08, 0.62 * alpha]);

        // Daktilo: kaynak metnin ilk N karakteri görünür (mantıksal sıra).
        let n = (lt * CPS) as usize;
        let limit = TEXT.char_indices().nth(n).map_or(TEXT.len(), |(b, _)| b);
        for pass in 0..2 {
            for g in self.glyphs.iter().filter(|g| g.start < limit) {
                let [x, y, w, h] = g.rect;
                let (rect, color) = if pass == 0 {
                    if g.color_glyph {
                        continue;
                    }
                    ([x + 2.0, y + 2.0, w, h], [0.0, 0.0, 0.0, 0.8 * alpha])
                } else if g.color_glyph {
                    ([x, y, w, h], [1.0, 1.0, 1.0, alpha])
                } else {
                    ([x, y, w, h], [1.0, 0.97, 0.9, alpha])
                };
                f.quad(TEX_ATLAS, rect, g.uv, color);
            }
        }
    }

    /// `t` saniyedeki kareyi üretir.
    pub fn build_frame(&self, t: f32, f: &mut Frame) {
        f.verts.clear();
        f.batches.clear();
        let t = self.freeze.unwrap_or(t);
        let period = SCENE_LEN * 2.0;
        let tt = t % period;
        let cur = (tt / SCENE_LEN) as usize;
        let lt = tt % SCENE_LEN;
        self.layer(f, cur, 1.0, lt);
        if lt > SCENE_LEN - FADE {
            let a = (lt - (SCENE_LEN - FADE)) / FADE;
            self.layer(f, 1 - cur, a, 0.0);
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

/// Kare süresi istatistiği ve rapor.
#[derive(Default)]
pub struct Recorder {
    pub frames_ms: Vec<f64>,
    pub work_ms: Vec<f64>,
}

impl Recorder {
    pub fn report(
        &mut self,
        backend: &str,
        adapter: &str,
        surface: (u32, u32),
        startup_ms: f64,
        startup_exec_ms: Option<f64>,
        text: &TextStats,
        extra: &str,
    ) -> String {
        // İlk 60 kare ısınma.
        let skip = 60.min(self.frames_ms.len() / 4);
        let mut fr = self.frames_ms[skip..].to_vec();
        let mut wk = self.work_ms[skip..].to_vec();
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (fm, wm) = (mean(&fr), mean(&wk));
        let fp99 = percentile(&mut fr, 0.99);
        let wp99 = percentile(&mut wk, 0.99);
        format!(
            "{{\n  \"backend\": \"{backend}\",\n  \"adapter\": \"{adapter}\",\n  \"surface\": [{}, {}],\n  \
             \"frames\": {},\n  \"frame_interval_mean_ms\": {fm:.4},\n  \"frame_interval_p99_ms\": {fp99:.4},\n  \
             \"fps_mean\": {:.1},\n  \"frame_work_mean_ms\": {wm:.4},\n  \"frame_work_p99_ms\": {wp99:.4},\n  \
             \"startup_in_process_ms\": {startup_ms:.2},\n  \"startup_from_exec_ms\": {},\n  \
             \"font_load_us\": {:.1},\n  \"layout_cold_us\": {:.1},\n  \"layout_warm_median_us\": {:.1},\n  \
             \"layout_warm_p99_us\": {:.1},\n  \"glyph_raster_us\": {:.1},\n  \"lines\": {},\n  \"glyphs\": {},\n  \"text_cases\": {}{extra}\n}}\n",
            surface.0,
            surface.1,
            fr.len(),
            1000.0 / fm,
            startup_exec_ms.map_or("null".into(), |v| format!("{v:.2}")),
            text.font_load_us,
            text.layout_cold_us,
            text.layout_warm_median_us,
            text.layout_warm_p99_us,
            text.raster_us,
            text.lines,
            text.glyphs,
            text.cases_json
        )
    }
}

/// Kabuk `RT_T0_NS=$(date +%s%N)` verirse süreç başlatmadan ilk kareye kadar geçen süre.
pub fn since_exec_ms() -> Option<f64> {
    let t0: u128 = std::env::var("RT_T0_NS").ok()?.parse().ok()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((now.saturating_sub(t0)) as f64 / 1e6)
}

/// Telemetri kancası (K11): olaylar `tracing` ile yayılır; `RT_TRACE=1` ise stderr'e JSON satırı.
pub fn init_tracing() {
    if std::env::var("RT_TRACE").is_ok_and(|v| v == "1") {
        let _ = tracing_subscriber::fmt().json().with_writer(std::io::stderr).try_init();
    }
}

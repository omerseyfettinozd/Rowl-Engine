//! Harf çizici karşılaştırması: swash 0.2.11 ↔ glifo 0.6.0 (vello_cpu 0.5.0 üzerinden).
//! Her glif, motorun atlasında olacağı gibi tek başına küçük bir resme çizilir (önbelleksiz "ilk çizim" maliyeti).
//! Kullanım: bench-glyph <yazı tipi klasörü> <resim klasörü | ->
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;
use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};
use vello_cpu::peniko::{Blob, FontData};
use vello_cpu::{Glyph, Pixmap, RenderContext, Resources, color::{AlphaColor, Srgb}, kurbo::Affine};

const LATIN: &str = "ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZabcçdefgğhıijklmnoöpqrsştuüvwxyzâîû0123456789.,;:!?“”‘’()«»–…";
const ARAP: &str = "ابتثجحخدذرزسشصضطظعغفقكلمنهوي؟،";
const JAPON: &str = "吾輩は猫である名前まだ無いどこ生れたか見当つぬ何も薄暗じめした所泣事憶";
const EMOJI: &str = "😀🎉🌙✨👍❤🔥😭🥰🌸🎮🏆";

/// Karesel tuval; glif taban çizgisi (cell/8, cell*0.8).
struct Cell { n: usize, px: Vec<u8> } // RGBA, önceden çarpılmamış değil: çarpılmış

fn swash_cell(cx: &mut ScaleContext, f: swash::FontRef, id: u16, size: f32, n: usize) -> Cell {
    let mut s = cx.builder(f).size(size).build();
    let img = Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline]).render(&mut s, id);
    let mut c = Cell { n, px: vec![0; n * n * 4] };
    let Some(img) = img else { return c };
    let (ox, oy) = ((n / 8) as i32 + img.placement.left, (n * 4 / 5) as i32 - img.placement.top);
    for y in 0..img.placement.height as i32 {
        for x in 0..img.placement.width as i32 {
            let (dx, dy) = (ox + x, oy + y);
            if dx < 0 || dy < 0 || dx >= n as i32 || dy >= n as i32 { continue }
            let i = (y * img.placement.width as i32 + x) as usize;
            let d = (dy as usize * n + dx as usize) * 4;
            match img.content {
                Content::Mask => c.px[d..d + 4].fill(img.data[i]),
                _ => {
                    let a = img.data[i * 4 + 3] as u16;
                    for k in 0..3 { c.px[d + k] = (img.data[i * 4 + k] as u16 * a / 255) as u8 }
                    c.px[d + 3] = a as u8;
                }
            }
        }
    }
    c
}

struct Vello { rc: RenderContext, res: Resources, pm: Pixmap, n: usize }
impl Vello {
    fn new(n: usize) -> Self {
        Vello { rc: RenderContext::new(n as u16, n as u16), res: Resources::new(), pm: Pixmap::new(n as u16, n as u16), n }
    }
    fn cell(&mut self, f: &FontData, id: u32, size: f32) -> Cell {
        self.rc.reset();
        self.rc.set_paint(AlphaColor::<Srgb>::WHITE);
        self.rc.set_transform(Affine::translate(((self.n / 8) as f64, (self.n * 4 / 5) as f64)));
        // Eksik çizilen glif hata döndürür; boş sayımı aşağıda ayrıca yapılır.
        let _ = self.rc.glyph_run(&mut self.res, f).font_size(size).hint(false).fill_glyphs([Glyph { id, x: 0.0, y: 0.0 }].into_iter());
        self.rc.flush();
        self.rc.render(&mut self.pm, &mut self.res);
        Cell { n: self.n, px: self.pm.data_as_u8_slice().to_vec() }
    }
}

fn save(path: &str, rows: &[Vec<Cell>]) {
    let n = rows[0][0].n;
    let cols = rows.iter().map(Vec::len).max().unwrap();
    let (w, h) = (cols * n, rows.len() * n);
    let mut px = [24u8, 26, 34].repeat(w * h);
    for (r, row) in rows.iter().enumerate() {
        for (k, c) in row.iter().enumerate() {
            for y in 0..n { for x in 0..n {
                let (s, d) = ((y * n + x) * 4, ((r * n + y) * w + k * n + x) * 3);
                for j in 0..3 { px[d + j] = (c.px[s + j] as u32 + px[d + j] as u32 * (255 - c.px[s + 3] as u32) / 255).min(255) as u8 }
            }}
        }
    }
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}
fn med(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut out = vec![];
    for (name, file, idx, text) in [
        ("latin", "LiberationSans-Regular.ttf", 0, LATIN), ("arapca", "NotoSansArabic-Regular.ttf", 0, ARAP),
        ("japonca", "NotoSansCJK-Regular.ttc", 0, JAPON), ("emoji_cbdt", "NotoColorEmoji.ttf", 0, EMOJI),
        ("emoji_colrv1", "HonorEmoji.ttf", 0, EMOJI),
    ] {
        let data = std::fs::read(format!("{}/{file}", a[1])).unwrap();
        let sf = swash::FontRef::from_index(&data, idx).unwrap();
        let ids: Vec<u16> = text.chars().map(|c| sf.charmap().map(c)).collect();
        assert!(ids.iter().all(|i| *i != 0), "{name}: yazı tipinde olmayan harf");
        let vf = FontData::new(Blob::new(Arc::new(data.clone())), idx as u32);
        for size in [40.0f32, 96.0] {
            let n = (size * 1.6) as usize / 4 * 4;
            let (mut ts, mut tv) = (vec![], vec![]);
            let (mut cs, mut cv) = (vec![], vec![]);
            for pass in 0..11 {
                // Her geçişte sıfırdan bağlam: önbellek ısınmasın.
                let mut cx = ScaleContext::new();
                let t = Instant::now();
                for id in &ids { black_box(swash_cell(&mut cx, sf, *id, size, n)); }
                let s = t.elapsed().as_secs_f64() * 1e6 / ids.len() as f64;
                let mut v = Vello::new(n);
                let t = Instant::now();
                for id in &ids { black_box(v.cell(&vf, *id as u32, size)); }
                let q = t.elapsed().as_secs_f64() * 1e6 / ids.len() as f64;
                if pass > 0 { ts.push(s); tv.push(q) }
            }
            let (mut cx, mut v) = (ScaleContext::new(), Vello::new(n));
            for id in &ids { cs.push(swash_cell(&mut cx, sf, *id, size, n)); cv.push(v.cell(&vf, *id as u32, size)); }
            let bos = |c: &[Cell]| c.iter().filter(|c| c.px.iter().all(|p| *p == 0)).count();
            // Ortalama alfa farkı, yalnız ikisinden biri dolu olan piksellerde.
            let (mut sum, mut cnt, mut max) = (0u64, 0u64, 0u8);
            for (x, y) in cs.iter().zip(&cv) {
                for (p, q) in x.px.chunks(4).zip(y.px.chunks(4)).filter(|(p, q)| p[3] | q[3] != 0) {
                    let d = p[3].abs_diff(q[3]); sum += d as u64; cnt += 1; max = max.max(d);
                }
            }
            out.push(format!(
                r#"{{"yazi":"{name}","px":{size},"glif":{},"swash_us":{:.1},"glifo_us":{:.1},"swash_bos":{},"glifo_bos":{},"ort_alfa_farki":{:.2},"en_buyuk":{max}}}"#,
                ids.len(), med(ts), med(tv), bos(&cs), bos(&cv), sum as f64 / cnt.max(1) as f64
            ));
            if a[2] != "-" && size == 96.0 {
                cs.truncate(12); cv.truncate(12);
                save(&format!("{}/{name}.png", a[2]), &[cs, cv]); // üst satır swash, alt satır glifo
            }
        }
    }
    println!("[\n{}\n]", out.join(",\n"));
}

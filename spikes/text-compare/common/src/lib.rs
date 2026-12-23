//! Ortak metinler, ölçüm döngüsü ve çizim. İki kütüphane de aynı glif çizicisini (swash) kullanır;
//! böylece resimlerdeki fark yalnız dizgiden gelir.
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

pub const FONT_PX: f32 = 40.0;
pub const LINE_PX: f32 = 52.0;
pub const WIDTH: f32 = 1680.0;
pub const NARROW: f32 = 620.0;

/// Kalın aralık (bayt). Zengin metin durumu için.
pub type Span = std::ops::Range<usize>;

pub struct Case {
    pub name: &'static str,
    pub text: String,
    pub bold: Vec<Span>,
    pub width: f32,
    pub iters: usize,
}

const MIXED: &str = "Işığı söndür, çğıöşü! Yaşlı adam kapıyı araladı ve fısıldadı: \
«مرحبا بالعالم، كيف حالك اليوم؟» 😀🎉 Sonra sessizlik çöktü; ağaçların arasından ılık \
bir rüzgâr esti ve gece ağır ağır ilerledi. 🌙✨";
const TR_PAR: &str = "Yağmur bütün gece dinmedi. Defne pencerenin önünde oturup sokak lambasının \
altında büyüyen su birikintisini izledi; ışık her damlada kırılıyor, sonra yeniden toparlanıyordu. \
“Gelmeyecek,” dedi kendi kendine, ama sesi inandırıcı çıkmadı.";

fn find_all(text: &str, words: &[&str]) -> Vec<Span> {
    let mut v: Vec<Span> =
        words.iter().map(|w| text.find(w).map(|i| i..i + w.len()).expect("kelime yok")).collect();
    v.sort_by_key(|r| r.start);
    v
}

pub fn cases() -> Vec<Case> {
    let c = |name, text: &str, width, iters| Case { name, text: text.into(), bold: vec![], width, iters };
    let mut v = vec![
        c("turkce", "Işığı söndür, çğıöşü! İĞÜŞÖÇ ığüşöç", WIDTH, 400),
        c("turkce_ayrik", "I\u{307}stanbul, s\u{327}ehir, g\u{306}o\u{308}lge, ru\u{308}zga\u{302}r", WIDTH, 400),
        c("arapca", "مرحبا بالعالم، كيف حالك اليوم؟ العدد 123 هنا.", WIDTH, 400),
        c("arapca_hareke", "السَّلَامُ عَلَيْكُمْ وَرَحْمَةُ اللَّهِ", WIDTH, 400),
        c("ibranice", "שלום עולם, מה שלומך היום? (דף 12)", WIDTH, 400),
        c("hintce", "नमस्ते दुनिया, क्षत्रिय श्री कृष्ण", WIDTH, 400),
        c("japonca", "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。", WIDTH, 400),
        c("emoji", "😀🎉🌙✨👍🏽👨\u{200d}👩\u{200d}👧🇹🇷❤\u{fe0f}", WIDTH, 400),
        c("karisik", MIXED, WIDTH, 400),
        c("japonca_dar", "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所で「ニャーニャー」泣いていた事だけは記憶している。", NARROW, 200),
        c("uzun_kelime", "Muvaffakiyetsizleştiricileştiriveremeyebileceklerimizdenmişsinizcesine dedi.", NARROW, 200),
    ];
    let rich = TR_PAR.to_string();
    let bold = find_all(&rich, &["Defne", "sokak lambasının", "Gelmeyecek"]);
    v.push(Case { name: "zengin", text: rich, bold, width: WIDTH, iters: 400 });
    // Konuşma geçmişi (backlog): 40 paragraf, ~12 bin karakter.
    let long: Vec<String> =
        (0..40).map(|i| if i % 5 == 4 { MIXED.to_string() } else { format!("{}. {TR_PAR}", i + 1) }).collect();
    v.push(c("gecmis", &long.join("\n"), WIDTH, 40));
    v
}

#[derive(Clone)]
pub struct G {
    pub font: usize,
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub start: usize,
    pub rtl: bool,
}

pub struct FontRefData {
    pub name: String,
    pub data: Vec<u8>,
    pub index: u32,
    pub coords: Vec<i16>,
}

#[derive(Default)]
pub struct Out {
    pub glyphs: Vec<G>,
    pub lines: Vec<(f32, f32)>, // (taban çizgisi, genişlik)
    pub fonts: Vec<FontRefData>,
}

pub enum Fonts {
    /// Motorun paketle getirdiği dosyalar: (rol, bayt).
    Bundled(Vec<(String, Vec<u8>)>),
    System,
}

pub trait Engine: Sized {
    const NAME: &'static str;
    type L;
    fn create(fonts: Fonts) -> Self;
    fn layout(&mut self, text: &str, bold: &[Span], width: f32) -> Self::L;
    fn rewrap(&mut self, l: &mut Self::L, width: f32) -> usize;
    fn out(&mut self, l: &Self::L) -> Out;
    /// Sistem yazı tipi sayısı ve genel ailelerin karşılığı.
    fn font_info(&mut self) -> String;
}

/// Dosya adı → rol. Sıra yedek sırasıdır.
const BUNDLE: [(&str, &str); 7] = [
    ("latin", "LiberationSans-Regular.ttf"),
    ("latin-bold", "LiberationSans-Bold.ttf"),
    ("arab", "NotoSansArabic-Regular.ttf"),
    ("hebr", "NotoSansHebrew-Regular.ttf"),
    ("deva", "NotoSansDevanagari-Regular.ttf"),
    ("cjk", "NotoSansCJK-Regular.ttc"),
    ("emoji", "NotoColorEmoji.ttf"),
];

fn status_kb(key: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find(|l| l.starts_with(key))
        .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0)
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 - 1.0) * p).round() as usize]
}

/// Kullanım: bench <yazı tipi klasörü | system> <resim klasörü | -> [liste]
pub fn run<E: Engine>() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, pdir) = (a[1].as_str(), a[2].as_str());
    let system = fdir == "system";
    let fonts = if system {
        Fonts::System
    } else {
        Fonts::Bundled(
            BUNDLE
                .iter()
                .map(|(r, f)| (r.to_string(), std::fs::read(format!("{fdir}/{f}")).unwrap_or_else(|e| panic!("{f}: {e}"))))
                .collect(),
        )
    };
    let cs = cases();
    let rss0 = status_kb("VmRSS:");
    let t = Instant::now();
    let mut e = E::create(fonts);
    let create_ms = t.elapsed().as_secs_f64() * 1e3;

    let karisik = cs.iter().find(|c| c.name == "karisik").unwrap();
    let t = Instant::now();
    black_box(e.layout(&karisik.text, &[], karisik.width));
    let cold_ms = t.elapsed().as_secs_f64() * 1e3;

    // İlk görülen her dilin ilk dizgisi (yazı tipi yükleme + yedek arama dahil).
    let mut rows = Vec::new();
    let mut first = BTreeMap::new();
    for c in &cs {
        let t = Instant::now();
        black_box(e.layout(&c.text, &c.bold, c.width));
        first.insert(c.name, t.elapsed().as_secs_f64() * 1e6);
    }
    for c in &cs {
        for _ in 0..c.iters / 10 {
            black_box(e.layout(&c.text, &c.bold, c.width));
        }
        let mut v: Vec<f64> = (0..c.iters)
            .map(|_| {
                let t = Instant::now();
                let l = e.layout(&c.text, &c.bold, c.width);
                let d = t.elapsed().as_secs_f64() * 1e6;
                black_box(l);
                d
            })
            .collect();
        // Aynı metni başka genişliğe yeniden kaydırma (pencere boyutu / telefon döndürme).
        let mut l = e.layout(&c.text, &c.bold, c.width);
        let mut r: Vec<f64> = (0..c.iters)
            .map(|i| {
                let w = if i % 2 == 0 { c.width * 0.6 } else { c.width };
                let t = Instant::now();
                black_box(e.rewrap(&mut l, w));
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        rows.push((c, pct(&mut v, 0.5), pct(&mut v, 0.99), pct(&mut r, 0.5)));
    }
    let rss1 = status_kb("VmRSS:");
    let hwm = status_kb("VmHWM:");

    let mut js = Vec::new();
    for (c, med, p99, rw) in &rows {
        let l = e.layout(&c.text, &c.bold, c.width);
        let o = e.out(&l);
        let notdef = o.glyphs.iter().filter(|g| g.id == 0).count();
        let rtl = o.glyphs.iter().filter(|g| g.rtl).count();
        let w = o.lines.iter().fold(0f32, |m, l| m.max(l.1));
        let ids: Vec<String> = o.glyphs.iter().map(|g| format!("[{},{},{:.2}]", g.id, g.start, g.x)).collect();
        let names: Vec<String> = o.fonts.iter().map(|f| f.name.clone()).collect();
        if pdir != "-" {
            draw(&o, c.width, &format!("{pdir}/{}-{}{}.png", c.name, E::NAME, if system { "-sistem" } else { "" }));
        }
        js.push(format!(
            "\"{}\":{{\"median_us\":{med:.2},\"p99_us\":{p99:.2},\"rewrap_us\":{rw:.2},\"first_us\":{:.1},\"glyphs\":{},\"rtl\":{rtl},\"notdef\":{notdef},\"lines\":{},\"width\":{w:.2},\"fonts\":{names:?}{}}}",
            c.name, first[c.name], o.glyphs.len(), o.lines.len(),
            if a.get(3).is_some_and(|x| x == "liste") { format!(",\"list\":[{}]", ids.join(",")) } else { String::new() }
        ));
    }
    println!(
        "{{\"engine\":\"{}\",\"mode\":\"{}\",\"create_ms\":{create_ms:.3},\"cold_ms\":{cold_ms:.3},\"rss_start_kb\":{rss0},\"rss_end_kb\":{rss1},\"hwm_kb\":{hwm},\"info\":{:?},\"cases\":{{{}}}}}",
        E::NAME, if system { "system" } else { "bundled" }, e.font_info(), js.join(",")
    );
}

fn draw(o: &Out, width: f32, path: &str) {
    use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};
    const PAD: f32 = 24.0;
    let w = (width + 2.0 * PAD) as usize;
    let last = o.lines.last().map_or(0.0, |l| l.0);
    let h = ((last + LINE_PX * 0.6 + 2.0 * PAD) as usize).min(1100);
    let mut px = [24u8, 26, 34].repeat(w * h);
    let mut cx = ScaleContext::new();
    for g in &o.glyphs {
        let f = &o.fonts[g.font];
        let Some(fr) = swash::FontRef::from_index(&f.data, f.index as usize) else { continue };
        let mut s = cx.builder(fr).size(g.size).normalized_coords(f.coords.iter().copied()).build();
        let (x, y) = (g.x + PAD, g.y + PAD);
        let Some(img) = Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline])
            .offset(swash::zeno::Vector::new(x.fract(), 0.0))
            .render(&mut s, g.id as u16)
        else {
            continue;
        };
        let p = img.placement;
        for yy in 0..p.height as i32 {
            for xx in 0..p.width as i32 {
                let (dx, dy) = (x.floor() as i32 + p.left + xx, y.round() as i32 - p.top + yy);
                if dx < 0 || dy < 0 || dx as usize >= w || dy as usize >= h {
                    continue;
                }
                let i = (yy * p.width as i32 + xx) as usize;
                let (c, a) = match img.content {
                    Content::Mask => ([235, 235, 240], img.data[i]),
                    _ => ([img.data[i * 4], img.data[i * 4 + 1], img.data[i * 4 + 2]], img.data[i * 4 + 3]),
                };
                let d = (dy as usize * w + dx as usize) * 3;
                for k in 0..3 {
                    px[d + k] = ((c[k] as u32 * a as u32 + px[d + k] as u32 * (255 - a as u32)) / 255) as u8;
                }
            }
        }
    }
    let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
}

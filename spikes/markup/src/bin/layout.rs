//! K35 layout checks on cosmic-text 0.19:
//!   - mixed spans (bold / italic / color / size / underline) + Turkish, Arabic (RTL), emoji, Japanese
//!   - ruby (furigana) placed over its base glyphs, also when the base wraps to the next line
//!   - variable interpolation is literal (a value cannot inject tags)
//!   - layout time for a typical dialogue box
//! Writes results/layout.png for a visual check.

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, UnderlineStyle, Weight};
use std::time::Instant;

struct Span {
    text: String,
    bold: bool,
    italic: bool,
    color: Option<[u8; 3]>,
    size: Option<f32>,
    underline: bool,
    ruby: Option<String>,
}

fn sp(text: &str) -> Span {
    Span { text: text.into(), bold: false, italic: false, color: None, size: None, underline: false, ruby: None }
}

/// `{name}` → value; `{{` → `{`. Values are escaped so `<` in a player name stays literal.
fn interpolate(src: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        if let Some(r) = rest.strip_prefix('{') {
            out.push('{');
            rest = r;
            continue;
        }
        match rest.find('}') {
            Some(j) => {
                let key = &rest[..j];
                match vars.iter().find(|(k, _)| *k == key) {
                    Some((_, v)) => out.push_str(&v.replace('\\', "\\\\").replace('<', "\\<")),
                    None => {
                        out.push('{');
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &rest[j + 1..];
            }
            None => {
                out.push('{');
            }
        }
    }
    out.push_str(rest);
    out
}

const BASE: f32 = 30.0;
const RUBY: f32 = 14.0;

fn layout(fs: &mut FontSystem, spans: &[Span], width: f32) -> Buffer {
    // Line height reserves room for ruby above the base line.
    let mut buf = Buffer::new(fs, Metrics::new(BASE, BASE * 1.25 + RUBY * 1.1));
    buf.set_size(Some(width), None);
    let default = Attrs::new().family(Family::SansSerif);
    let items: Vec<(&str, Attrs)> = spans
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut a = default.clone();
            if s.bold {
                a = a.weight(Weight::BOLD);
            }
            if s.italic {
                a = a.style(Style::Italic);
            }
            if let Some([r, g, b]) = s.color {
                a = a.color(Color::rgb(r, g, b));
            }
            if let Some(sz) = s.size {
                a = a.metrics(Metrics::new(sz, BASE * 1.25 + RUBY * 1.1));
            }
            if s.underline {
                a = a.underline(UnderlineStyle::Single);
            }
            if s.ruby.is_some() {
                a = a.metadata(i + 1);
            }
            (s.text.as_str(), a)
        })
        .collect();
    buf.set_rich_text(items, &default, Shaping::Advanced, None);
    buf.shape_until_scroll(fs, false);
    buf
}

/// For each ruby span: one placement per line segment of its base (x0, x1, line_top).
fn ruby_boxes(buf: &Buffer, spans: &[Span]) -> Vec<(usize, f32, f32, f32)> {
    let mut v = Vec::new();
    for run in buf.layout_runs() {
        for (i, s) in spans.iter().enumerate() {
            if s.ruby.is_none() {
                continue;
            }
            let gs: Vec<_> = run.glyphs.iter().filter(|g| g.metadata == i + 1).collect();
            if gs.is_empty() {
                continue;
            }
            let x0 = gs.iter().map(|g| g.x).fold(f32::MAX, f32::min);
            let x1 = gs.iter().map(|g| g.x + g.w).fold(f32::MIN, f32::max);
            v.push((i, x0, x1, run.line_top));
        }
    }
    v
}

struct Img {
    w: u32,
    h: u32,
    px: Vec<u8>,
}
impl Img {
    fn blend(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let a = c.a() as f32 / 255.0;
        for (k, ch) in [c.r(), c.g(), c.b()].into_iter().enumerate() {
            self.px[i + k] = (self.px[i + k] as f32 * (1.0 - a) + ch as f32 * a) as u8;
        }
    }
}

fn draw(fs: &mut FontSystem, cache: &mut SwashCache, buf: &mut Buffer, img: &mut Img, ox: i32, oy: i32) {
    buf.draw(fs, cache, Color::rgb(235, 235, 240), |x, y, w, h, c| {
        for dy in 0..h as i32 {
            for dx in 0..w as i32 {
                img.blend(ox + x + dx, oy + y + dy, c);
            }
        }
    });
}

fn render(fs: &mut FontSystem, cache: &mut SwashCache, spans: &[Span], width: f32, img: &mut Img, oy: i32) -> (usize, usize) {
    let mut buf = layout(fs, spans, width);
    let boxes = ruby_boxes(&buf, spans);
    draw(fs, cache, &mut buf, img, 20, oy);
    // Ruby: lay out the annotation, split it proportionally over the base's line segments.
    let mut segments = 0;
    let mut by_span: std::collections::BTreeMap<usize, Vec<(f32, f32, f32)>> = Default::default();
    for (i, x0, x1, top) in boxes {
        by_span.entry(i).or_default().push((x0, x1, top));
    }
    for (i, segs) in &by_span {
        let reading = spans[*i].ruby.as_deref().unwrap();
        let chars: Vec<char> = reading.chars().collect();
        let total: f32 = segs.iter().map(|s| s.1 - s.0).sum();
        let mut used = 0usize;
        for (k, (x0, x1, top)) in segs.iter().enumerate() {
            let take = if k + 1 == segs.len() { chars.len() - used } else { ((x1 - x0) / total * chars.len() as f32).round() as usize };
            let part: String = chars[used..used + take].iter().collect();
            used += take;
            let mut rb = Buffer::new(fs, Metrics::new(RUBY, RUBY * 1.2));
            rb.set_size(None, None);
            rb.set_text(&part, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
            rb.shape_until_scroll(fs, false);
            let rw = rb.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
            let rx = x0 + (x1 - x0 - rw) / 2.0;
            draw(fs, cache, &mut rb, img, 20 + rx.round() as i32, oy + *top as i32 + 2);
            segments += 1;
        }
    }
    (by_span.len(), segments)
}

fn main() {
    let mut fs = FontSystem::new();
    // Android: fontdb does not scan /system/fonts; load it and name Roboto as sans-serif.
    #[cfg(target_os = "android")]
    {
        let db = fs.db_mut();
        db.load_fonts_dir("/system/fonts");
        db.set_sans_serif_family("Roboto");
    }
    let mut cache = SwashCache::new();
    let name = interpolate("{player}", &[("player", "Ay<b>şe</b>")]);
    println!("LAYOUT_INTERPOLATE {:?}", name);
    let mut line1 = vec![
        sp(&interpolate("{player}: ", &[("player", "Ayşe")])),
        Span { bold: true, ..sp("Merhaba!") },
        sp(" "),
        Span { color: Some([255, 140, 0]), ..sp("Turuncu") },
        sp(" "),
        Span { italic: true, ..sp("eğik") },
        sp(" "),
        Span { underline: true, ..sp("altı çizili") },
        sp(" "),
        Span { size: Some(40.0), ..sp("BÜYÜK") },
        sp(" مرحبا بك 👍🏽 👨‍👩‍👧 "),
        Span { ruby: Some("にほん".into()), ..sp("日本") },
        sp("の"),
        Span { ruby: Some("なつやすみ".into()), ..sp("夏休み") },
        sp("。"),
    ];
    // Same text in a narrow box so the second ruby base wraps across lines.
    let narrow = vec![
        sp("ああああああああ"),
        Span { ruby: Some("ながいなまえのばしょ".into()), ..sp("長名前場所") },
        sp("です。"),
    ];
    let mut img = Img { w: 900, h: 420, px: vec![0; 900 * 420 * 4] };
    for p in img.px.chunks_mut(4) {
        p.copy_from_slice(&[24, 26, 34, 255]);
    }
    let (r1, s1) = render(&mut fs, &mut cache, &line1, 860.0, &mut img, 10);
    let (r2, s2) = render(&mut fs, &mut cache, &narrow, 230.0, &mut img, 230);
    // Timing: typical dialogue box (3 lines), warm cache.
    line1.truncate(10);
    let mut t = Vec::new();
    for _ in 0..200 {
        let a = Instant::now();
        let b = layout(&mut fs, &line1, 860.0);
        std::hint::black_box(b.layout_runs().count());
        t.push(a.elapsed().as_secs_f64() * 1e6);
    }
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let path = "results/layout.png";
    std::fs::create_dir_all("results").unwrap();
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), img.w, img.h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&img.px).unwrap();
    println!(
        "LAYOUT {}",
        serde_json::json!({"ruby_spans_wide": r1, "ruby_segments_wide": s1, "ruby_spans_narrow": r2, "ruby_segments_narrow": s2,
            "layout_p50_us": t[100].round(), "layout_p99_us": t[198].round(), "png": path})
    );
}

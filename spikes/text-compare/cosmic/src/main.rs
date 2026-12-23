use common::*;
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, Wrap, fontdb};

struct Cosmic {
    fs: FontSystem,
    system: bool,
}

impl Engine for Cosmic {
    const NAME: &'static str = "cosmic";
    type L = Buffer;

    fn create(fonts: Fonts) -> Self {
        let mut db = fontdb::Database::new();
        let system = matches!(fonts, Fonts::System);
        match fonts {
            Fonts::Bundled(v) => v.into_iter().for_each(|(_, d)| db.load_font_data(d)),
            // fontdb Android klasörünü bilmiyor (cosmic-text #243); elle verilir.
            Fonts::System if cfg!(target_os = "android") => db.load_fonts_dir("/system/fonts"),
            Fonts::System => db.load_system_fonts(),
        }
        if system && std::env::var_os("AYARLI").is_some() {
            db.set_sans_serif_family("Roboto"); // Android'de varsayılan "Open Sans" yok.
        }
        Cosmic { fs: FontSystem::new_with_locale_and_db("tr-TR".into(), db), system }
    }

    fn layout(&mut self, text: &str, bold: &[Span], width: f32) -> Buffer {
        let base = Attrs::new().family(if self.system { Family::SansSerif } else { Family::Name("Liberation Sans") });
        let mut b = Buffer::new_empty(Metrics::new(FONT_PX, LINE_PX));
        b.set_wrap(Wrap::WordOrGlyph);
        b.set_size(Some(width), None);
        if bold.is_empty() {
            b.set_text(text, &base, Shaping::Advanced, None);
        } else {
            let mut spans = Vec::new();
            let mut at = 0;
            for r in bold {
                spans.push((&text[at..r.start], base.clone()));
                spans.push((&text[r.clone()], base.clone().weight(Weight::BOLD)));
                at = r.end;
            }
            spans.push((&text[at..], base.clone()));
            b.set_rich_text(spans, &base, Shaping::Advanced, None);
        }
        b.shape_until_scroll(&mut self.fs, false);
        b
    }

    fn rewrap(&mut self, l: &mut Buffer, width: f32) -> usize {
        l.set_size(Some(width), None);
        l.shape_until_scroll(&mut self.fs, false);
        l.lines.len()
    }

    fn out(&mut self, l: &Buffer) -> Out {
        let mut o = Out::default();
        let mut ids = Vec::new();
        // Satır başlarının metindeki bayt konumu.
        let mut starts = vec![0];
        for line in &l.lines {
            starts.push(starts.last().unwrap() + line.text().len() + 1);
        }
        for run in l.layout_runs() {
            o.lines.push((run.line_y, run.line_w));
            for g in run.glyphs {
                let key = (g.font_id, g.font_weight);
                let font = ids.iter().position(|k| *k == key).unwrap_or_else(|| {
                    ids.push(key);
                    let (name, index) =
                        self.fs.db().face(g.font_id).map(|f| (f.families[0].0.clone(), f.index)).unwrap();
                    let data = self.fs.get_font(g.font_id, g.font_weight).unwrap().data().to_vec();
                    o.fonts.push(FontRefData { name: format!("{name} {}", g.font_weight.0), data, index, coords: vec![] });
                    ids.len() - 1
                });
                o.glyphs.push(G {
                    font,
                    id: g.glyph_id as u32,
                    x: g.x + g.font_size * g.x_offset,
                    y: run.line_y + g.y - g.font_size * g.y_offset,
                    size: g.font_size,
                    start: starts[run.line_i] + g.start,
                    rtl: g.level.is_rtl(),
                });
            }
        }
        o
    }

    fn font_info(&mut self) -> String {
        let db = self.fs.db();
        let q = |f| {
            db.query(&fontdb::Query { families: &[f], ..Default::default() })
                .and_then(|i| db.face(i))
                .map_or("YOK".into(), |f| f.families[0].0.clone())
        };
        format!("{} yüz; sans={} serif={} mono={}", db.len(), q(Family::SansSerif), q(Family::Serif), q(Family::Monospace))
    }
}

fn main() {
    run::<Cosmic>();
}

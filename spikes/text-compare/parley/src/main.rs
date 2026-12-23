use common::*;
use parley::fontique::{Blob, Collection, CollectionOptions, FallbackKey, Script, SourceCache};
use parley::{
    FontContext, FontFamily, FontFamilyName, FontWeight, GenericFamily, Layout, LayoutContext, LineHeight, OverflowWrap,
    PositionedLayoutItem, StyleProperty,
};
use std::sync::Arc;

struct Parley {
    fcx: FontContext,
    lcx: LayoutContext<()>,
    system: bool,
}

impl Engine for Parley {
    const NAME: &'static str = "parley";
    type L = Layout<()>;

    fn create(fonts: Fonts) -> Self {
        let system = matches!(fonts, Fonts::System);
        let mut collection = Collection::new(CollectionOptions { shared: false, system_fonts: system });
        if let Fonts::Bundled(v) = fonts {
            for (role, data) in v {
                let mut ids: Vec<_> =
                    collection.register_fonts(Blob::new(Arc::new(data)), None).into_iter().map(|(id, _)| id).collect();
                if role == "cjk" {
                    // .ttc içindeki ailelerin sırası her koşuda değişiyor; aile adıyla seçilmezse sonuç belirsiz.
                    ids = vec![collection.family_id("Noto Sans CJK JP").unwrap()];
                }
                // parley yedek yazı tipini kendisi aramaz; hangi yazıya hangi tipin bakacağı verilir.
                let scripts: &[&[u8; 4]] = match role.as_str() {
                    "arab" => &[b"Arab"],
                    "hebr" => &[b"Hebr"],
                    "deva" => &[b"Deva"],
                    "cjk" => &[b"Hani", b"Hira", b"Kana"],
                    _ => &[],
                };
                for s in scripts {
                    collection.append_fallbacks(FallbackKey::from(Script::from_bytes(**s)), ids.iter().copied());
                }
                if role == "emoji" {
                    collection.append_generic_families(GenericFamily::Emoji, ids.iter().copied());
                }
            }
        }
        // "ayarlı" sistem kipi: eksik yedekleri motor kendisi tamamlar.
        if system && std::env::var_os("AYARLI").is_some() {
            let cjk = collection.family_id("Noto Sans CJK JP");
            for s in [b"Hani", b"Hira", b"Kana"] {
                collection.set_fallbacks(FallbackKey::from(Script::from_bytes(*s)), cjk.into_iter());
            }
            let flags = collection.family_id("Noto Color Emoji Flags");
            collection.append_generic_families(GenericFamily::Emoji, flags.into_iter());
        }
        Parley { fcx: FontContext { collection, source_cache: SourceCache::default() }, lcx: LayoutContext::new(), system }
    }

    fn layout(&mut self, text: &str, bold: &[Span], width: f32) -> Layout<()> {
        let mut b = self.lcx.ranged_builder(&mut self.fcx, text, 1.0, true);
        b.push_default(FontFamily::Single(if self.system {
            FontFamilyName::Generic(GenericFamily::SansSerif)
        } else {
            FontFamilyName::Named("Liberation Sans".into())
        }));
        b.push_default(StyleProperty::FontSize(FONT_PX));
        b.push_default(LineHeight::Absolute(LINE_PX));
        b.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        for r in bold {
            b.push(StyleProperty::FontWeight(FontWeight::BOLD), r.clone());
        }
        let mut l = b.build(text);
        l.break_all_lines(Some(width));
        l
    }

    fn rewrap(&mut self, l: &mut Layout<()>, width: f32) -> usize {
        l.break_all_lines(Some(width));
        l.len()
    }

    fn out(&mut self, l: &Layout<()>) -> Out {
        let mut o = Out::default();
        let mut ids = Vec::new();
        for line in l.lines() {
            let m = line.metrics();
            o.lines.push((m.baseline, m.advance));
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(gr) = item else { continue };
                let run = gr.run();
                let f = run.font();
                let coords: Vec<i16> = run.normalized_coords().iter().map(|c| c.to_bits()).collect();
                let key = (f.data.id(), f.index, coords.clone());
                let font = ids.iter().position(|k| *k == key).unwrap_or_else(|| {
                    ids.push(key);
                    let name = swash::FontRef::from_index(f.data.as_ref(), f.index as usize)
                        .and_then(|r| {
                            r.localized_strings().find_by_id(swash::StringId::Family, None).map(|s| s.to_string())
                        })
                        .unwrap_or_default();
                    o.fonts.push(FontRefData { name, data: f.data.as_ref().to_vec(), index: f.index, coords });
                    ids.len() - 1
                });
                for g in gr.positioned_glyphs() {
                    o.glyphs.push(G {
                        font,
                        id: g.id,
                        x: g.x,
                        y: g.y,
                        size: run.font_size(),
                        start: run.text_range().start,
                        rtl: run.is_rtl(),
                    });
                }
            }
        }
        o
    }

    fn font_info(&mut self) -> String {
        let c = &mut self.fcx.collection;
        let mut q = |g| {
            let id = c.generic_families(g).next();
            id.and_then(|i| c.family_name(i).map(str::to_string)).unwrap_or("YOK".into())
        };
        let (s, r, m, e) =
            (q(GenericFamily::SansSerif), q(GenericFamily::Serif), q(GenericFamily::Monospace), q(GenericFamily::Emoji));
        format!("{} aile; sans={s} serif={r} mono={m} emoji={e}", c.family_ids().count())
    }
}

fn main() {
    run::<Parley>();
}

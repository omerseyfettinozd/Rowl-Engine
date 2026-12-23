//! Texts are laid out with the fonts of the engine and drawn as pictures of letters.
#![deny(unsafe_code)]

use rowl_frame::{ImagePart, Quad, Rect};
use rowl_text::{Align, BadFont, DEFAULT_FONT, Look, Markup, Show, TextBlock, Typesetter};

const TURKISH: &str =
    "ABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZ abcçdefgğhıijklmnoöprsştuüvyz âîû 0123456789 .,;:!?“”‘’…–—«»₺";
const ARABIC: &str = "مرحبا بك في إسطنبول، كيف حالك؟ لا بأس";

fn block(text: &str, look: &Look, width: f32) -> TextBlock {
    Typesetter::new(0).lay_out(&Markup::new(text), look, width)
}

fn all(block: &TextBlock) -> Show {
    Show {
        at: [0.0; 2],
        scale: 1.0,
        letters: block.count(),
        time: 0.0,
        opacity: 1.0,
    }
}

fn draw(text: &str, look: &Look) -> (TextBlock, Vec<Quad>, Vec<ImagePart>) {
    let mut setter = Typesetter::new(7);
    let block = setter.lay_out(&Markup::new(text), look, 1000.0);
    let mut quads = Vec::new();
    setter.draw(&block, all(&block), &mut quads);
    (block, quads, setter.new_parts())
}

fn left(quad: &Quad) -> f32 {
    quad.rect.x
}

#[test]
fn turkish_and_arabic_lack_no_letter() {
    for text in [TURKISH, ARABIC, "Привет Γειά שלום"] {
        let block = block(text, &Look::default(), 500.0);
        assert!(block.missing.is_empty(), "{text}: {:?}", block.missing);
    }
    assert_eq!(block("a猫b猫", &Look::default(), 500.0).missing, ['猫']);
}

#[test]
fn lines_break_and_align() {
    let look = |align| Look {
        align,
        size: 20.0,
        line_height: 1.5,
        ..Look::default()
    };
    let one = block("aaa bbb", &look(Align::Left), 1000.0);
    assert_eq!(one.size[1], 30.0);
    let two = block("aaa bbb", &look(Align::Left), one.size[0] - 1.0);
    assert_eq!(two.size[1], 60.0);
    assert!(two.size[0] < one.size[0]);
    // A word that fits nowhere is broken as well.
    assert!(block("aaaaaaaaaa", &look(Align::Left), 30.0).size[1] >= 120.0);
    let first = |text: &str, align| {
        let (block, quads, _) = draw(text, &look(align));
        let first = quads.iter().map(left).fold(f32::MAX, f32::min);
        (first, block.size[0])
    };
    let (at, wide) = first("abc", Align::Left);
    assert!(at.abs() < 3.0);
    for (text, align, expected) in [
        ("abc", Align::Start, 0.0),
        ("abc", Align::Center, (1000.0 - wide) / 2.0),
        ("abc", Align::Right, 1000.0 - wide),
        ("abc", Align::Justify, 0.0),
    ] {
        let at = first(text, align).0;
        assert!((at - expected).abs() < 3.0, "{align:?}: {at}");
    }
    let (at, wide) = first(ARABIC, Align::Start);
    assert!((at - (1000.0 - wide)).abs() < 3.0, "{at} {wide}");
}

#[test]
fn letters_appear_one_by_one() {
    let markup = "ab<pause=1>c<speed=2>de</speed>f<pause=3>";
    let block = block(markup, &Look::default(), 500.0);
    assert_eq!(block.count(), 6);
    // At 10 a second: a 0, b 0.1, c 1.2, d 1.3, e 1.35, f 1.4 and the end 1.5 + 3.
    for (time, count) in [
        (0.0, 1),
        (0.05, 1),
        (0.11, 2),
        (1.1, 2),
        (1.21, 3),
        (1.31, 4),
        (1.36, 5),
        (1.41, 6),
        (99.0, 6),
    ] {
        assert_eq!(block.shown_after(time, 10.0), count, "{time}");
    }
    let next = [0, 1, 2, 5].map(|shown| block.next_after(shown, 10.0).unwrap());
    assert!(
        next.iter()
            .zip([0.0, 0.1, 1.2, 1.4])
            .all(|(a, b)| (a - b).abs() < 1e-4)
    );
    assert_eq!(block.next_after(6, 10.0), None);
    assert!((block.seconds(10.0) - 4.5).abs() < 1e-4);
    assert_eq!((block.shown_after(0.0, 0.0), block.seconds(0.0)), (6, 0.0));
}

#[test]
fn arabic_appears_from_the_right() {
    let mut setter = Typesetter::new(0);
    let block = setter.lay_out(&Markup::new("مرحبا"), &Look::default(), 500.0);
    assert_eq!(block.count(), 5);
    let mut last = f32::MAX;
    for letters in 1..=5 {
        let mut quads = Vec::new();
        setter.draw(
            &block,
            Show {
                letters,
                ..all(&block)
            },
            &mut quads,
        );
        let first = quads.iter().map(left).fold(f32::MAX, f32::min);
        assert!(first < last, "{letters}: {first} after {last}");
        last = first;
    }
}

#[test]
fn letters_that_belong_together_appear_together() {
    assert_eq!(block("e\u{301}x", &Look::default(), 500.0).count(), 2);
    // Lam and alef are one glyph, but two letters for the time they take.
    let lam_alef = block("لا", &Look::default(), 500.0);
    assert_eq!(lam_alef.count(), 2);
}

#[test]
fn styles_change_what_is_drawn() {
    let white = Look::default();
    let (_, plain, _) = draw("o", &white);
    let (_, bold, parts) = draw("<b>o</b>", &white);
    let (_, italic, _) = draw("<i>o</i>", &white);
    let (_, large, _) = draw("<size=64>o</size>", &white);
    let [plain, bold, italic, large] = [plain, bold, italic, large].map(|quads| {
        assert_eq!(quads.len(), 1);
        quads[0].rect
    });
    assert!(bold.w > plain.w || bold.h > plain.h, "{bold:?} {plain:?}");
    assert!(italic.w > plain.w, "{italic:?} {plain:?}");
    assert!((large.w - 2.0 - (plain.w - 2.0) * 2.0).abs() <= 3.0);
    assert_eq!((parts.len(), parts[0].image.0), (1, 7));
    let look = Look {
        color: [0.0, 1.0, 0.0, 0.5],
        ..Look::default()
    };
    let (block, quads, _) = draw("a<color=red>b</color><u>c d</u>", &look);
    let colors: Vec<_> = quads.iter().map(|quad| quad.color).collect();
    let green = [0.0, 1.0, 0.0, 0.5];
    // Three pieces of the line come first, then four letters without the space.
    let expected = [
        green,
        green,
        green,
        green,
        [1.0, 0.0, 0.0, 1.0],
        green,
        green,
    ];
    assert_eq!(colors, expected);
    let line: Vec<Rect> = quads[..3].iter().map(|quad| quad.rect).collect();
    assert_eq!(line[0].x + line[0].w, line[1].x);
    assert_eq!(line[1].x + line[1].w, line[2].x);
    assert!(line[0].y > 20.0 && line[0].h >= 1.0);
    assert!(!block.moves());
}

#[test]
fn a_letter_is_drawn_once_for_each_size() {
    let mut setter = Typesetter::new(0);
    let block = setter.lay_out(&Markup::new("aa"), &Look::default(), 500.0);
    let mut quads = Vec::new();
    let mut draw = |scale, at| {
        setter.begin();
        quads.clear();
        setter.draw(
            &block,
            Show {
                scale,
                at,
                ..all(&block)
            },
            &mut quads,
        );
        (setter.new_parts().len(), quads[0].rect)
    };
    let (new, small) = draw(1.0, [0.0; 2]);
    assert!((1..=2).contains(&new));
    assert_eq!(draw(1.0, [0.0; 2]).0, 0);
    // Whole pixels away nothing has to be drawn; the letter only moves.
    let (new, moved) = draw(1.0, [10.0, 5.0]);
    assert_eq!((new, moved.x - small.x, moved.y - small.y), (0, 10.0, 5.0));
    let (new, sharp) = draw(2.0, [0.0; 2]);
    assert!(new > 0);
    // Larger on the screen, but of the same size in the picture.
    assert!((sharp.w - small.w).abs() <= 1.5, "{sharp:?} {small:?}");
    setter.forget();
    quads.clear();
    setter.draw(&block, all(&block), &mut quads);
    assert!(!setter.new_parts().is_empty());
}

#[test]
fn huge_letters_are_scaled_up() {
    let look = |size| Look {
        size,
        ..Look::default()
    };
    let (_, small, _) = draw("H", &look(256.0));
    let (_, huge, parts) = draw("H", &look(1024.0));
    let (small, huge) = (small[0].rect, huge[0].rect);
    assert!((huge.w - small.w * 4.0).abs() < 0.1 && (huge.h - small.h * 4.0).abs() < 0.1);
    assert!((huge.y + huge.h - (small.y + small.h) * 4.0).abs() < 8.0);
    assert!(parts[0].size[1] < 256);
}

#[test]
fn many_letters_fill_pages_and_are_forgotten() {
    let mut setter = Typesetter::new(0);
    let text: String = ('A'..='Z').chain('a'..='z').collect();
    let mut pages = 0;
    let mut quads = Vec::new();
    for size in 0..40 {
        let look = Look {
            size: 100.0 + size as f32,
            ..Look::default()
        };
        setter.begin();
        let block = setter.lay_out(&Markup::new(&text), &look, 1000.0);
        quads.clear();
        setter.draw(&block, all(&block), &mut quads);
        for part in setter.new_parts() {
            let [x, y] = [0, 1].map(|axis| part.at[axis] + part.size[axis]);
            assert!(x <= part.image_size[0] && y <= part.image_size[1]);
            assert_eq!(part.rgba.len() as u32, part.size[0] * part.size[1] * 4);
            pages = pages.max(part.image.0 + 1);
        }
        assert_eq!(quads.len(), 52);
    }
    assert!((5..=6).contains(&pages), "{pages}");
}

#[test]
fn a_picture_that_needs_many_pages_is_drawn_once() {
    let mut setter = Typesetter::new(0);
    let text: String = ('A'..='Z').chain('a'..='z').collect();
    let block = |setter: &mut Typesetter, size| {
        let look = Look {
            size,
            ..Look::default()
        };
        setter.lay_out(&Markup::new(&text), &look, 9000.0)
    };
    let blocks: Vec<_> = (0..12)
        .map(|size| block(&mut setter, 200.0 + size as f32))
        .collect();
    let new: Vec<_> = (0..4)
        .map(|_| {
            setter.begin();
            for block in &blocks {
                setter.draw(block, all(block), &mut Vec::new());
            }
            setter.new_parts().len()
        })
        .collect();
    assert_eq!(new[0], 52 * 12);
    assert_eq!(new[2..], [0, 0], "{new:?}");
}

#[test]
fn letters_of_any_size_can_be_drawn() {
    let mut setter = Typesetter::new(0);
    let look = Look {
        size: 300.0,
        ..Look::default()
    };
    let wide = setter.lay_out(&Markup::new("<b><i>W@</i></b>\u{fdfd}"), &look, 9000.0);
    for scale in [1e-30, 1e-3, 0.002, 0.01, 0.1, 1.0, 40.0] {
        setter.begin();
        let show = Show {
            scale,
            ..all(&wide)
        };
        setter.draw(&wide, show, &mut Vec::new());
        for part in setter.new_parts() {
            assert!([0, 1].map(|axis| part.at[axis] + part.size[axis]) <= part.image_size);
        }
    }
}

#[test]
fn some_letters_move() {
    let mut setter = Typesetter::new(0);
    let markup = Markup::new("a<shake intensity=3>b</shake><wave speed=1 amplitude=4>c</wave>");
    let block = setter.lay_out(&markup, &Look::default(), 500.0);
    assert!(block.moves());
    let mut at = |time| {
        let mut quads = Vec::new();
        setter.draw(
            &block,
            Show {
                time,
                ..all(&block)
            },
            &mut quads,
        );
        [0, 1, 2].map(|index: usize| [quads[index].rect.x, quads[index].rect.y])
    };
    let (still, mut low, mut high) = (at(0.0), f32::MAX, f32::MIN);
    let mut places = Vec::new();
    for step in 0..40 {
        let [a, b, c] = at(step as f32 / 40.0);
        assert_eq!(a, still[0]);
        assert!((b[0] - still[1][0]).abs() <= 7.0 && (b[1] - still[1][1]).abs() <= 7.0);
        places.push(b);
        assert_eq!(c[0], still[2][0]);
        (low, high) = (low.min(c[1]), high.max(c[1]));
    }
    assert!((7.0..=9.0).contains(&(high - low)), "{low} {high}");
    places.dedup();
    assert!((15..=20).contains(&places.len()), "{}", places.len());
}

#[test]
fn links_are_found() {
    let block = block("ab <link=city>city</link> cd", &Look::default(), 500.0);
    let y = block.size[1] / 2.0;
    let mut found = Vec::new();
    for x in 0..block.size[0] as u32 {
        let link = block.link_at([x as f32, y]);
        if found.last() != Some(&link) {
            found.push(link);
        }
    }
    assert_eq!(found, [None, Some("city"), None]);
    assert_eq!(block.link_at([block.size[0] / 2.0, -1.0]), None);
    // Below a reading it moves down with its letters.
    let low = Markup::new("<ruby=x>a</ruby> <link=city>HHH</link>");
    let mut setter = Typesetter::new(0);
    let low = setter.lay_out(&low, &Look::default(), 500.0);
    let mut quads = Vec::new();
    setter.draw(&low, all(&low), &mut quads);
    let letter = quads
        .iter()
        .map(|quad| quad.rect)
        .max_by(|a, b| a.x.total_cmp(&b.x));
    let letter = letter.unwrap();
    for y in [letter.y + 1.0, letter.y + letter.h - 1.0] {
        assert_eq!(low.link_at([letter.x + 2.0, y]), Some("city"));
    }
}

#[test]
fn readings_may_have_marks_and_unknown_letters() {
    let lost = block("<ruby=か>字</ruby>", &Look::default(), 500.0);
    assert_eq!(lost.missing, ['か', '字']);
    // Marks above and below keep their distance from their letter, and none is lost.
    let heights = |text: &str| {
        let mut setter = Typesetter::new(0);
        let look = Look {
            size: 48.0,
            ..Look::default()
        };
        let block = setter.lay_out(&Markup::new(text), &look, 500.0);
        let mut quads = Vec::new();
        setter.draw(&block, all(&block), &mut quads);
        let tops: Vec<f32> = quads.iter().map(|quad| quad.rect.y).collect();
        tops
    };
    let [fatha, kasra] = ["بَ", "بِ"].map(heights);
    // The dot of the letter is below it.
    let [dot, bowl] = heights("ب")[..] else {
        panic!("a letter and its dot");
    };
    let least = |tops: &[f32]| tops.iter().copied().fold(f32::MAX, f32::min);
    let most = |tops: &[f32]| tops.iter().copied().fold(f32::MIN, f32::max);
    assert!(least(&fatha) < bowl - 4.0, "{fatha:?} {bowl}");
    assert!(most(&kasra) > dot + 4.0, "{kasra:?} {dot}");
    let plain = heights("<size=24>بَبِ</size>");
    let above = heights("<ruby=بَبِ>HHHHHH</ruby>");
    let above = &above[6..];
    assert_eq!(above.len(), plain.len());
    for (a, b) in above.iter().zip(&plain) {
        assert!(
            ((a - above[0]) - (b - plain[0])).abs() <= 1.5,
            "{above:?} {plain:?}"
        );
    }
}

/// Left and right end of each kind of letter: those of the base, and those above it.
fn ruby(text: &str, width: f32) -> (TextBlock, Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let mut setter = Typesetter::new(0);
    let block = setter.lay_out(&Markup::new(text), &Look::default(), width);
    let mut quads = Vec::new();
    setter.draw(&block, all(&block), &mut quads);
    let edge = |quad: &Quad| {
        [
            quad.rect.x + 1.0,
            quad.rect.x + quad.rect.w - 1.0,
            quad.rect.y,
        ]
    };
    let reading = |quad: &&Quad| quad.color[0] == 0.0;
    let (above, below): (Vec<_>, Vec<_>) = quads.iter().partition(reading);
    let edges = |quads: Vec<&Quad>| quads.into_iter().map(edge).collect();
    (block, edges(below), edges(above))
}

#[test]
fn readings_stand_in_the_middle_above_their_base() {
    let plain = block("HHHH", &Look::default(), 500.0);
    // Base letters are white; the reading is told by its color.
    let markup = "<ruby=xx><color=blue>HHHH</color></ruby>";
    let mut setter = Typesetter::new(0);
    let block = setter.lay_out(&Markup::new(markup), &Look::default(), 500.0);
    assert!(block.size[1] > plain.size[1] + 10.0);
    assert_eq!((block.size[0], block.count()), (plain.size[0], 4));
    let mut quads = Vec::new();
    setter.draw(&block, all(&block), &mut quads);
    assert_eq!(quads.len(), 6);
    let (base, reading) = quads.split_at(4);
    let middle = |quads: &[Quad]| {
        let last = quads.last().unwrap().rect;
        (quads[0].rect.x + last.x + last.w) / 2.0
    };
    assert!((middle(base) - middle(reading)).abs() < 1.5);
    let bottom = |quad: &Quad| quad.rect.y + quad.rect.h - 1.0;
    assert!(bottom(&reading[0]) <= base[0].rect.y + 1.0);
    assert!(reading[0].rect.y >= 0.0);
    assert!(reading.iter().all(|quad| quad.color == base[0].color));
    // It is there with the first letter of its base.
    quads.clear();
    setter.draw(
        &block,
        Show {
            letters: 1,
            ..all(&block)
        },
        &mut quads,
    );
    assert_eq!(quads.len(), 3);
}

#[test]
fn a_wide_reading_spreads_its_base() {
    let text = "a<ruby=wwwwwwww><color=black>ii</color></ruby>b";
    let (block, _, black) = ruby(text, 500.0);
    assert_eq!(black.len(), 10);
    let (base, reading) = black.split_at(2);
    let (_, white, _) = ruby(text, 500.0);
    let (from, to) = (reading[0][0], reading[7][1]);
    // It touches neither neighbour, and its base stands evenly below it.
    assert!(
        white[0][1] <= from + 1.0 && to <= white[1][0] + 1.0,
        "{white:?} {from} {to}"
    );
    let (before, after) = (base[0][0] - from, to - base[1][1]);
    assert!((before - after).abs() < 3.0, "{before} {after}");
    let narrow = ruby("a<ruby=w><color=black>ii</color></ruby>b", 500.0).0;
    assert!(block.size[0] > narrow.size[0] + 50.0);
}

#[test]
fn a_reading_is_shared_out_over_lines() {
    let base = "H".repeat(20);
    let reading = "x".repeat(20);
    let text = format!("<ruby={reading}><color=black>{base}</color></ruby>");
    let (block, _, black) = ruby(&text, 240.0);
    assert!(block.size[1] > 100.0);
    assert_eq!(black.len(), 40);
    let mut lines: Vec<f32> = black[20..].iter().map(|edge| edge[2]).collect();
    lines.dedup();
    assert!(lines.len() >= 2, "{lines:?}");
    assert!(
        black[20..]
            .iter()
            .all(|edge| edge[0] > -5.0 && edge[1] < 245.0)
    );
}

#[test]
fn projects_bring_and_name_fonts() {
    let mut setter = Typesetter::new(0);
    assert_eq!(setter.add_font(b"no font".to_vec()), Err(BadFont));
    let file = include_bytes!("../fonts/NotoSansArabic-Bold.ttf");
    let families = setter.add_font(file.to_vec()).unwrap();
    assert_eq!(families, ["Noto Sans Arabic"]);
    setter.name_font("title", "Noto Sans Arabic");
    let look = Look::default();
    let mut width = |text: &str| setter.lay_out(&Markup::new(text), &look, 900.0).size[0];
    let default = width("12345");
    assert_ne!(width("<font=title>12345</font>"), default);
    assert_eq!(
        width("<font=Noto Sans Arabic>12345</font>"),
        width("<font=title>12345</font>")
    );
    assert_eq!(width("<font=nothing>12345</font>"), default);
    assert_eq!(look.font, DEFAULT_FONT);
}

#[test]
fn nothing_is_drawn_of_nothing() {
    let mut setter = Typesetter::new(0);
    let empty = setter.lay_out(&Markup::new(""), &Look::default(), 100.0);
    assert_eq!(
        (empty.count(), empty.seconds(10.0), empty.moves()),
        (0, 0.0, false)
    );
    let some = setter.lay_out(&Markup::new("a b"), &Look::default(), 100.0);
    let mut quads = Vec::new();
    for show in [
        Show {
            letters: 0,
            ..all(&some)
        },
        Show {
            opacity: 0.0,
            ..all(&some)
        },
        Show {
            scale: 0.0,
            ..all(&some)
        },
        Show {
            scale: f32::NAN,
            ..all(&some)
        },
    ] {
        setter.draw(&some, show, &mut quads);
    }
    assert_eq!(quads, []);
    setter.draw(
        &some,
        Show {
            opacity: 0.5,
            ..all(&some)
        },
        &mut quads,
    );
    assert_eq!((quads.len(), quads[0].color), (2, [1.0, 1.0, 1.0, 0.5]));
}

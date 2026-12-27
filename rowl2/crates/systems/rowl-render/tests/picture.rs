//! Real pictures from the graphics card, looked at pixel by pixel.
#![deny(unsafe_code)]

use rowl_frame::{Blend, DrawList, Filter, ImagePart, Quad, Rect, TextureId, Transform};
use rowl_render::{Gpu, Images, Painted, Painter, Picture, RenderError};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

struct Bench {
    gpu: Gpu,
    painter: Painter,
    filter: Option<(Filter, usize)>,
}

fn bench() -> Bench {
    let gpu = pollster::block_on(Gpu::without_window()).unwrap();
    let painter = Painter::new(&gpu).unwrap();
    Bench {
        gpu,
        painter,
        filter: None,
    }
}

impl Bench {
    /// Draws on a picture project of 100x50 and gives a way to look at the pixels.
    fn draw(
        &mut self,
        size: [u32; 2],
        quads: Vec<Quad>,
    ) -> (Painted, impl Fn(u32, u32) -> [u8; 4] + use<>) {
        let picture = Picture::new(&self.gpu, size).unwrap();
        let list = DrawList {
            size: [100.0, 50.0],
            quads,
            filter: self.filter,
        };
        let painted = self.painter.paint(&self.gpu, &picture, &list);
        let pixels = picture.read(&self.gpu).unwrap();
        assert_eq!(pixels.len(), size[0] as usize * size[1] as usize * 4);
        let at = move |x, y| {
            let at = (y * size[0] + x) as usize * 4;
            pixels[at..at + 4].try_into().unwrap()
        };
        (painted, at)
    }
}

fn near(a: [u8; 4], b: [u8; 4]) {
    let close = a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    assert!(close, "{a:?} is not {b:?}");
}

/// How far a pixel is from an edge is not computed exactly.
fn near_red(at: [u8; 4]) {
    assert!(at[0] >= 250 && at[1..] == [0, 0, 255], "{at:?}");
}

#[test]
fn quads_are_where_they_belong() {
    let mut bench = bench();
    assert!(!bench.gpu.name.is_empty());
    let half = Quad::plain(Rect::new(0.0, 0.0, 50.0, 50.0), RED);
    let turned = Quad {
        transform: Transform::rotate(90.0).then(Transform::translate(90.0, 10.0)),
        ..Quad::plain(Rect::new(0.0, 0.0, 20.0, 10.0), [0.0, 1.0, 0.0, 1.0])
    };
    let outside = Quad::plain(
        Rect::new(-500.0, -500.0, 510.0, 510.0),
        [0.0, 0.0, 1.0, 1.0],
    );
    // 200x200 for a picture of 2:1 leaves 50 rows above and below. The width needs no padding,
    // 70 does.
    let quads = vec![half, turned, outside];
    let (painted, at) = bench.draw([200, 200], quads.clone());
    assert_eq!(painted.calls, 1);
    assert_eq!(at(60, 100), [255, 0, 0, 255]);
    assert_eq!(at(140, 100), [0, 0, 0, 255]);
    // From x 80 to 90 and y 10 to 30 of the picture.
    assert_eq!(at(161, 71), [0, 255, 0, 255]);
    assert_eq!(at(178, 108), [0, 255, 0, 255]);
    assert_eq!(at(181, 90), [0, 0, 0, 255]);
    assert_eq!(at(170, 112), [0, 0, 0, 255]);
    assert_eq!(at(5, 55), [0, 0, 255, 255]);
    assert_eq!(at(5, 45), [0, 0, 0, 255], "the bars stay black");
    let (_, at) = bench.draw([70, 35], quads);
    assert_eq!(at(20, 30), [255, 0, 0, 255]);
    assert_eq!(at(69, 34), [0, 0, 0, 255]);
}

#[test]
fn colours_mix_like_in_a_paint_program() {
    let mut bench = bench();
    let all = Rect::new(0.0, 0.0, 100.0, 50.0);
    let grey = |blend| {
        let top = Quad {
            blend,
            ..Quad::plain(all, [1.0, 0.5, 0.0, 0.5])
        };
        vec![Quad::plain(all, [0.4, 0.4, 0.4, 1.0]), top]
    };
    for (blend, expected) in [
        (Blend::Normal, [179, 115, 51, 255]),
        (Blend::Add, [230, 166, 102, 255]),
        (Blend::Multiply, [102, 77, 51, 255]),
    ] {
        let (_, at) = bench.draw([20, 10], grey(blend));
        near(at(10, 5), expected);
    }
}

#[test]
fn images_are_drawn_and_missing_ones_are_told() {
    let mut bench = bench();
    let (left, right) = ([200, 100, 0, 255], [255, 255, 255, 0]);
    let pixels = [left, right].concat();
    let id = TextureId(7);
    let set = |bench: &mut Bench, size, pixels: &[u8]| {
        bench.painter.set_image(&bench.gpu, id, size, pixels)
    };
    set(&mut bench, [2, 1], &pixels).unwrap();
    let all = Rect::new(0.0, 0.0, 100.0, 50.0);
    let part = Quad {
        uv: Rect::new(0.0, 0.0, 0.25, 1.0),
        color: [1.0, 1.0, 1.0, 0.5],
        ..Quad::image(all, id)
    };
    let (painted, at) = bench.draw([100, 50], vec![Quad::image(all, id)]);
    assert_eq!(
        painted,
        Painted {
            calls: 1,
            ..Painted::default()
        }
    );
    near(at(5, 25), left);
    near(at(95, 25), [0, 0, 0, 255]);
    // Halfway the colour only gets darker; the white of the clear pixel is not seen.
    let middle = at(50, 25);
    assert!(middle[0].abs_diff(100) < 4 && middle[2] == 0, "{middle:?}");
    let (_, at) = bench.draw([100, 50], vec![part]);
    near(at(50, 25), [100, 50, 0, 255]);

    let missing = Quad::image(all, TextureId(8));
    let (painted, at) = bench.draw([100, 50], vec![missing, Quad::plain(all, RED)]);
    assert_eq!((painted.calls, painted.missing), (1, [TextureId(8)].into()));
    assert_eq!(at(50, 25), [255, 0, 0, 255]);

    for (size, bytes) in [
        ([2, 1], 7),
        ([0, 1], 0),
        ([1, 0], 0),
        ([100_000, 1], 400_000),
        ([1 << 31, 1 << 31], 0),
    ] {
        let error = set(&mut bench, size, &vec![0; bytes]).unwrap_err();
        assert!(
            matches!(error, RenderError::BadImage { .. }),
            "{size:?}: {error}"
        );
    }
    bench.painter.remove_image(id);
    let (painted, _) = bench.draw([100, 50], vec![Quad::image(all, id)]);
    assert_eq!(painted.missing, [id].into());
}

#[test]
fn many_quads_and_no_quads() {
    let mut bench = bench();
    let (painted, at) = bench.draw([10, 5], Vec::new());
    assert_eq!((painted.calls, at(5, 2)), (0, [0, 0, 0, 255]));
    let quads = (0..5_000).map(|n| Quad::plain(Rect::new(n as f32 / 50.0, 0.0, 1.0, 50.0), RED));
    let (painted, at) = bench.draw([100, 50], quads.collect());
    assert_eq!((painted.calls, at(99, 25)), (1, [255, 0, 0, 255]));
    assert!(Picture::new(&bench.gpu, [0, 5]).is_err());
    let large = Picture::new(&bench.gpu, [8193, 8192]).unwrap();
    assert!(matches!(large.read(&bench.gpu), Err(RenderError::Read(_))));
}

/// Stripes finer than the screen become grey instead of flickering black and white.
#[test]
fn large_images_stay_calm_on_small_screens() {
    let mut bench = bench();
    let id = TextureId(1);
    let stripes: Vec<u8> = (0..1024 * 512)
        .flat_map(|at| {
            [if at % 8 < 4 { 0 } else { 255 }; 3]
                .into_iter()
                .chain([255])
        })
        .collect();
    bench
        .painter
        .set_image(&bench.gpu, id, [1024, 512], &stripes)
        .unwrap();
    let all = Rect::new(0.0, 0.0, 100.0, 50.0);
    let (_, at) = bench.draw([64, 32], vec![Quad::image(all, id)]);
    for x in 0..64 {
        assert!(at(x, 16)[0].abs_diff(128) < 5, "{x}: {:?}", at(x, 16));
    }
}

#[test]
fn errors_say_what_to_do() {
    let error = RenderError::BadImage {
        width: 9,
        height: 0,
        most: 8,
    };
    assert!(error.to_string().contains("9x0") && error.to_string().contains("1 to 8"));
}

fn png(size: [u32; 2], color: [u8; 4]) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(size[0], size[1], image::Rgba(color));
    let mut file = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
    file.into_inner()
}

#[test]
fn pictures_are_read_once_and_dropped_when_there_are_too_many() {
    use std::sync::Mutex;
    let mut bench = bench();
    let reads = Mutex::new(Vec::new());
    let read = |name: &str| {
        reads.lock().unwrap().push(name.to_owned());
        match name {
            "broken" => Ok(b"no picture".to_vec()),
            "missing" => Err("not there".to_owned()),
            _ => Ok(png([30, 20], [0, 255, 0, 255])),
        }
    };
    let taken = |reads: &Mutex<Vec<String>>| {
        let mut reads = std::mem::take(&mut *reads.lock().unwrap());
        reads.sort();
        reads
    };
    // Room for exactly two pictures of 3200 bytes.
    let mut images = Images::new(6_400);
    let mut show = |names: &[&str]| {
        let names = names.iter().copied();
        let failed = images.prepare(&bench.gpu, &mut bench.painter, names, read);
        let there = |name| images.get(name).is_some();
        let numbers = ["a", "b", "c", "d"].map(|name| images.get(name).map(|(id, _)| id));
        for (at, id) in numbers.iter().enumerate() {
            assert!(id.is_none() || !numbers[..at].contains(id), "{numbers:?}");
        }
        (failed, ["a", "b", "c"].map(there))
    };
    let (failed, there) = show(&["a", "broken", "missing"]);
    let names: Vec<_> = failed.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        (names, there),
        (vec!["broken", "missing"], [true, false, false])
    );
    assert_eq!(failed[1].1, "not there");
    assert_eq!(taken(&reads), ["a", "broken", "missing"]);
    assert_eq!(show(&["a", "broken", "missing"]).0, []);
    assert!(taken(&reads).is_empty());
    assert_eq!(show(&["b", "b"]).1, [true, true, false]);
    assert_eq!(show(&["a"]).1, [true, true, false]);
    // `b` was not seen for longer.
    assert_eq!(show(&["c"]).1, [true, false, true]);
    // What is on the screen stays, even when it is too much.
    assert_eq!(show(&["a", "b", "c"]).1, [true, true, true]);
    assert_eq!(taken(&reads), ["b", "b", "c"]);
    // Two have to go for one, and those seen last are kept.
    assert_eq!(show(&["b"]).1.iter().filter(|there| **there).count(), 2);
    assert_eq!(show(&["a", "b", "c"]).1, [true; 3]);
    assert_eq!(show(&["d"]).1.iter().filter(|there| **there).count(), 1);
    assert_eq!(show(&["a"]).1, [true, false, false]);

    let (texture, size) = images.get("a").unwrap();
    assert_eq!(size, [30, 20]);
    let all = Quad::image(Rect::new(0.0, 0.0, 100.0, 50.0), texture);
    assert_eq!(
        bench.draw([10, 5], vec![all.clone()]).1(5, 2),
        [0, 255, 0, 255]
    );
    images.clear(&mut bench.painter);
    assert_eq!(images.get("a"), None);
    assert_eq!(bench.draw([10, 5], vec![all]).0.missing, [texture].into());
}

/// Four fields: red, green, blue and half clear white.
fn fields([width, height]: [u32; 2]) -> Vec<u8> {
    let at = |x, y| match (x < width / 2, y < height / 2) {
        (true, true) => [255, 0, 0, 255],
        (false, true) => [0, 255, 0, 255],
        (true, false) => [0, 0, 255, 255],
        (false, false) => [255, 255, 255, 128],
    };
    let all = (0..height).flat_map(|y| (0..width).flat_map(move |x| at(x, y)));
    all.collect()
}

/// A picture of a package looks like the one it was made of, also when its sides are no
/// multiples of four, up to its last row and column.
#[test]
fn pictures_of_packages_look_the_same() {
    use rowl_basis::{Kind, write};
    let mut bench = bench();
    for size in [[64, 32], [30, 18], [45, 35], [1, 1], [2, 7]] {
        let rgba = fields(size);
        let read = |name: &str| match name {
            "small" => write(size, &rgba, Kind::default()).map_err(|error| error.to_string()),
            _ => {
                let picture = image::RgbaImage::from_raw(size[0], size[1], rgba.clone()).unwrap();
                let mut file = std::io::Cursor::new(Vec::new());
                let format = image::ImageFormat::Png;
                picture
                    .write_to(&mut file, format)
                    .map_err(|error| error.to_string())?;
                Ok(file.into_inner())
            }
        };
        let mut images = Images::new(0);
        let failed = images.prepare(&bench.gpu, &mut bench.painter, ["small", "png"], read);
        assert_eq!(failed, []);
        // Larger, as large and smaller than it is.
        for screen in [[400, 200], size, [16, 8]] {
            let mut draw = |name| {
                let (id, known) = images.get(name).unwrap();
                assert_eq!(known, size);
                let all = Quad::image(Rect::new(0.0, 0.0, 100.0, 50.0), id);
                bench.draw(screen, vec![all]).1
            };
            let (small, png) = (draw("small"), draw("png"));
            // Smaller copies of filled sides are a part of a pixel wider.
            let small_here = screen[0] < size[0] || (screen[0] / 2).min(screen[1]) < size[1];
            let most = if small_here { 48 } else { 24 };
            for (x, y) in (0..screen[0]).flat_map(|x| (0..screen[1]).map(move |y| (x, y))) {
                let (a, b) = (small(x, y), png(x, y));
                let far = a.iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap();
                assert!(
                    far <= most,
                    "{size:?} on {screen:?} at {x},{y}: {a:?} is not {b:?}"
                );
            }
        }
        images.clear(&mut bench.painter);
    }
}

/// Files of other programs say themselves whether colours are multiplied by alpha.
#[test]
fn a_picture_that_is_not_multiplied_is_multiplied() {
    let mut bench = bench();
    let white: Vec<u8> = [255, 255, 255, 128].repeat(64);
    let mut file = rowl_basis::write([8, 8], &white, rowl_basis::Kind::default()).unwrap();
    let flags = u32::from_le_bytes(file[48..52].try_into().unwrap()) as usize + 15;
    file[flags] &= !1;
    let mut images = Images::new(0);
    let read = |_: &str| Ok(file.clone());
    let failed = images.prepare(&bench.gpu, &mut bench.painter, ["a"], read);
    assert_eq!(failed, []);
    let all = Quad::image(Rect::new(0.0, 0.0, 100.0, 50.0), images.get("a").unwrap().0);
    // The writer made 128 of 255, and the renderer makes a half of it once more.
    near(bench.draw([10, 5], vec![all]).1(5, 2), [64, 64, 64, 255]);
}

/// On a card that knows a small format, a picture of a package takes a quarter of the memory.
#[test]
fn pictures_of_packages_take_less_memory() {
    let mut bench = bench();
    let rgba = fields([128, 128]);
    let file = rowl_basis::write([128, 128], &rgba, rowl_basis::Kind::default()).unwrap();
    // Four of them in 88 KB: one as pixels takes 87.
    let mut images = Images::new(90_000);
    let names = ["a", "b", "c", "d"];
    let read = |_: &str| Ok(file.clone());
    assert_eq!(
        images.prepare(&bench.gpu, &mut bench.painter, names, read),
        []
    );
    images.prepare(&bench.gpu, &mut bench.painter, [], read);
    assert!(names.iter().all(|name| images.get(name).is_some()));
}

#[test]
fn an_image_is_filled_bit_by_bit() {
    let mut bench = bench();
    let part = |at, size: [u32; 2], color: [u8; 4]| ImagePart {
        image: TextureId(9),
        image_size: [10, 5],
        at,
        size,
        rgba: color.repeat((size[0] * size[1]) as usize),
    };
    let red = part([1, 1], [2, 3], [255, 0, 0, 255]);
    bench.painter.set_part(&bench.gpu, &red).unwrap();
    let half = part([8, 0], [2, 5], [0, 128, 0, 128]);
    bench.painter.set_part(&bench.gpu, &half).unwrap();
    for bad in [[9, 1], [0, 3], [u32::MAX, 0]] {
        let bad = part(bad, [2, 3], [9; 4]);
        assert!(bench.painter.set_part(&bench.gpu, &bad).is_err());
    }
    let short = ImagePart {
        rgba: Vec::new(),
        ..red
    };
    assert!(bench.painter.set_part(&bench.gpu, &short).is_err());
    let all = Quad::image(Rect::new(0.0, 0.0, 100.0, 50.0), TextureId(9));
    let (_, pixel) = bench.draw([10, 5], vec![all]);
    assert_eq!([pixel(1, 1), pixel(2, 3)], [[255, 0, 0, 255]; 2]);
    assert_eq!([pixel(0, 0), pixel(3, 1), pixel(1, 4)], [[0, 0, 0, 255]; 3]);
    assert_eq!([pixel(8, 0), pixel(9, 4)], [[0, 128, 0, 255]; 2]);
}

#[test]
fn corners_are_rounded_and_rings_are_hollow() {
    let mut bench = bench();
    let round = Quad {
        radius: 20.0,
        ..Quad::plain(Rect::new(10.0, 5.0, 80.0, 40.0), RED)
    };
    let (_, at) = bench.draw([100, 50], vec![round.clone()]);
    let black = [0, 0, 0, 255];
    [at(50, 25), at(10, 25), at(89, 25), at(50, 5)]
        .into_iter()
        .for_each(near_red);
    assert_eq!([at(11, 6), at(88, 43), at(9, 25), at(50, 4)], [black; 4]);
    let ring = Quad {
        ring: 3.0,
        ..round.clone()
    };
    let (_, at) = bench.draw([100, 50], vec![ring]);
    [at(50, 5), at(50, 7), at(12, 25)]
        .into_iter()
        .for_each(near_red);
    for at in [at(50, 8), at(50, 25), at(13, 25), at(11, 6)] {
        assert!(at[0] <= 5, "{at:?}");
    }
    // More than half of the height is a half circle.
    let most = Quad {
        radius: 900.0,
        ..round.clone()
    };
    let (_, much) = bench.draw([100, 50], vec![most]);
    let (_, half) = bench.draw([100, 50], vec![round]);
    assert!((0..100).all(|x| (0..50).all(|y| much(x, y) == half(x, y))));
}

#[test]
fn a_picture_is_read_without_waiting_for_it() {
    let mut bench = bench();
    let picture = Picture::new(&bench.gpu, [30, 7]).unwrap();
    let list = DrawList {
        size: [30.0, 7.0],
        quads: vec![Quad::plain(Rect::new(0.0, 0.0, 30.0, 7.0), RED)],
        filter: None,
    };
    bench.painter.paint(&bench.gpu, &picture, &list);
    let reading = picture.read_later(&bench.gpu).unwrap();
    let start = std::time::Instant::now();
    let pixels = loop {
        if let Some(done) = reading.done(&bench.gpu) {
            break done.unwrap();
        }
        assert!(start.elapsed().as_secs() < 20, "it never comes");
        std::thread::yield_now();
    };
    assert_eq!(pixels, picture.read(&bench.gpu).unwrap());
    // It is given only once.
    assert!(reading.done(&bench.gpu).is_none());
    let file = rowl_render::png(picture.size(), &pixels).unwrap();
    assert_eq!(file, picture.png(&bench.gpu).unwrap());
}

#[test]
fn a_filter_changes_the_scene_but_not_what_is_over_it() {
    let mut bench = bench();
    let left = Quad::plain(Rect::new(0.0, 0.0, 50.0, 50.0), RED);
    let right = Quad::plain(Rect::new(50.0, 0.0, 50.0, 50.0), [0.0, 0.0, 1.0, 1.0]);
    let over = Quad::plain(Rect::new(0.0, 0.0, 20.0, 50.0), RED);
    let quads = vec![left, right, over];
    let gray = Filter {
        gray: 1.0,
        ..Filter::NONE
    };
    bench.filter = Some((gray, 2));
    // With black bars above and below.
    let (_, at) = bench.draw([100, 100], quads.clone());
    near(at(10, 50), [255, 0, 0, 255]);
    near(at(35, 50), [76, 76, 76, 255]);
    near(at(80, 50), [29, 29, 29, 255]);
    near(at(35, 10), [0, 0, 0, 255]);

    let dark = Filter {
        brightness: 0.5,
        ..Filter::NONE
    };
    bench.filter = Some((dark, 2));
    let (_, at) = bench.draw([100, 100], quads.clone());
    near(at(35, 50), [128, 0, 0, 255]);
    let flat = Filter {
        contrast: 0.0,
        ..Filter::NONE
    };
    bench.filter = Some((flat, 3));
    let (_, at) = bench.draw([100, 100], quads.clone());
    near(at(10, 50), [128, 128, 128, 255]);
    let old = Filter {
        sepia: 1.0,
        ..Filter::NONE
    };
    bench.filter = Some((old, 2));
    let (_, at) = bench.draw([100, 100], quads);
    near(at(35, 50), [100, 89, 69, 255]);
}

#[test]
fn a_blur_spreads_the_scene_and_leaves_its_edges_bright() {
    let mut bench = bench();
    let white = Quad::plain(Rect::new(0.0, 0.0, 50.0, 50.0), [1.0; 4]);
    for (blur, size) in [(4.0, [100, 100]), (20.0, [100, 100]), (12.0, [401, 303])] {
        let filter = Filter {
            blur,
            ..Filter::NONE
        };
        bench.filter = Some((filter, 1));
        let (_, at) = bench.draw(size, vec![white.clone()]);
        let middle = size[1] / 2;
        let bright = |part: f32| at((size[0] as f32 * part) as u32, middle)[0];
        // The edge is between two pixels, or in the middle of one.
        let beside = [(size[0] - 1) / 2, size[0] / 2].map(|x| u32::from(at(x, middle)[0]));
        let edge = (beside[0] + beside[1]) / 2;
        assert!(edge.abs_diff(128) < 6, "{blur}: {edge}");
        let aside = blur / 200.0;
        let (more, less) = (bright(0.5 - aside), bright(0.5 + aside));
        assert!((190..=232).contains(&more), "{blur}: {more}");
        assert!((23..=66).contains(&less), "{blur}: {less}");
        // Nothing of the black around it comes in.
        assert!(bright(0.0) > 250, "{blur}: {}", bright(0.0));
        let top = (size[1] - size[0] / 2) / 2 + 2;
        assert!(at(2, top)[0] > 250, "{blur}: {:?}", at(2, top));
    }
}

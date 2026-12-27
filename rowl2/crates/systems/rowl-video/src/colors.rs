//! From the colors of a video to those of a screen.
#![cfg_attr(any(target_arch = "wasm32", not(feature = "av1")), allow(dead_code))]

use crate::Frame;

/// How a video writes its colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Colors {
    /// How much red and blue are in the brightness.
    pub red: f32,
    pub blue: f32,
    /// All numbers are used; otherwise there is some room at both ends.
    pub full: bool,
}

impl Colors {
    /// By the number of the matrix in the standard (H.273). `None` is told by nobody.
    pub(crate) fn of(matrix: u32, full: bool, height: u32) -> Self {
        let [red, blue] = match matrix {
            4..=7 => [0.299, 0.114],
            9 | 10 => [0.2627, 0.0593],
            2 if height <= 576 => [0.299, 0.114],
            _ => [0.2126, 0.0722],
        };
        Self { red, blue, full }
    }
}

/// One of the three planes of a picture.
#[derive(Clone, Copy)]
pub(crate) struct Plane<'a> {
    /// Eight bits for each place, or more in two bytes, the low one first.
    pub bytes: &'a [u8],
    /// Bytes from one row to the next.
    pub stride: usize,
}

/// A picture as the decoder gives it.
#[derive(Clone, Copy)]
pub(crate) struct Planes<'a> {
    pub size: [usize; 2],
    /// 8, 10 or 12.
    pub bits: u32,
    pub bright: Plane<'a>,
    /// Blue and red, with every second place only, along a row and from row to row.
    pub tint: Option<([Plane<'a>; 2], [bool; 2])>,
    pub colors: Colors,
}

/// Bits behind the point.
const POINT: i32 = 14;

/// Whole numbers that make red, green and blue.
#[derive(Clone, Copy)]
struct Mix {
    from: i32,
    gain: i32,
    half: i32,
    red: i32,
    green: [i32; 2],
    blue: i32,
}

impl Mix {
    fn new(colors: Colors, bits: u32) -> Self {
        let scale = (1 << (bits - 8)) as f32;
        let most = (1 << bits) as f32 - 1.0;
        let (from, bright, tint) = match colors.full {
            true => (0.0, most, most),
            false => (16.0 * scale, 219.0 * scale, 224.0 * scale),
        };
        let Colors { red, blue, .. } = colors;
        let green = 1.0 - red - blue;
        let whole = |part: f32| (part * 255.0 * (1 << POINT) as f32).round() as i32;
        Self {
            from: from as i32,
            gain: whole(1.0 / bright),
            half: 1 << (bits - 1),
            red: whole(2.0 * (1.0 - red) / tint),
            green: [
                whole(2.0 * (1.0 - blue) * blue / green / tint),
                whole(2.0 * (1.0 - red) * red / green / tint),
            ],
            blue: whole(2.0 * (1.0 - blue) / tint),
        }
    }

    fn bright(&self, bright: i32) -> i32 {
        (bright - self.from) * self.gain + (1 << (POINT - 1))
    }

    fn pixel(&self, bright: i32, blue: i32, red: i32) -> [u8; 3] {
        let bright = self.bright(bright);
        let (blue, red) = (blue - self.half, red - self.half);
        [
            bright + red * self.red,
            bright - blue * self.green[0] - red * self.green[1],
            bright + blue * self.blue,
        ]
        .map(|part| (part >> POINT).clamp(0, 255) as u8)
    }
}

/// A row of a plane as numbers.
fn row(plane: Plane<'_>, at: usize, wide: usize, bits: u32, out: &mut Vec<i32>) {
    out.clear();
    let from = at * plane.stride;
    if bits == 8 {
        let row = plane.bytes.get(from..from + wide).unwrap_or_default();
        out.extend(row.iter().map(|one| i32::from(*one)));
    } else {
        let row = plane.bytes.get(from..from + wide * 2).unwrap_or_default();
        let (pairs, _) = row.as_chunks::<2>();
        out.extend(
            pairs
                .iter()
                .map(|pair| i32::from(u16::from_le_bytes(*pair))),
        );
    }
    out.resize(wide, 0);
}

/// Writes a picture, taking memory that is there. With `clear`, its lower half is how solid the
/// upper one is.
pub(crate) fn paint(planes: &Planes<'_>, clear: bool, out: &mut Frame) {
    let [wide, whole] = planes.size;
    let high = if clear { whole / 2 } else { whole };
    out.size = [wide as u32, high as u32];
    out.rgba.resize(wide * high * 4, 255);
    let bits = planes.bits;
    let mix = Mix::new(planes.colors, bits);
    let (mut bright, mut solid) = (Vec::new(), Vec::new());
    let mut tints = [vec![mix.half; wide], vec![mix.half; wide]];
    let mut small = Vec::new();
    let mut known = None;
    for (at, line) in out.rgba.chunks_exact_mut(wide.max(1) * 4).enumerate() {
        let (line, _) = line.as_chunks_mut::<4>();
        row(planes.bright, at, wide, bits, &mut bright);
        if let Some((all, [half_wide, half_high])) = planes.tint {
            let from = if half_high { at / 2 } else { at };
            if known.replace(from) != Some(from) {
                for (plane, tint) in all.into_iter().zip(&mut tints) {
                    if half_wide {
                        row(plane, from, wide.div_ceil(2), bits, &mut small);
                        for (pair, one) in tint.chunks_mut(2).zip(&small) {
                            pair.fill(*one);
                        }
                    } else {
                        row(plane, from, wide, bits, tint);
                    }
                }
            }
        }
        let [blue, red] = &tints;
        let colors = bright.iter().zip(blue.iter().zip(red));
        if clear {
            row(planes.bright, at + high, wide, bits, &mut solid);
            for ((pixel, (bright, (blue, red))), solid) in line.iter_mut().zip(colors).zip(&solid) {
                let solid = (mix.bright(*solid) >> POINT).clamp(0, 255) as u32;
                let color = mix.pixel(*bright, *blue, *red);
                let color = color.map(|part| ((u32::from(part) * solid + 127) / 255) as u8);
                *pixel = [color[0], color[1], color[2], solid as u8];
            }
        } else {
            for (pixel, (bright, (blue, red))) in line.iter_mut().zip(colors) {
                let [r, g, b] = mix.pixel(*bright, *blue, *red);
                *pixel = [r, g, b, 255];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(bits: u32, colors: Colors, [y, u, v]: [u16; 3]) -> [u8; 4] {
        let bytes = |one: u16| match bits {
            8 => vec![one as u8],
            _ => one.to_le_bytes().to_vec(),
        };
        let all = [y, u, v].map(bytes);
        let plane = |at: usize| Plane {
            bytes: &all[at],
            stride: 2,
        };
        let planes = Planes {
            size: [1, 1],
            bits,
            bright: plane(0),
            tint: Some(([plane(1), plane(2)], [true, true])),
            colors,
        };
        let mut out = Frame::default();
        paint(&planes, false, &mut out);
        out.rgba.try_into().unwrap()
    }

    #[test]
    fn colors_are_those_of_the_standard() {
        let hd = Colors::of(1, false, 1080);
        assert_eq!(one(8, hd, [16, 128, 128]), [0, 0, 0, 255]);
        assert_eq!(one(8, hd, [235, 128, 128]), [255; 4]);
        assert_eq!(one(10, hd, [940, 512, 512]), [255; 4]);
        // Red, as others write it.
        assert_eq!(one(8, hd, [63, 102, 240]), [255, 1, 0, 255]);
        assert_eq!(
            one(8, Colors::of(6, false, 480), [81, 90, 240])[1..],
            [0, 0, 255]
        );
        assert_eq!(one(8, Colors::of(1, true, 1080), [255, 128, 128]), [255; 4]);
    }

    #[test]
    fn the_lower_half_is_how_solid_it_is() {
        // White over 100 of 219, and what lies outside of the picture is not read.
        let bytes = [235, 235, 16, 116];
        let planes = Planes {
            size: [2, 2],
            bits: 8,
            bright: Plane {
                bytes: &bytes,
                stride: 2,
            },
            tint: None,
            colors: Colors::of(1, false, 1080),
        };
        let mut out = Frame::default();
        paint(&planes, true, &mut out);
        assert_eq!(out.size, [2, 1]);
        assert_eq!(out.rgba, [0, 0, 0, 0, 116, 116, 116, 116]);
    }
}

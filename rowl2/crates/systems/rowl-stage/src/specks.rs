//! What particles look like: the pictures of their shapes, and their places on the screen.

use std::f32::consts::PI;

use rowl_anim::{Particles, Shape, Space};
use rowl_frame::{ImagePart, Quad, Rect, TextureId, Transform};
use rowl_render::{Camera, Sprite};

/// Every shape is so many pixels wide and high.
const CELL: u32 = 64;
const COLUMNS: u32 = 4;
/// A drop is so much narrower than long.
const NARROW: f32 = 0.05;

/// The part of the picture of all shapes that holds this one.
fn cell(shape: Shape) -> Rect {
    let rows = Shape::ALL.len() as u32 / COLUMNS;
    let at = shape as u32;
    let (w, h) = (1.0 / COLUMNS as f32, 1.0 / rows as f32);
    Rect::new((at % COLUMNS) as f32 * w, (at / COLUMNS) as f32 * h, w, h)
}

/// How solid a shape is at a place, from -1 to 1. Near the edge there is nothing.
fn solid(shape: Shape, x: f32, y: f32) -> f32 {
    let far = x.hypot(y);
    let edge = |inside: f32| (inside * 14.0 + 0.5).clamp(0.0, 1.0);
    let smooth = |part: f32| {
        let part = part.clamp(0.0, 1.0);
        part * part * (3.0 - 2.0 * part)
    };
    match shape {
        Shape::Soft => smooth(1.0 - far / 0.95).powf(1.6),
        Shape::Drop => {
            // Thin where it comes from.
            let long = smooth((y + 0.95) / 1.5) * smooth((0.95 - y) / 0.12);
            long * smooth(1.0 - x.abs() / 0.9)
        }
        Shape::Flake => smooth((0.92 - far) / 0.55),
        Shape::Leaf => {
            // Two arcs, with a stalk and a light line in the middle.
            let half = 0.44 * (1.0 - ((y + 0.12) / 0.8).powi(2)).max(0.0).powf(0.8);
            // Where it has no width there is none of it.
            let leaf = edge(half - x.abs()) * (half * 8.0).min(1.0);
            let vein = 1.0 - 0.35 * edge(0.02 - x.abs());
            let stalk = edge(0.035 - x.abs()) * edge(y - 0.5) * edge(0.94 - y);
            (leaf * vein).max(stalk)
        }
        Shape::Petal => {
            let y = -y;
            // Round, narrow at the bottom, with a notch at the top.
            let half = 0.62 * ((y + 0.9) / 1.75).clamp(0.0, 1.0).powf(0.6);
            let round = half * (1.0 - (y / 0.88).clamp(0.0, 1.0).powi(4)).max(0.0).sqrt();
            let notch = edge(0.86 - y - 0.3 * (1.0 - x.abs() / 0.22).max(0.0));
            edge(round - x.abs())
                * (round * 8.0).min(1.0)
                * notch
                * (0.8 + 0.2 * smooth((y + 0.9) / 1.6))
        }
        Shape::Bubble => {
            let rim = (1.0 - (far - 0.84).abs() / 0.09).max(0.0);
            let light = smooth(1.0 - (x + 0.38).hypot(y + 0.42) / 0.26);
            let body = 0.12 * edge(0.84 - far);
            rim.max(light * 0.9).max(body)
        }
        Shape::Star => {
            let ray = |along: f32, across: f32| {
                let left = (1.0 - along.abs() / 0.95).max(0.0);
                left * left * (1.0 - across.abs() / (0.12 * left + 0.01)).max(0.0)
            };
            let glow = 0.6 * smooth(1.0 - far / 0.5).powi(2);
            (ray(x, y).max(ray(y, x)) + glow).min(1.0)
        }
        Shape::Puff => {
            // Uneven, but the same each time.
            let turn = y.atan2(x);
            let bulge = 0.08 * (turn * 3.0 + 1.0).sin() + 0.05 * (turn * 5.0 + 2.6).sin();
            let cloud = smooth(1.0 - far / (0.82 + bulge));
            let uneven = 0.9 + 0.1 * (x * 2.3 * PI + 0.7).sin() * (y * 1.9 * PI).cos();
            cloud * uneven * 0.9
        }
    }
}

/// The picture of all shapes, white.
pub(crate) fn shapes(image: TextureId) -> ImagePart {
    let size = [COLUMNS * CELL, Shape::ALL.len() as u32 / COLUMNS * CELL];
    let pixel = |at: u32| {
        let [x, y] = [at % size[0], at / size[0]];
        let shape = Shape::ALL[(y / CELL * COLUMNS + x / CELL) as usize];
        let side = |at: u32| ((at % CELL) as f32 + 0.5) / CELL as f32 * 2.0 - 1.0;
        let solid = solid(shape, side(x), side(y)).clamp(0.0, 1.0);
        [(solid * 255.0).round() as u8; 4]
    };
    ImagePart {
        image,
        image_size: size,
        at: [0; 2],
        size,
        rgba: (0..size[0] * size[1]).flat_map(pixel).collect(),
    }
}

/// Whether particles are in the whole picture: their object has no size of its own.
pub(crate) fn whole(sprite: &Sprite) -> bool {
    sprite.size == [0.0; 2]
}

/// The picture of an author: its number, the part of it that is shown, and the size of that.
pub(crate) type Own = (TextureId, Rect, [u32; 2]);

/// The particles of an object on a picture of `size`, after so many seconds.
pub(crate) fn draw(
    particles: &Particles,
    seconds: f64,
    sprite: &Sprite,
    camera: &Camera,
    size: [f32; 2],
    shapes: TextureId,
    own: Option<Own>,
) -> Vec<Quad> {
    let everywhere = whole(sprite);
    let (space, transform, moved) = if everywhere {
        // The camera goes past them, but never beyond them.
        let moved = [0, 1].map(|axis| {
            let camera = camera.shift[axis] - camera.position[axis];
            sprite.position[axis] + camera * sprite.parallax[axis]
        });
        let space = Rect::new(0.0, 0.0, size[0], size[1]);
        (space, Transform::IDENTITY, moved)
    } else {
        let pixels = size.map(|side| (side as u32).max(1));
        let (space, transform) = camera.place(size, sprite, pixels);
        (space, transform, [0.0; 2])
    };
    let shape = particles.shape();
    let (texture, uv, [wide, high]) = match own {
        Some((texture, uv, [wide, high])) => {
            let (wide, high) = (wide as f32, high as f32);
            let long = wide.max(high).max(1.0);
            (texture, uv, [wide / long, high / long])
        }
        None if shape == Shape::Drop => (shapes, cell(shape), [NARROW, 1.0]),
        None => (shapes, cell(shape), [1.0, 1.0]),
    };
    let larger = if everywhere { sprite.scale } else { 1.0 };
    let space_of = Space {
        size: [space.w, space.h],
        whole: everywhere,
        moved,
        picture: size,
    };
    let specks = particles.at(seconds, &space_of, sprite.color);
    let quad = |speck: rowl_anim::Speck| {
        let (w, h) = (
            speck.size * wide * speck.width * larger,
            speck.size * high * larger,
        );
        let [x, y] = speck.middle;
        Quad {
            transform: Transform::rotate(speck.rotation)
                .then(Transform::translate(space.x + x, space.y + y))
                .then(transform),
            uv,
            color: speck.color,
            blend: particles.blend(),
            ..Quad::image(Rect::new(-w / 2.0, -h / 2.0, w, h), texture)
        }
    };
    specks.into_iter().map(quad).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_is_there_and_keeps_away_from_its_neighbours() {
        let part = shapes(TextureId(1));
        let [wide, high] = part.size;
        assert_eq!(part.rgba.len() as u32, wide * high * 4);
        let at = |x: u32, y: u32| part.rgba[((y * wide + x) * 4) as usize];
        for (number, shape) in Shape::ALL.into_iter().enumerate() {
            let number = number as u32;
            let (left, top) = (number % COLUMNS * CELL, number / COLUMNS * CELL);
            let all = (0..CELL * CELL).map(|one| (one % CELL, one / CELL));
            let (mut most, mut edge) = (0, 0);
            for (x, y) in all {
                let solid = at(left + x, top + y);
                most = most.max(solid);
                if x == 0 || y == 0 || x == CELL - 1 || y == CELL - 1 {
                    edge = edge.max(solid);
                }
            }
            assert!(most > 190 && edge < 12, "{shape:?}: {most} {edge}");
        }
    }
}

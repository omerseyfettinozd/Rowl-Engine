//! Turns a draw list into triangles and as few draw calls as its order allows.

use std::ops::Range;

use rowl_frame::{Blend, DrawList, Rect, TextureId, Viewport};

/// Place on the screen (-1 to 1), place in the image, colour multiplied by alpha; place seen from
/// the middle of the quad, half its size, radius of its corners and width of its ring.
pub(crate) type Vertex = [f32; 14];

/// Quads drawn in one frame; the ones in front are left out beyond that.
pub(crate) const MAX_QUADS: usize = 100_000;

/// Neighbours that are drawn with one call.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Batch {
    pub(crate) texture: Option<TextureId>,
    pub(crate) blend: Blend,
    /// Left, top, width and height in pixels of the target.
    pub(crate) clip: [u32; 4],
    pub(crate) vertices: Range<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct Mesh {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) batches: Vec<Batch>,
    /// So many of them are seen through the filter.
    pub(crate) filtered: usize,
}

impl Mesh {
    /// `filled` tells which part of an image, from the top left, holds the picture.
    pub(crate) fn build(
        &mut self,
        list: &DrawList,
        target: [u32; 2],
        filled: impl Fn(TextureId) -> [f32; 2],
    ) {
        self.vertices.clear();
        self.batches.clear();
        self.filtered = 0;
        let filtered = list.filter.map_or(0, |(_, quads)| quads);
        let window = target.map(|side| side as f32);
        let Some(view) = Viewport::fit(list.size, window) else {
            return;
        };
        for (number, quad) in list.quads.iter().take(MAX_QUADS).enumerate() {
            if number == filtered {
                self.filtered = self.batches.len();
            }
            let whole = Rect::new(0.0, 0.0, list.size[0], list.size[1]);
            let Some(clip) = pixels(&view, &quad.clip.unwrap_or(whole), target) else {
                continue;
            };
            let [r, g, b, a] = quad.color;
            let color = [r * a, g * a, b * a, a];
            let half = [quad.rect.w.abs() / 2.0, quad.rect.h.abs() / 2.0];
            let radius = quad.radius.clamp(0.0, half[0].min(half[1]).max(0.0));
            let filled = quad.texture.map_or([1.0, 1.0], &filled);
            let ring = quad.ring.max(0.0);
            let corner = |right: f32, down: f32| -> Vertex {
                let (rect, uv) = (&quad.rect, &quad.uv);
                let [x, y] = quad
                    .transform
                    .apply([rect.x + rect.w * right, rect.y + rect.h * down]);
                let x = (view.area.x + x * view.scale) / window[0];
                let y = (view.area.y + y * view.scale) / window[1];
                [
                    x * 2.0 - 1.0,
                    1.0 - y * 2.0,
                    (uv.x + uv.w * right) * filled[0],
                    (uv.y + uv.h * down) * filled[1],
                    color[0],
                    color[1],
                    color[2],
                    color[3],
                    half[0] * (right * 2.0 - 1.0),
                    half[1] * (down * 2.0 - 1.0),
                    half[0],
                    half[1],
                    radius,
                    ring,
                ]
            };
            let corners = [
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(0.0, 1.0),
                corner(1.0, 1.0),
            ];
            // A script may have made a size of zero or worse.
            if corners.iter().flatten().any(|number| !number.is_finite()) {
                continue;
            }
            let start = self.vertices.len() as u32;
            self.vertices
                .extend([0, 1, 2, 2, 1, 3].map(|corner| corners[corner]));
            let end = self.vertices.len() as u32;
            let alike = self.batches.len() > self.filtered;
            match self.batches.last_mut() {
                Some(last)
                    if alike
                        && last.texture == quad.texture
                        && last.blend == quad.blend
                        && last.clip == clip =>
                {
                    last.vertices.end = end;
                }
                _ => self.batches.push(Batch {
                    texture: quad.texture,
                    blend: quad.blend,
                    clip,
                    vertices: start..end,
                }),
            }
        }
        if list.quads.len().min(MAX_QUADS) <= filtered {
            self.filtered = self.batches.len();
        }
    }
}

/// A rectangle of the picture in whole pixels of the target, never outside of the picture.
fn pixels(view: &Viewport, rect: &Rect, target: [u32; 2]) -> Option<[u32; 4]> {
    let side = |start: f32, length: f32, area: f32, area_length: f32, most: u32| {
        let edge = |at: f32| {
            let at = (area + at * view.scale).clamp(area, area + area_length);
            (at.round() as u32).min(most)
        };
        let (from, to) = (edge(start), edge(start + length));
        (to > from).then(|| (from, to - from))
    };
    let area = &view.area;
    let (x, w) = side(rect.x, rect.w, area.x, area.w, target[0])?;
    let (y, h) = side(rect.y, rect.h, area.y, area.h, target[1])?;
    Some([x, y, w, h])
}

#[cfg(test)]
mod tests {
    use rowl_frame::{Quad, Transform};

    use super::*;

    fn list(quads: Vec<Quad>) -> DrawList {
        DrawList {
            size: [200.0, 100.0],
            quads,
            filter: None,
        }
    }

    fn mesh(quads: Vec<Quad>, target: [u32; 2]) -> Mesh {
        let mut mesh = Mesh::default();
        mesh.build(&list(quads), target, |id| match id.0 {
            9 => [0.5, 0.25],
            _ => [1.0, 1.0],
        });
        mesh
    }

    fn quad() -> Quad {
        Quad::plain(Rect::new(0.0, 0.0, 200.0, 100.0), [1.0, 0.5, 0.0, 0.5])
    }

    #[test]
    fn corners_are_fitted_and_colours_multiplied() {
        // Twice the width that is needed: bars at the left and right.
        let mesh = mesh(vec![quad()], [400, 100]);
        let [first, .., last] = &mesh.vertices[..] else {
            panic!()
        };
        assert_eq!(first[..8], [-0.5, 1.0, 0.0, 0.0, 0.5, 0.25, 0.0, 0.5]);
        assert_eq!(first[8..], [-100.0, -50.0, 100.0, 50.0, 0.0, 0.0]);
        assert_eq!(last[..8], [0.5, -1.0, 1.0, 1.0, 0.5, 0.25, 0.0, 0.5]);
        assert_eq!(last[8..], [100.0, 50.0, 100.0, 50.0, 0.0, 0.0]);
        assert_eq!(mesh.batches[0].clip, [100, 0, 200, 100]);
    }

    #[test]
    fn only_the_filled_part_of_an_image_is_shown() {
        let part = Quad {
            uv: Rect::new(0.5, 0.5, 0.5, 0.5),
            ..Quad::image(Rect::new(0.0, 0.0, 200.0, 100.0), TextureId(9))
        };
        let mesh = mesh(vec![part], [200, 100]);
        assert_eq!(mesh.vertices[0][2..4], [0.25, 0.125]);
        assert_eq!(mesh.vertices[5][2..4], [0.5, 0.25]);
    }

    #[test]
    fn a_part_of_an_image_is_scaled_with_the_picture() {
        let part = Quad {
            uv: Rect::new(0.25, 0.5, 0.5, 0.25),
            ..Quad::image(Rect::new(50.0, 25.0, 100.0, 50.0), TextureId(1))
        };
        let mesh = mesh(vec![part], [400, 300]);
        let places: Vec<_> = mesh.vertices[..3]
            .iter()
            .map(|v| [v[0], v[1], v[2], v[3]])
            .collect();
        // The picture is 400x200 below a bar of 50: from (100, 100) to (300, 200).
        let (top, bottom) = (1.0 - 200.0 / 300.0, 1.0 - 400.0 / 300.0);
        for (place, expected) in places.iter().zip([
            [-0.5, top, 0.25, 0.5],
            [0.5, top, 0.75, 0.5],
            [-0.5, bottom, 0.25, 0.75],
        ]) {
            let close = place
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 1e-5);
            assert!(close, "{place:?} is not {expected:?}");
        }
    }

    #[test]
    fn neighbours_that_are_alike_share_a_call() {
        let image = |n| Quad::image(Rect::new(0.0, 0.0, 1.0, 1.0), TextureId(n));
        let add = Quad {
            blend: Blend::Add,
            ..image(2)
        };
        let clipped = Quad {
            clip: Some(Rect::new(10.0, 10.0, 5.0, 5.0)),
            ..add.clone()
        };
        let quads = vec![
            quad(),
            quad(),
            image(1),
            image(1),
            image(2),
            add,
            clipped,
            quad(),
        ];
        let mesh = mesh(quads, [200, 100]);
        let ranges: Vec<_> = mesh.batches.iter().map(|b| b.vertices.clone()).collect();
        assert_eq!(ranges, [0..12, 12..24, 24..30, 30..36, 36..42, 42..48]);
        assert_eq!(mesh.batches[4].clip, [10, 10, 5, 5]);
    }

    #[test]
    fn what_cannot_be_seen_or_counted_is_left_out() {
        let clip = |x, w| Quad {
            clip: Some(Rect::new(x, 0.0, w, 100.0)),
            ..quad()
        };
        let broken = Quad {
            transform: Transform::scale(f32::NAN, 1.0),
            ..quad()
        };
        let quads = vec![
            clip(300.0, 5.0),
            clip(-9.0, 5.0),
            clip(5.0, 0.0),
            clip(9.0, -5.0),
            broken,
        ];
        assert!(mesh(quads, [200, 100]).batches.is_empty());
        assert!(mesh(vec![quad()], [0, 100]).batches.is_empty());
        // A clip that reaches out of the picture never uncovers the bars.
        assert_eq!(
            mesh(vec![clip(-50.0, 900.0)], [400, 100]).batches[0].clip,
            [100, 0, 200, 100]
        );
        let many = mesh(vec![quad(); MAX_QUADS + 1], [200, 100]);
        assert_eq!(many.vertices.len(), MAX_QUADS * 6);
    }
}

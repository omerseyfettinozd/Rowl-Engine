//! What a scene shows, and where: objects with `rowl.transform` and `rowl.sprite`, seen by
//! `rowl.camera`.

use std::collections::BTreeSet;

use rowl_frame::{Color, DrawList, Quad, Rect, TextureId, Transform};
use rowl_util::Id;

/// Farthest a camera goes in and out, as in the first engine.
const ZOOM: std::ops::RangeInclusive<f32> = 0.1..=10.0;
/// How much faster than the camera something may move.
const PARALLAX: f32 = 8.0;

/// How an image fills its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Fills it and keeps its shape; what hangs over is cut off.
    #[default]
    Cover,
    /// Is as large as fits and keeps its shape.
    Contain,
    /// Takes the shape of the box.
    Stretch,
}

/// One image of a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    /// The object it belongs to.
    pub object: Option<Id>,
    /// What is in a higher layer is in front.
    pub layer: i64,
    /// The path of its file, as in `asset:images/meadow.jpg`.
    pub image: String,
    /// Left upper corner of its box.
    pub position: [f32; 2],
    /// Size of its box. A side of 0 follows from the image.
    pub size: [f32; 2],
    /// Around the middle of the box.
    pub scale: f32,
    /// In degrees, clockwise, around the middle of the box.
    pub rotation: f32,
    /// How it fills the box.
    pub fit: Fit,
    /// Multiplies the image.
    pub color: Color,
    /// How far it moves with the camera: 1 like everything else, 0 not at all.
    pub parallax: [f32; 2],
}

/// Where the player looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Distance from the middle of the picture.
    pub position: [f32; 2],
    /// 2 shows everything twice as large.
    pub zoom: f32,
    /// In degrees; the picture turns the other way.
    pub rotation: f32,
    /// Moves the whole picture by so many of its pixels, however near the camera is.
    pub shift: [f32; 2],
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: [0.0; 2],
            zoom: 1.0,
            rotation: 0.0,
            shift: [0.0; 2],
        }
    }
}

/// Everything a scene shows. A resource that [`RenderModule`](crate::RenderModule) keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneView {
    /// The size of the project's picture.
    pub size: [f32; 2],
    /// From back to front.
    pub sprites: Vec<Sprite>,
    /// Where the player looks.
    pub camera: Camera,
}

impl SceneView {
    /// The files of every image that is shown.
    pub fn images(&self) -> BTreeSet<&str> {
        let seen = self.sprites.iter().filter(|sprite| sprite.color[3] > 0.0);
        let paths = seen.map(|sprite| sprite.image.as_str());
        paths.filter(|path| !path.is_empty()).collect()
    }

    /// The list to draw. `image` finds an image and its size in pixels; those it does not find
    /// are left out.
    pub fn draw_list(&self, image: impl Fn(&str) -> Option<(TextureId, [u32; 2])>) -> DrawList {
        let seen = self.sprites.iter().filter(|sprite| sprite.color[3] > 0.0);
        let quads = seen.filter_map(|sprite| {
            let (texture, size) = image(&sprite.image)?;
            Some(self.camera.quad(self.size, sprite, texture, size))
        });
        DrawList {
            size: self.size,
            quads: quads.collect(),
            filter: None,
        }
    }
}

impl Camera {
    /// What a sprite looks like on a picture of `size`, with an image of so many pixels.
    pub fn quad(
        &self,
        size: [f32; 2],
        sprite: &Sprite,
        texture: TextureId,
        image: [u32; 2],
    ) -> Quad {
        let (space, transform) = self.place(size, sprite, image);
        let (rect, uv) = fit(sprite.fit, space, image.map(|side| side as f32));
        Quad {
            uv,
            color: sprite.color,
            transform,
            ..Quad::image(rect, texture)
        }
    }

    /// The box of a sprite as the author wrote it, and how it gets from there to a picture of
    /// `size`.
    pub fn place(&self, size: [f32; 2], sprite: &Sprite, image: [u32; 2]) -> (Rect, Transform) {
        let (picture, [w, h]) = (size, image.map(|side| side as f32));
        let size = match sprite.size.map(|side| side.max(0.0)) {
            [0.0, 0.0] => [w, h],
            [0.0, high] => [high * w / h, high],
            [wide, 0.0] => [wide, wide * h / w],
            size => size,
        };
        let space = Rect::new(sprite.position[0], sprite.position[1], size[0], size[1]);
        let middle = [space.x + space.w / 2.0, space.y + space.h / 2.0];
        let transform = Transform::translate(-middle[0], -middle[1])
            .then(Transform::scale(sprite.scale, sprite.scale))
            .then(Transform::rotate(sprite.rotation))
            .then(Transform::translate(middle[0], middle[1]))
            .then(self.seen(picture, sprite.parallax));
        (space, transform)
    }

    /// From the scene to the picture, for things that move so much with the camera.
    pub fn seen(&self, size: [f32; 2], parallax: [f32; 2]) -> Transform {
        let middle = size.map(|side| side / 2.0);
        let near = parallax.map(|part| part.clamp(-PARALLAX, PARALLAX));
        let looks = |axis: usize| middle[axis] + self.position[axis] * near[axis];
        let lands = |axis: usize| middle[axis] + self.shift[axis] * near[axis];
        let zoom = self.zoom.clamp(*ZOOM.start(), *ZOOM.end());
        Transform::translate(-looks(0), -looks(1))
            .then(Transform::scale(zoom, zoom))
            .then(Transform::rotate(-self.rotation))
            .then(Transform::translate(lands(0), lands(1)))
    }
}

/// The place of an image in its box, and the part of it that is seen.
pub fn fit(fit: Fit, space: Rect, [w, h]: [f32; 2]) -> (Rect, Rect) {
    if [w, h, space.w, space.h].iter().any(|side| *side <= 0.0) {
        return (Rect::new(space.x, space.y, 0.0, 0.0), Rect::FULL);
    }
    // How much of the box an image of the same height, and of the same width, takes.
    let (wide, high) = (space.h * w / h / space.w, space.w * h / w / space.h);
    match fit {
        Fit::Contain => {
            let (w, h) = (space.w * wide.min(1.0), space.h * high.min(1.0));
            let (x, y) = ((space.w - w) / 2.0, (space.h - h) / 2.0);
            (Rect::new(space.x + x, space.y + y, w, h), Rect::FULL)
        }
        Fit::Cover => {
            let (w, h) = (1.0 / wide.max(1.0), 1.0 / high.max(1.0));
            (space, Rect::new((1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h))
        }
        Fit::Stretch => (space, Rect::FULL),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite() -> Sprite {
        Sprite {
            object: None,
            layer: 0,
            image: "a".to_owned(),
            position: [100.0, 200.0],
            size: [400.0, 200.0],
            scale: 1.0,
            rotation: 0.0,
            fit: Fit::Stretch,
            color: [1.0; 4],
            parallax: [1.0; 2],
        }
    }

    /// Left upper and right lower corner on the picture of 1000x500, for an image of 200x200.
    fn corners(sprite: Sprite, camera: Camera) -> [[f32; 2]; 2] {
        let view = SceneView {
            size: [1000.0, 500.0],
            sprites: vec![sprite],
            camera,
        };
        let list = view.draw_list(|_| Some((TextureId(1), [200, 200])));
        assert_eq!(list.size, [1000.0, 500.0]);
        let Quad {
            rect, transform, ..
        } = list.quads[0];
        [
            transform.apply([rect.x, rect.y]),
            transform.apply([rect.x + rect.w, rect.y + rect.h]),
        ]
    }

    fn near(found: [[f32; 2]; 2], expected: [[f32; 2]; 2]) {
        let pairs = found.iter().flatten().zip(expected.iter().flatten());
        let close = pairs.into_iter().all(|(a, b)| (a - b).abs() < 1e-2);
        assert!(close, "{found:?} is not {expected:?}");
    }

    #[test]
    fn sprites_turn_and_grow_around_their_middle() {
        let still = Camera::default();
        near(corners(sprite(), still), [[100.0, 200.0], [500.0, 400.0]]);
        let large = Sprite {
            scale: 2.0,
            ..sprite()
        };
        near(corners(large, still), [[-100.0, 100.0], [700.0, 500.0]]);
        let turned = Sprite {
            rotation: 90.0,
            ..sprite()
        };
        near(corners(turned, still), [[400.0, 100.0], [200.0, 500.0]]);
    }

    #[test]
    fn a_box_without_a_size_takes_it_from_the_image() {
        for (size, expected) in [
            ([0.0, 0.0], [300.0, 400.0]),
            ([50.0, 0.0], [150.0, 250.0]),
            ([0.0, 80.0], [180.0, 280.0]),
            ([-9.0, 80.0], [180.0, 280.0]),
        ] {
            let sprite = Sprite { size, ..sprite() };
            near(
                corners(sprite, Camera::default()),
                [[100.0, 200.0], expected],
            );
        }
    }

    #[test]
    fn the_camera_moves_things_as_far_as_they_are_near() {
        let camera = Camera {
            position: [50.0, -20.0],
            zoom: 2.0,
            ..Camera::default()
        };
        // The first engine: middle + (place - middle - camera * parallax) * zoom.
        near(corners(sprite(), camera), [[-400.0, 190.0], [400.0, 590.0]]);
        let sky = Sprite {
            parallax: [0.5, 0.0],
            ..sprite()
        };
        near(
            corners(sky.clone(), camera),
            [[-350.0, 150.0], [450.0, 550.0]],
        );
        // A shaking picture is not farther off when the camera is near.
        let shaken = Camera {
            shift: [10.0, -4.0],
            ..camera
        };
        near(corners(sprite(), shaken), [[-390.0, 186.0], [410.0, 586.0]]);
        near(corners(sky, shaken), [[-345.0, 150.0], [455.0, 550.0]]);
        let turned = Camera {
            rotation: 90.0,
            ..Camera::default()
        };
        // (100, 200) is (-400, -50) from the middle; a quarter to the left makes (-50, 400).
        near(corners(sprite(), turned), [[450.0, 650.0], [650.0, 250.0]]);
        let wild = Camera {
            zoom: 1e9,
            ..Camera::default()
        };
        near(
            corners(sprite(), wild),
            [[-3500.0, -250.0], [500.0, 1750.0]],
        );
    }

    #[test]
    fn images_fill_their_box() {
        let space = Rect::new(10.0, 20.0, 400.0, 200.0);
        let part = |x, y, w, h| Rect::new(x, y, w, h);
        for (how, image, expected) in [
            (Fit::Stretch, [1.0, 9.0], (space, Rect::FULL)),
            (
                Fit::Contain,
                [100.0, 100.0],
                (part(110.0, 20.0, 200.0, 200.0), Rect::FULL),
            ),
            (
                Fit::Contain,
                [400.0, 100.0],
                (part(10.0, 70.0, 400.0, 100.0), Rect::FULL),
            ),
            (Fit::Contain, [200.0, 100.0], (space, Rect::FULL)),
            (
                Fit::Cover,
                [100.0, 100.0],
                (space, part(0.0, 0.25, 1.0, 0.5)),
            ),
            (
                Fit::Cover,
                [400.0, 100.0],
                (space, part(0.25, 0.0, 0.5, 1.0)),
            ),
            (Fit::Cover, [200.0, 100.0], (space, Rect::FULL)),
        ] {
            assert_eq!(fit(how, space, image), expected, "{how:?} {image:?}");
        }
    }

    #[test]
    fn images_that_are_not_there_are_left_out() {
        let other = Sprite {
            image: "b".to_owned(),
            ..sprite()
        };
        let view = SceneView {
            size: [10.0, 10.0],
            sprites: vec![sprite(), other, sprite()],
            camera: Camera::default(),
        };
        assert_eq!(view.images(), ["a", "b"].into());
        let list = view.draw_list(|path| (path == "b").then_some((TextureId(3), [1, 1])));
        assert_eq!(list.quads.len(), 1);
        assert_eq!(list.quads[0].texture, Some(TextureId(3)));
        let wide = Sprite {
            fit: Fit::Cover,
            color: [0.1, 0.2, 0.3, 0.4],
            ..sprite()
        };
        let view = SceneView {
            sprites: vec![wide],
            ..view
        };
        let quad = &view.draw_list(|_| Some((TextureId(3), [1, 1]))).quads[0];
        assert_eq!(quad.uv, Rect::new(0.0, 0.25, 1.0, 0.5));
        assert_eq!(quad.color, [0.1, 0.2, 0.3, 0.4]);
    }
}

/// Red, green, blue and alpha from 0 to 1, as sRGB and not multiplied by alpha.
pub type Color = [f32; 4];

/// Reads `#rrggbb` or `#rrggbbaa`.
pub fn color(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#')?;
    let part = |at: usize| {
        let part = digits.get(at..at + 2)?;
        Some(f32::from(u8::from_str_radix(part, 16).ok()?) / 255.0)
    };
    let alpha = if digits.len() == 6 { 1.0 } else { part(6)? };
    (digits.len() <= 8).then_some([part(0)?, part(2)?, part(4)?, alpha])
}

/// An image the renderer holds. Whoever loads images gives out the numbers.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TextureId(pub u64);

/// A rectangle by its left upper corner and size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Upper edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// The whole of an image, in parts of its size.
    pub const FULL: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

    /// A rectangle by its left upper corner and size.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Whether a point is inside; the right and lower edges are not.
    pub fn contains(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Moves points: `x' = a*x + c*y + e`, `y' = b*x + d*y + f`, for `[a, b, c, d, e, f]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub [f32; 6]);

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    /// Moves nothing.
    pub const IDENTITY: Transform = Transform([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// Moves by a distance.
    pub const fn translate(x: f32, y: f32) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, x, y])
    }

    /// Scales around the origin.
    pub const fn scale(x: f32, y: f32) -> Self {
        Self([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    /// Turns around the origin, clockwise on the screen.
    pub fn rotate(degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self([cos, sin, -sin, cos, 0.0, 0.0])
    }

    /// This one first, then `next`.
    #[must_use]
    pub fn then(self, next: Transform) -> Self {
        let ([a, b, c, d, e, f], [na, nb, nc, nd, ne, nf]) = (self.0, next.0);
        Self([
            a * na + b * nc,
            a * nb + b * nd,
            c * na + d * nc,
            c * nb + d * nd,
            e * na + f * nc + ne,
            e * nb + f * nd + nf,
        ])
    }

    /// Where a point goes.
    pub fn apply(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, e, f] = self.0;
        [a * x + c * y + e, b * x + d * y + f]
    }

    /// Where a point comes from; `None` when everything lands on one line.
    pub fn back(&self, [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [a, b, c, d, e, f] = self.0;
        let (x, y, area) = (x - e, y - f, a * d - b * c);
        let from = [(d * x - c * y) / area, (a * y - b * x) / area];
        from.iter().all(|side| side.is_finite()).then_some(from)
    }
}

/// How a rectangle is mixed with what is below it.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Blend {
    /// Covers it as far as it is opaque.
    #[default]
    Normal,
    /// Adds its light.
    Add,
    /// Darkens it.
    Multiply,
}

/// An image or a plain colour on a rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    /// Its place before `transform`.
    pub rect: Rect,
    /// Turns, scales and moves it.
    pub transform: Transform,
    /// The image; without one only `color` is drawn.
    pub texture: Option<TextureId>,
    /// The part of the image, in parts of its size.
    pub uv: Rect,
    /// Multiplies the image.
    pub color: Color,
    /// How it is mixed with what is below.
    pub blend: Blend,
    /// Nothing outside of this is drawn.
    pub clip: Option<Rect>,
    /// How far its corners are rounded.
    pub radius: f32,
    /// Draws only a frame so wide along the inside of its edge; with 0 all of it is drawn.
    pub ring: f32,
}

impl Quad {
    /// A rectangle of one colour.
    pub fn plain(rect: Rect, color: Color) -> Self {
        Self {
            rect,
            transform: Transform::IDENTITY,
            texture: None,
            uv: Rect::FULL,
            color,
            blend: Blend::Normal,
            clip: None,
            radius: 0.0,
            ring: 0.0,
        }
    }

    /// A whole image.
    pub fn image(rect: Rect, texture: TextureId) -> Self {
        Self {
            texture: Some(texture),
            ..Self::plain(rect, [1.0; 4])
        }
    }
}

/// A piece of an image that is filled bit by bit, such as one full of letters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagePart {
    /// The image; the first part makes it, clear everywhere else.
    pub image: TextureId,
    /// Width and height of the image. They never change.
    pub image_size: [u32; 2],
    /// Left upper corner of the part.
    pub at: [u32; 2],
    /// Width and height of the part.
    pub size: [u32; 2],
    /// Red, green, blue and alpha of each pixel of the part, row by row, multiplied by alpha.
    pub rgba: Vec<u8>,
}

/// Changes the colours of a whole picture and makes it less sharp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    /// How much of the colours is lost, from 0 to 1.
    pub gray: f32,
    /// How much it looks like an old photograph, from 0 to 1.
    pub sepia: f32,
    /// 1 changes nothing, 0 is black.
    pub brightness: f32,
    /// 1 changes nothing, 0 is all the same grey.
    pub contrast: f32,
    /// How far every point is spread, in pixels of the project's picture.
    pub blur: f32,
}

impl Default for Filter {
    fn default() -> Self {
        Self::NONE
    }
}

impl Filter {
    /// Changes nothing.
    pub const NONE: Self = Self {
        gray: 0.0,
        sepia: 0.0,
        brightness: 1.0,
        contrast: 1.0,
        blur: 0.0,
    };

    /// So far on the way from this one to another, from 0 to 1.
    #[must_use]
    pub fn toward(self, to: Self, part: f32) -> Self {
        let mix = |from: f32, to: f32| from + (to - from) * part;
        Self {
            gray: mix(self.gray, to.gray),
            sepia: mix(self.sepia, to.sepia),
            brightness: mix(self.brightness, to.brightness),
            contrast: mix(self.contrast, to.contrast),
            blur: mix(self.blur, to.blur),
        }
    }
}

/// What one frame shows, from back to front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawList {
    /// The size of the project's picture.
    pub size: [f32; 2],
    /// Drawn in this order.
    pub quads: Vec<Quad>,
    /// What the first quads, so many of them, are seen through. The others are over it.
    pub filter: Option<(Filter, usize)>,
}

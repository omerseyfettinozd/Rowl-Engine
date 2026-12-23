use crate::draw::Rect;

/// Where the picture of the project is in a window: as large as fits, in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// The picture in pixels of the window. The rest is black.
    pub area: Rect,
    /// Pixels of the window per pixel of the project.
    pub scale: f32,
}

impl Viewport {
    /// `None` when there is nothing to see: a minimised window or a project without a
    /// usable size.
    pub fn fit(size: [f32; 2], window: [f32; 2]) -> Option<Self> {
        let usable = |[w, h]: [f32; 2]| w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0;
        if !usable(size) || !usable(window) {
            return None;
        }
        let scale = (window[0] / size[0]).min(window[1] / size[1]);
        let (w, h) = (size[0] * scale, size[1] * scale);
        // Sizes at the ends of what numbers can hold.
        if !usable([w, h]) || !scale.is_normal() {
            return None;
        }
        Some(Self {
            // It begins at a whole pixel, so that letters are as sharp as they can be.
            area: Rect::new(
                ((window[0] - w) / 2.0).round(),
                ((window[1] - h) / 2.0).round(),
                w,
                h,
            ),
            scale,
        })
    }

    /// A point of the window in the picture; outside of the picture as well, for drags that
    /// leave it.
    pub fn to_picture(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            (x - self.area.x) / self.scale,
            (y - self.area.y) / self.scale,
        ]
    }
}

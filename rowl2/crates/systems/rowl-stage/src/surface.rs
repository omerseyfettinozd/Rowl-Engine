use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use rowl_frame::DrawList;
use rowl_platform::window::Window;
use rowl_render::{Gpu, GpuWish, Painter, Picture, RenderError, Screen, Shown};

/// Where a game is played: a window, or a place in another program.
pub trait Surface {
    /// Width and height in pixels.
    fn size(&self) -> [u32; 2];
    /// How many pixels a point has.
    fn scale(&self) -> f64;
    /// It is held in a hand. The letters of a game that was made for a large screen are too small on
    /// it then.
    fn held(&self) -> bool {
        cfg!(any(target_os = "android", target_os = "ios"))
    }
    /// Asks for [`Player::draw`](crate::Player::draw).
    fn redraw(&self);
    /// Nothing else is on the screen.
    fn fullscreen(&self) -> bool;
    /// Fills the screen, or stops it.
    fn set_fullscreen(&self, on: bool);
    /// Comes right before a picture is shown.
    fn before_show(&self) {}
    /// Opens the graphics card.
    fn open(&self, wish: &GpuWish) -> Result<(Gpu, Canvas), RenderError>;
    /// Something to draw on again, after the system took it away.
    fn again(&self, gpu: &Gpu) -> Result<Canvas, RenderError>;
}

impl Surface for Window {
    fn size(&self) -> [u32; 2] {
        self.size()
    }

    fn scale(&self) -> f64 {
        self.scale()
    }

    fn redraw(&self) {
        self.redraw();
    }

    fn fullscreen(&self) -> bool {
        self.fullscreen()
    }

    fn set_fullscreen(&self, on: bool) {
        self.set_fullscreen(on);
    }

    fn before_show(&self) {
        self.before_show();
    }

    fn open(&self, wish: &GpuWish) -> Result<(Gpu, Canvas), RenderError> {
        let opening = Gpu::for_window(self.handle(), self.size(), wish);
        let (gpu, screen) = pollster::block_on(opening)?;
        Ok((gpu, Canvas::Screen(screen)))
    }

    fn again(&self, gpu: &Gpu) -> Result<Canvas, RenderError> {
        gpu.screen(self.handle(), self.size()).map(Canvas::Screen)
    }
}

/// A picture that is shown by somebody else.
#[derive(Clone, Default)]
pub struct Frame {
    /// Goes up with every picture; 0 is none.
    pub number: u64,
    /// Width and height.
    pub size: [u32; 2],
    /// Row by row from the top, four bytes each: red, green, blue, and how solid it is.
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame")
            .field("number", &self.number)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// The newest picture of a game, for another thread.
#[derive(Clone, Debug, Default)]
pub struct Sheet(Arc<Mutex<Frame>>);

impl Sheet {
    /// Looks at the newest picture; nothing new comes until that is over.
    pub fn look<T>(&self, look: impl FnOnce(&Frame) -> T) -> T {
        look(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Takes the picture away; the next one has a number of its own all the same.
    pub fn clear(&self) {
        let mut frame = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (frame.size, frame.rgba) = ([0, 0], Vec::new());
    }

    fn put(&self, size: [u32; 2], rgba: Vec<u8>) {
        let mut frame = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        frame.number += 1;
        (frame.size, frame.rgba) = (size, rgba);
    }
}

/// What pictures are drawn on.
pub enum Canvas {
    /// The inside of a window.
    Screen(Screen),
    /// The memory of this program.
    Memory {
        /// Width and height of the next picture.
        size: [u32; 2],
        /// Kept from one picture to the next while its size stays.
        picture: Option<([u32; 2], Picture)>,
        /// Where the pictures go.
        sheet: Sheet,
    },
}

impl fmt::Debug for Canvas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Canvas")
            .field("size", &self.size())
            .finish_non_exhaustive()
    }
}

impl Canvas {
    /// The graphics card, for pictures that go to a sheet.
    pub fn open_memory(size: [u32; 2], sheet: Sheet) -> Result<(Gpu, Self), RenderError> {
        let gpu = pollster::block_on(Gpu::without_window())?;
        Ok((gpu, Self::memory(size, sheet)))
    }

    /// Pictures of `size` that go to a sheet.
    pub fn memory(size: [u32; 2], sheet: Sheet) -> Self {
        Self::Memory {
            size,
            picture: None,
            sheet,
        }
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        match self {
            Self::Screen(screen) => screen.size(),
            Self::Memory { size, .. } => *size,
        }
    }

    pub(crate) fn resize(&mut self, gpu: &Gpu, new: [u32; 2]) {
        match self {
            Self::Screen(screen) => screen.resize(gpu, new),
            Self::Memory { size, .. } => *size = new,
        }
    }

    pub(crate) fn show(
        &mut self,
        gpu: &Gpu,
        painter: &mut Painter,
        list: &DrawList,
        before: impl FnOnce(),
    ) -> Result<Shown, RenderError> {
        let (size, picture, sheet) = match self {
            Self::Screen(screen) => return painter.show(gpu, screen, list, before),
            Self::Memory {
                size,
                picture,
                sheet,
            } => (*size, picture, sheet),
        };
        let picture = match picture {
            Some((known, picture)) if *known == size => picture,
            _ => &mut picture.insert((size, Picture::new(gpu, size)?)).1,
        };
        let painted = painter.paint(gpu, picture, list);
        let rgba = picture.read(gpu)?;
        before();
        sheet.put(size, rgba);
        Ok(Shown::Now(painted))
    }
}

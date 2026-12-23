use std::fmt;

/// Why something could not be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum RenderError {
    /// There is no usable graphics card or driver.
    NoGpu(String),
    /// An image with no pixels, too many, or another number than its size says.
    BadImage {
        /// Its width.
        width: u32,
        /// Its height.
        height: u32,
        /// Longest side the graphics card takes.
        most: u32,
    },
    /// The window has to be opened anew with [`Gpu::screen`](crate::Gpu::screen).
    ScreenLost,
    /// The picture could not be read back.
    Read(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoGpu(why) => write!(f, "no usable graphics card: {why}"),
            Self::BadImage {
                width,
                height,
                most,
            } => write!(
                f,
                "an image of {width}x{height} cannot be used: it needs 1 to {most} pixels a side \
                 and four bytes for each pixel"
            ),
            Self::ScreenLost => f.write_str("the window cannot be drawn on any more"),
            Self::Read(why) => write!(f, "the picture could not be read back: {why}"),
        }
    }
}

impl std::error::Error for RenderError {}

//! rav1d behind a safe face. The only file of this crate with unsafe code.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::ptr::NonNull;

use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::headers::{
    DAV1D_PIXEL_LAYOUT_I400, DAV1D_PIXEL_LAYOUT_I420, DAV1D_PIXEL_LAYOUT_I422,
};
use rav1d::include::dav1d::picture::Dav1dPicture;

use crate::colors::{Colors, Plane, Planes};

/// `-EAGAIN` as rav1d takes it from the C library of the system.
#[cfg(any(target_os = "macos", target_os = "ios"))]
const LATER: i32 = -35;
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
const LATER: i32 = -11;

/// Unpacks the pictures of one video, one after the other.
pub(crate) struct Decoder {
    context: Option<Dav1dContext>,
}

// SAFETY: the context is an `Arc` of rav1d that locks what its own threads share, and only `&mut`
// reaches it here.
unsafe impl Send for Decoder {}

/// A picture that belongs to rav1d.
pub(crate) struct Unpacked(Dav1dPicture);

impl Decoder {
    pub(crate) fn new(threads: usize, most: [u32; 2]) -> Result<Self, String> {
        let mut settings = MaybeUninit::<Dav1dSettings>::uninit();
        // SAFETY: the pointer is valid for a write, which fills all of it.
        let mut settings = unsafe {
            rav1d::src::lib::dav1d_default_settings(NonNull::from(&mut settings).cast());
            settings.assume_init()
        };
        settings.n_threads = threads.clamp(1, 16) as i32;
        // Nobody waits long for the first picture.
        settings.max_frame_delay = threads.clamp(1, 3) as i32;
        // A small file may tell of a huge picture. A bit more than told is for the edges.
        settings.frame_size_limit = most[0].next_multiple_of(128) * most[1].next_multiple_of(128);
        let mut context = None;
        // SAFETY: both pointers are valid during the call.
        let result = unsafe {
            rav1d::src::lib::dav1d_open(
                Some(NonNull::from(&mut context)),
                Some(NonNull::from(&mut settings)),
            )
        };
        match context {
            Some(context) if result.0 == 0 => Ok(Self {
                context: Some(context),
            }),
            _ => Err(format!("the decoder did not start ({})", result.0)),
        }
    }

    /// Takes a packet, or `false` when a picture has to be taken out first.
    pub(crate) fn feed(&mut self, packet: &[u8], time: i64) -> Result<bool, String> {
        let mut data = Dav1dData::default();
        let to = NonNull::from(&mut data);
        // SAFETY: the decoder makes as much room as was asked for and tells where. What it did not
        // take of it is given back.
        let result = unsafe {
            let room = rav1d::src::lib::dav1d_data_create(Some(to), packet.len());
            let Some(room) = NonNull::new(room) else {
                return Err("there is no memory for it".to_owned());
            };
            room.copy_from_nonoverlapping(NonNull::from(packet).cast(), packet.len());
            (*to.as_ptr()).m.timestamp = time;
            let result = rav1d::src::lib::dav1d_send_data(self.context, Some(to));
            rav1d::src::lib::dav1d_data_unref(Some(to));
            result.0
        };
        match result {
            0 => Ok(true),
            LATER => Ok(false),
            error => Err(format!("a picture is broken ({error})")),
        }
    }

    /// The next picture, if it is there.
    pub(crate) fn take(&mut self) -> Result<Option<Unpacked>, String> {
        let mut picture = Dav1dPicture::default();
        // SAFETY: the pointer is valid during the call.
        let result = unsafe {
            rav1d::src::lib::dav1d_get_picture(self.context, Some(NonNull::from(&mut picture)))
        };
        match result.0 {
            0 => Ok(Some(Unpacked(picture))),
            LATER => Ok(None),
            error => Err(format!("a picture is broken ({error})")),
        }
    }

    /// Forgets everything; the next packet is one to begin with.
    pub(crate) fn flush(&mut self) {
        if let Some(context) = self.context {
            // SAFETY: the context is open.
            unsafe { rav1d::src::lib::dav1d_flush(context) };
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: opened by `dav1d_open` and closed only here.
        unsafe { rav1d::src::lib::dav1d_close(Some(NonNull::from(&mut self.context))) };
    }
}

impl Unpacked {
    /// The time that came with its packet.
    pub(crate) fn time(&self) -> i64 {
        self.0.m.timestamp
    }

    pub(crate) fn planes(&self) -> Option<Planes<'_>> {
        let own = &self.0;
        let size = [own.p.w, own.p.h].map(|side| usize::try_from(side).unwrap_or(0));
        let bits = u32::try_from(own.p.bpc).ok()?;
        let wide = if bits == 8 { 1 } else { 2 };
        let plane = |data: Option<NonNull<c_void>>, stride: isize, size: [usize; 2]| {
            // Pictures that stand on their heads do not come from this decoder.
            let stride = usize::try_from(stride).ok()?;
            let length = stride * size[1].checked_sub(1)? + size[0] * wide;
            // SAFETY: the picture has so many rows of so many bytes, and nobody writes to it as
            // long as it is not given back, which only `drop` does.
            let bytes = unsafe { std::slice::from_raw_parts(data?.as_ptr().cast(), length) };
            Some(Plane { bytes, stride })
        };
        let half = match own.p.layout {
            DAV1D_PIXEL_LAYOUT_I400 => None,
            DAV1D_PIXEL_LAYOUT_I420 => Some([true, true]),
            DAV1D_PIXEL_LAYOUT_I422 => Some([true, false]),
            _ => Some([false, false]),
        };
        let tint = match half {
            None => None,
            Some(half) => {
                let side = |at: usize| match half[at] {
                    true => size[at].div_ceil(2),
                    false => size[at],
                };
                let small = [side(0), side(1)];
                let blue = plane(own.data[1], own.stride[1], small)?;
                let red = plane(own.data[2], own.stride[1], small)?;
                Some(([blue, red], half))
            }
        };
        // SAFETY: the picture holds its header as long as it is there.
        let header = unsafe { own.seq_hdr?.as_ref() };
        Some(Planes {
            size,
            bits,
            bright: plane(own.data[0], own.stride[0], size)?,
            tint,
            colors: Colors::of(header.mtrx, header.color_range != 0, size[1] as u32),
        })
    }
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        // SAFETY: it came from `dav1d_get_picture` and is given back only here.
        unsafe { rav1d::src::lib::dav1d_picture_unref(Some(NonNull::from(&mut self.0))) };
    }
}

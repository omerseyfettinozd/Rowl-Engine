//! libopus behind a safe face. The only file of this crate with unsafe code.
#![allow(unsafe_code)]

use std::ffi::c_int;
use std::ptr::NonNull;

/// Opus files always play at this rate.
pub(crate) const RATE: u32 = 48_000;
/// Frames of the longest packet: 120 ms.
const LONGEST: usize = 5760;

/// Decodes the packets of one stream to stereo.
pub(crate) struct Opus {
    state: NonNull<opusic_sys::OpusDecoder>,
    frames: Vec<f32>,
}

// SAFETY: the state belongs to this value alone, and libopus keeps nothing by thread.
unsafe impl Send for Opus {}

impl Opus {
    pub(crate) fn new() -> Option<Self> {
        let mut error = opusic_sys::OPUS_OK;
        // SAFETY: rate and channels are among those that the function allows, and `error` lives
        // through the call.
        let state = unsafe { opusic_sys::opus_decoder_create(RATE as i32, 2, &raw mut error) };
        let state = NonNull::new(state)?;
        Some(Self {
            state,
            frames: vec![0.0; LONGEST * 2],
        })
    }

    /// The sound of a packet, left and right by turns; `None` when it is broken.
    pub(crate) fn decode(&mut self, packet: &[u8]) -> Option<&[f32]> {
        let length = i32::try_from(packet.len())
            .ok()
            .filter(|length| *length > 0)?;
        // SAFETY: the state is alive until `drop`, `packet` has `length` bytes, and `frames` has
        // room for `LONGEST` frames of two channels.
        let count = unsafe {
            opusic_sys::opus_decode_float(
                self.state.as_ptr(),
                packet.as_ptr(),
                length,
                self.frames.as_mut_ptr(),
                LONGEST as c_int,
                0,
            )
        };
        let count = usize::try_from(count).ok()?;
        self.frames.get(..count * 2)
    }

    /// Forgets what came before, as after a jump.
    pub(crate) fn reset(&mut self) {
        // SAFETY: the state is alive, and this request takes no more arguments.
        unsafe { opusic_sys::opus_decoder_ctl(self.state.as_ptr(), opusic_sys::OPUS_RESET_STATE) };
    }
}

impl Drop for Opus {
    fn drop(&mut self) {
        // SAFETY: made by `opus_decoder_create` and given back only here.
        unsafe { opusic_sys::opus_decoder_destroy(self.state.as_ptr()) };
    }
}

//! What is in a file.

use std::fmt;
use std::io::Cursor;
use std::ops::Range;

use matroska_demuxer::{Frame, MatroskaFile, TrackType};

/// The longest side of a picture.
const MOST: u64 = 4096;
/// The tag that tells that the lower half of each picture is how solid the upper one is.
const ALPHA: &str = "ROWL_ALPHA";

/// Whether a file with this name is a video.
pub fn is_video(name: &str) -> bool {
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    ["webm", "mkv"]
        .iter()
        .any(|own| end.eq_ignore_ascii_case(own))
}

/// Some bytes that belong together.
pub(crate) struct Packet {
    /// Seconds from the beginning.
    pub at: f64,
    /// It can be read without those before.
    pub key: bool,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub bytes: Range<usize>,
}

/// A video that was opened, but not unpacked.
pub struct Film {
    /// Width and height as it is seen.
    pub size: [u32; 2],
    /// How long it is.
    pub seconds: f64,
    /// Something can be seen behind it.
    pub clear: bool,
    /// There is a sound in the same file.
    pub sound: bool,
    pub(crate) packets: Vec<Packet>,
    /// When the pictures are seen, in their order.
    pub(crate) times: Vec<f64>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) bytes: Vec<u8>,
    /// All of it, for a browser.
    #[cfg(target_arch = "wasm32")]
    pub(crate) file: Vec<u8>,
}

impl fmt::Debug for Film {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Film")
            .field("size", &self.size)
            .field("seconds", &self.seconds)
            .field("clear", &self.clear)
            .field("sound", &self.sound)
            .finish_non_exhaustive()
    }
}

impl Film {
    /// Reads the content of a file.
    pub fn open(file: &[u8]) -> Result<Self, String> {
        let mut reader =
            MatroskaFile::open(Cursor::new(file)).map_err(|error| error.to_string())?;
        let mut tracks = reader.tracks().iter();
        let track = tracks.find(|track| track.track_type() == TrackType::Video);
        let track = track.ok_or("there is no video in it")?;
        if track.codec_id() != "V_AV1" {
            let codec = track.codec_id().trim_start_matches("V_");
            return Err(format!("it is a video of the kind {codec}, not AV1"));
        }
        if track.content_encodings().is_some_and(|all| !all.is_empty()) {
            return Err("its pictures are packed twice".to_owned());
        }
        let video = track
            .video()
            .ok_or("the size of its pictures is not known")?;
        let whole = [video.pixel_width().get(), video.pixel_height().get()];
        if whole.iter().any(|side| *side > 2 * MOST) {
            return Err(format!("{}x{} is too large", whole[0], whole[1]));
        }
        let number = track.track_number().get();
        let sound = reader
            .tracks()
            .iter()
            .any(|track| track.track_type() == TrackType::Audio);
        let tags = reader.tags().unwrap_or_default().iter();
        let clear = tags
            .flat_map(|tag| tag.simple_tags())
            .any(|tag| tag.name().eq_ignore_ascii_case(ALPHA) && tag.string() == Some("below"));
        let size = [whole[0] as u32, whole[1] as u32 / if clear { 2 } else { 1 }];
        if size
            .iter()
            .any(|side| *side == 0 || u64::from(*side) > MOST)
        {
            return Err(format!("{}x{} is no size for a video", size[0], size[1]));
        }
        let scale = reader.info().timestamp_scale().get() as f64 / 1e9;
        let told = reader.info().duration().map(|long| long * scale);

        let (mut packets, mut bytes) = (Vec::new(), Vec::new());
        let mut frame = Frame::default();
        // A file that ends early shows what there is of it.
        while matches!(reader.next_frame(&mut frame), Ok(true)) {
            if frame.track != number || frame.data.is_empty() {
                continue;
            }
            let from = bytes.len();
            bytes.append(&mut frame.data);
            packets.push(Packet {
                at: frame.timestamp as f64 * scale,
                key: frame.is_keyframe.unwrap_or(packets.is_empty()),
                bytes: from..bytes.len(),
            });
        }
        // Whatever is told of it, nothing can be shown without the first one.
        packets
            .first_mut()
            .ok_or("there are no pictures in it")?
            .key = true;
        let mut times: Vec<f64> = packets.iter().map(|packet| packet.at).collect();
        times.sort_by(f64::total_cmp);
        let last = times[times.len() - 1];
        let step = match times.len() {
            1 => 1.0 / 30.0,
            all => (last - times[0]) / (all - 1) as f64,
        };
        let least = last + step.max(0.001);
        let seconds = told.filter(|told| told.is_finite()).unwrap_or(0.0);
        Ok(Self {
            size,
            // The sound may be longer, but a gap at the end would be seen when it begins again.
            seconds: match sound {
                true => seconds.clamp(least, least + 1.0),
                false => least,
            },
            clear,
            sound,
            packets,
            times,
            bytes,
            #[cfg(target_arch = "wasm32")]
            file: file.to_vec(),
        })
    }

    /// Until when the picture is seen that begins at a time.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn end(&self, at: f64) -> f64 {
        let next = self.times.partition_point(|time| *time <= at + 1e-6);
        self.times.get(next).copied().unwrap_or(self.seconds)
    }

    /// The packet to begin with for what is seen at a time.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn key_before(&self, time: f64) -> usize {
        let before = self.packets.iter();
        before
            .enumerate()
            .filter(|(_, packet)| packet.key && packet.at <= time + 1e-6)
            .map(|(at, _)| at)
            .next_back()
            .unwrap_or(0)
    }
}

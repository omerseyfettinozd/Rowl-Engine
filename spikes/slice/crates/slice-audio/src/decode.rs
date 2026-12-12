//! Vorbis (lewton) decoding on a background thread plus linear resampling.
//! Music is decoded packet by packet into a lock-free ring; the whole file
//! is never decoded into PCM, so memory does not grow with file duration.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lewton::inside_ogg::OggStreamReader;

/// One Vorbis stream over in-memory compressed bytes. Compressed size is
/// bounded by the file size; decoded PCM is produced packet by packet.
pub struct VorbisSource {
    reader: OggStreamReader<Cursor<Arc<[u8]>>>,
    bytes: Arc<[u8]>,
    src_sr: u32,
    src_ch: usize,
}

impl VorbisSource {
    pub fn open(bytes: Arc<[u8]>) -> Result<Self, String> {
        let reader = OggStreamReader::new(Cursor::new(bytes.clone()))
            .map_err(|e| format!("ogg değil / Vorbis açılamadı: {e}"))?;
        let src_ch = reader.ident_hdr.audio_channels as usize;
        let src_sr = reader.ident_hdr.audio_sample_rate;
        if src_ch == 0 || src_sr == 0 {
            return Err("Vorbis başlığı bozuk: kanal ya da örnekleme hızı sıfır".to_string());
        }
        Ok(Self { reader, bytes, src_sr, src_ch })
    }

    pub fn src_sr(&self) -> u32 {
        self.src_sr
    }

    /// Restart from the beginning. Used for seamless looping: reopening the
    /// reader avoids the empty-packet spin that `seek_absgp_pg(0)` caused
    /// in the K6 spike (see spikes/audio/MEASURE.md).
    pub fn reset(&mut self) -> Result<(), String> {
        self.reader = OggStreamReader::new(Cursor::new(self.bytes.clone()))
            .map_err(|e| format!("Vorbis döngüde yeniden açılamadı: {e}"))?;
        Ok(())
    }

    /// Decode one packet to interleaved stereo f32 at the source rate.
    pub fn next_packet_stereo(&mut self) -> Result<Option<Vec<f32>>, String> {
        match self.reader.read_dec_packet_itl() {
            Ok(Some(p)) => {
                let mut out = Vec::with_capacity(p.len() / self.src_ch * 2);
                for frame in p.chunks(self.src_ch) {
                    let l = frame[0] as f32 / 32768.0;
                    let r = if self.src_ch > 1 { frame[1] as f32 / 32768.0 } else { l };
                    out.push(l);
                    out.push(r);
                }
                Ok(Some(out))
            }
            Ok(None) => Ok(None),
            Err(e) => Err(format!("Vorbis çözme hatası: {e}")),
        }
    }
}

/// Stateful linear resampler for interleaved stereo. Keeps the last source
/// frames and a fractional read cursor, so it works across packet borders.
pub struct LinearResampler {
    ratio: f64,
    buf: Vec<f32>,
    base: u64,
    cursor: f64,
}

impl LinearResampler {
    pub fn new(src_sr: u32, dst_sr: u32) -> Self {
        let ratio = if dst_sr == 0 { 1.0 } else { src_sr as f64 / dst_sr as f64 };
        Self { ratio: ratio.max(f64::MIN_POSITIVE), buf: Vec::new(), base: 0, cursor: 0.0 }
    }

    pub fn push_stereo(&mut self, s: &[f32]) {
        self.buf.extend_from_slice(s);
    }

    /// Append resampled stereo frames to `out`. With `flush` true the final
    /// held frame is emitted too (end of stream), then filling stops.
    pub fn fill(&mut self, out: &mut Vec<f32>, flush: bool) {
        loop {
            let rel = self.cursor - self.base as f64;
            if rel < 0.0 {
                self.cursor = self.base as f64;
                continue;
            }
            let idx = rel.floor() as usize;
            let frames = self.buf.len() / 2;
            if idx >= frames {
                break;
            }
            if idx + 1 >= frames && !flush {
                break;
            }
            let frac = (rel - idx as f64) as f32;
            let i0 = idx * 2;
            let (al, ar) = (self.buf[i0], self.buf[i0 + 1]);
            let (nl, nr) = if idx + 1 < frames {
                (self.buf[i0 + 2], self.buf[i0 + 3])
            } else {
                (al, ar)
            };
            out.push(al + (nl - al) * frac);
            out.push(ar + (nr - ar) * frac);
            self.cursor += self.ratio;
            if idx >= 4096 {
                self.buf.drain(..idx * 2);
                self.base += idx as u64;
            }
        }
    }
}

fn flush_ring(prod: &mut rtrb::Producer<f32>, pending: &mut Vec<f32>) {
    let n = pending.len().min(prod.slots());
    if n == 0 {
        return;
    }
    if let Ok(mut chunk) = prod.write_chunk(n) {
        let (a, b) = chunk.as_mut_slices();
        let k = a.len();
        for (d, s) in a.iter_mut().zip(&pending[..k]) {
            *d = *s;
        }
        for (d, s) in b.iter_mut().zip(&pending[k..n]) {
            *d = *s;
        }
        chunk.commit_all();
    }
    pending.drain(..n);
}

/// Decode a whole short clip (sfx) to stereo at `dst_sr`.
pub fn decode_clip(bytes: Arc<[u8]>, dst_sr: u32) -> Result<Arc<[f32]>, String> {
    let mut src = VorbisSource::open(bytes)?;
    let mut rs = LinearResampler::new(src.src_sr(), dst_sr);
    let mut out: Vec<f32> = Vec::new();
    while let Some(p) = src.next_packet_stereo()? {
        rs.push_stereo(&p);
        rs.fill(&mut out, false);
    }
    rs.fill(&mut out, true);
    Ok(out.into())
}

/// Open a music stream: headers and the first packet are decoded on the
/// calling thread so `apply` returns with data already in the ring; the
/// rest is decoded on a detached background thread. The ring holds about
/// one second of stereo PCM regardless of file length. `finished` is set
/// when a non-looping stream reaches its end.
pub fn open_music_stream(
    bytes: Arc<[u8]>,
    looped: bool,
    dst_sr: u32,
    finished: Arc<AtomicBool>,
) -> Result<rtrb::Consumer<f32>, String> {
    let mut source = VorbisSource::open(bytes)?;
    let capacity = (dst_sr as usize * 2).max(8192);
    let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(capacity);
    let mut rs = LinearResampler::new(source.src_sr(), dst_sr);
    let mut pending: Vec<f32> = Vec::new();
    match source.next_packet_stereo()? {
        Some(p) => {
            rs.push_stereo(&p);
            rs.fill(&mut pending, false);
        }
        None => return Err("müzik dosyasında ses paketi yok".to_string()),
    }
    flush_ring(&mut prod, &mut pending);
    std::thread::spawn(move || {
        let mut live = true;
        loop {
            flush_ring(&mut prod, &mut pending);
            if prod.is_abandoned() {
                break;
            }
            if !pending.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            if !live {
                break;
            }
            match source.next_packet_stereo() {
                Ok(Some(p)) => {
                    rs.push_stereo(&p);
                    rs.fill(&mut pending, false);
                }
                Ok(None) => {
                    if looped {
                        if source.reset().is_err() {
                            break;
                        }
                    } else {
                        live = false;
                        rs.fill(&mut pending, true);
                    }
                }
                Err(_) => {
                    live = false;
                    rs.fill(&mut pending, true);
                }
            }
        }
        finished.store(true, Ordering::SeqCst);
    });
    Ok(cons)
}

//! Ogg Opus akış çözücü: `ogg` (kap) + iki çözücü arka ucu.
//! - varsayılan (`libopus` özelliği): libopus (C, BSD-3; opusic-sys kaynağı statik derler)
//! - ROWL_OPUS=rust ya da özellik kapalı: `opus-decoder` (saf Rust, unsafe yok; ölçümde ~2× gerçek zaman → yetersiz)
//! Çıkış her zaman 48 kHz stereo iç içe f32.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

enum Dec {
    Rust(opus_decoder::OpusDecoder),
    #[cfg(feature = "libopus")]
    C(opus::Decoder),
}

pub struct OpusFile {
    path: PathBuf,
    rdr: ogg::PacketReader<BufReader<File>>,
    dec: Dec,
    channels: usize,
    pre_skip: usize,
    skip_left: usize,
    looped: bool,
    pcm: Vec<f32>,
    out: Vec<f32>,
    total_frames: usize,
}

pub fn backend_name() -> &'static str {
    if use_libopus() { "libopus" } else { "opus-decoder(rust)" }
}
fn use_libopus() -> bool {
    cfg!(feature = "libopus") && std::env::var("ROWL_OPUS").map(|v| v != "rust").unwrap_or(true)
}

fn open_reader(path: &Path) -> std::io::Result<(ogg::PacketReader<BufReader<File>>, usize, usize)> {
    let mut rdr = ogg::PacketReader::new(BufReader::new(File::open(path)?));
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, m.to_string());
    let head = rdr.read_packet().map_err(|e| bad(&e.to_string()))?.ok_or_else(|| bad("boş"))?;
    let d = &head.data;
    if d.len() < 19 || &d[..8] != b"OpusHead" {
        return Err(bad("OpusHead yok"));
    }
    let channels = d[9] as usize;
    let pre_skip = u16::from_le_bytes([d[10], d[11]]) as usize;
    let _tags = rdr.read_packet().map_err(|e| bad(&e.to_string()))?; // OpusTags
    Ok((rdr, channels, pre_skip))
}

/// Son sayfanın granül konumu = toplam örnek (48 kHz, pre_skip dahil).
fn last_granule(path: &Path) -> u64 {
    let Ok(mut f) = File::open(path) else { return 0 };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(65536);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    buf.windows(4).rposition(|w| w == b"OggS").and_then(|i| buf.get(i + 6..i + 14))
        .map(|b| u64::from_le_bytes(b.try_into().unwrap())).unwrap_or(0)
}

impl OpusFile {
    pub fn open(path: &Path, looped: bool) -> std::io::Result<Self> {
        let (rdr, channels, pre_skip) = open_reader(path)?;
        let err = |e: String| std::io::Error::other(e);
        let dec = if use_libopus() {
            #[cfg(feature = "libopus")]
            {
                let ch = if channels == 1 { opus::Channels::Mono } else { opus::Channels::Stereo };
                Dec::C(opus::Decoder::new(48_000, ch).map_err(|e| err(e.to_string()))?)
            }
            #[cfg(not(feature = "libopus"))]
            unreachable!()
        } else {
            Dec::Rust(opus_decoder::OpusDecoder::new(48_000, channels).map_err(|e| err(format!("{e:?}")))?)
        };
        let total_frames = (last_granule(path) as usize).saturating_sub(pre_skip);
        Ok(OpusFile {
            path: path.to_path_buf(), rdr, dec, channels, pre_skip, skip_left: pre_skip, looped,
            pcm: vec![0.0; 5760 * 2], out: Vec::with_capacity(5760 * 2), total_frames,
        })
    }
    pub fn total_frames(&self) -> usize { self.total_frames }
    pub fn rewind(&mut self) -> std::io::Result<()> {
        let (rdr, _, _) = open_reader(&self.path)?;
        self.rdr = rdr;
        self.skip_left = self.pre_skip;
        match &mut self.dec {
            Dec::Rust(d) => d.reset(),
            #[cfg(feature = "libopus")]
            Dec::C(d) => { let _ = d.reset_state(); }
        }
        Ok(())
    }
    /// Bir paket çöz; stereo iç içe örnekleri döndür. Dosya bitti (ve döngü yok) → None.
    pub fn next_stereo(&mut self) -> Option<&[f32]> {
        loop {
            let pkt = match self.rdr.read_packet() {
                Ok(Some(p)) => p,
                _ if self.looped => { self.rewind().ok()?; continue; }
                _ => return None,
            };
            let n = match &mut self.dec {
                Dec::Rust(d) => d.decode_float(&pkt.data, &mut self.pcm, false).ok()?,
                #[cfg(feature = "libopus")]
                Dec::C(d) => d.decode_float(&pkt.data, &mut self.pcm, false).ok()?,
            };
            self.out.clear();
            let skip = self.skip_left.min(n);
            self.skip_left -= skip;
            for f in self.pcm[..n * self.channels].chunks(self.channels).skip(skip) {
                self.out.push(f[0]);
                self.out.push(if self.channels > 1 { f[1] } else { f[0] });
            }
            if !self.out.is_empty() { return Some(&self.out); }
        }
    }
}

/// Çözme hızı: dosyayı baştan sona çöz, gerçek zamanın kaç katı?
pub fn decode_bench(path: &Path) -> (f64, usize) {
    let mut f = OpusFile::open(path, false).expect("opus açılamadı");
    let t = std::time::Instant::now();
    let mut frames = 0usize;
    while let Some(s) = f.next_stereo() { frames += s.len() / 2; }
    let secs = t.elapsed().as_secs_f64();
    (frames as f64 / 48_000.0 / secs, frames)
}

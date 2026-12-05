//! K6 adayı: cpal 0.18 + kendi küçük karıştırıcımız (lewton ile akışlı OGG çözme).
//! Ses iş parçacığında tahsis/kilit yok: komutlar ve biten sesler rtrb halkalarıyla taşınır.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use common::{Audio, Ch, Tap};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lewton::inside_ogg::OggStreamReader;

const NCH: usize = 6;
/// Tanı: geri çağrılar arası en uzun boşluk ve kare sayısı aralığı.
pub static CB_MAX_GAP_US: AtomicU64 = AtomicU64::new(0);
pub static CB_MAX_FRAMES: AtomicU64 = AtomicU64::new(0);
pub static CB_MIN_FRAMES: AtomicU64 = AtomicU64::new(u64::MAX);
pub fn cb_report() -> String {
    format!("cpal geri çağrı: kare {}..{}, en uzun aralık {:.1} ms",
        CB_MIN_FRAMES.load(Ordering::Relaxed), CB_MAX_FRAMES.load(Ordering::Relaxed),
        CB_MAX_GAP_US.load(Ordering::Relaxed) as f64 / 1000.0)
}
fn ci(c: Ch) -> usize { common::CHANNELS.iter().position(|x| *x == c).unwrap() }

/// Doğrusal kazanç rampası (örnek başına adım) → kazanç sıçraması olmaz, tık olmaz.
#[derive(Clone, Copy)]
struct Smooth { cur: f32, target: f32, step: f32, left: u32 }
impl Smooth {
    fn new(v: f32) -> Self { Smooth { cur: v, target: v, step: 0.0, left: 0 } }
    fn go(&mut self, to: f32, secs: f32, sr: f32) {
        let n = (secs * sr) as u32;
        if n == 0 { self.cur = to; self.target = to; self.left = 0; return; }
        self.target = to; self.left = n; self.step = (to - self.cur) / n as f32;
    }
    #[inline]
    fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.cur = if self.left == 0 { self.target } else { self.cur + self.step };
        }
        self.cur
    }
}

enum Src {
    /// Çözücü iş parçacığından gelen stereo, iç içe örnekler.
    Stream(rtrb::Consumer<f32>),
    /// Bellekte çözülmüş kısa ses (efekt/konuşma), stereo iç içe.
    Clip { data: Arc<[f32]>, pos: usize },
}
struct Voice { id: u32, ch: usize, src: Src, gain: Smooth, stop_at_zero: bool, probe: bool }

enum Cmd {
    Play(Box<Voice>),
    Fade { id: u32, to: f32, secs: f32, stop: bool },
    Vol { ch: usize, to: f32, secs: f32 },
    Duck { to: f32, secs: f32 },
}

struct Mixer {
    voices: Vec<Box<Voice>>,
    cmds: rtrb::Consumer<Cmd>,
    trash: rtrb::Producer<Box<Voice>>,
    ch: [Smooth; NCH],
    duck: Smooth,
    sr: f32,
    tap: Option<Tap>,
    mute: bool,
}

impl Mixer {
    fn render(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(c) = self.cmds.pop() {
            match c {
                Cmd::Play(v) => { if self.voices.len() < self.voices.capacity() { self.voices.push(v) } else { let _ = self.trash.push(v); } }
                Cmd::Fade { id, to, secs, stop } => {
                    for v in self.voices.iter_mut().filter(|v| v.id == id) { v.gain.go(to, secs, self.sr); v.stop_at_zero |= stop; }
                }
                Cmd::Vol { ch, to, secs } => self.ch[ch].go(to, secs, self.sr),
                Cmd::Duck { to, secs } => self.duck.go(to, secs, self.sr),
            }
        }
        let bgm = ci(Ch::Bgm);
        for frame in out.chunks_mut(channels) {
            let mut g = [0f32; NCH];
            for (i, s) in self.ch.iter_mut().enumerate() { g[i] = s.next(); }
            let master = g[0];
            g[bgm] *= self.duck.next();
            let (mut l, mut r) = (0f32, 0f32);
            for v in self.voices.iter_mut() {
                let (a, b) = match &mut v.src {
                    Src::Stream(c) => {
                        if c.slots() >= 2 { (c.pop().unwrap(), c.pop().unwrap()) } else { (0.0, 0.0) } // yetersizlikte sessizlik
                    }
                    Src::Clip { data, pos } => {
                        if *pos + 1 < data.len() { let x = (data[*pos], data[*pos + 1]); *pos += 2; x } else { (0.0, 0.0) }
                    }
                };
                if v.probe { common::probe_hit(a); }
                let k = v.gain.next() * g[v.ch];
                l += a * k;
                r += b * k;
            }
            l *= master;
            r *= master;
            if let Some(t) = &mut self.tap { t.push(l, r); }
            if self.mute { l = 0.0; r = 0.0; }
            frame[0] = l;
            if channels > 1 { frame[1] = r; }
            for x in frame.iter_mut().skip(2) { *x = 0.0; }
        }
        // Biten sesleri ana iş parçacığına geri ver (bırakma/serbest bırakma orada olur).
        let mut i = 0;
        while i < self.voices.len() {
            let v = &self.voices[i];
            let done = match &v.src {
                Src::Clip { data, pos } => *pos + 1 >= data.len(),
                Src::Stream(c) => c.is_abandoned() && c.slots() == 0,
            } || (v.stop_at_zero && v.gain.left == 0 && v.gain.cur == 0.0);
            if done { let v = self.voices.swap_remove(i); let _ = self.trash.push(v); } else { i += 1; }
        }
    }
}

/// Akış çözücüsü: Vorbis (lewton) ya da Opus (common::opus_file).
enum StreamDec {
    Vorbis(OggStreamReader<BufReader<File>>, usize, bool, std::path::PathBuf),
    Opus(common::opus_file::OpusFile),
}
impl StreamDec {
    fn open(path: &Path, looped: bool) -> Self {
        if common::is_opus(path) {
            StreamDec::Opus(common::opus_file::OpusFile::open(path, looped).expect("opus açılamadı"))
        } else {
            let r = OggStreamReader::new(BufReader::new(File::open(path).expect("dosya yok"))).expect("ogg değil");
            let ch = r.ident_hdr.audio_channels as usize;
            StreamDec::Vorbis(r, ch, looped, path.to_path_buf())
        }
    }
    /// Bir paket çöz, `pending`e stereo ekle. Bitti → false.
    fn fill(&mut self, pending: &mut Vec<f32>) -> bool {
        match self {
            StreamDec::Opus(f) => match f.next_stereo() { Some(s) => { pending.extend_from_slice(s); true } None => false },
            StreamDec::Vorbis(rdr, chans, looped, path) => match rdr.read_dec_packet_itl() {
                Ok(Some(p)) => {
                    for f in p.chunks(*chans) {
                        let l = f[0] as f32 / 32768.0;
                        pending.push(l);
                        pending.push(if *chans > 1 { f[1] as f32 / 32768.0 } else { l });
                    }
                    true
                }
                // Döngü: dosyayı yeniden aç. (lewton seek_absgp_pg(0) sonrası boş paket döndürüp
                // iş parçacığını boşa döndürüyordu: ilk ölçümde CPU %61.)
                _ if *looped => match File::open(&*path).ok().and_then(|f| OggStreamReader::new(BufReader::new(f)).ok()) {
                    Some(r) => { *rdr = r; true }
                    None => false,
                },
                _ => false,
            },
        }
    }
}

/// Akışla çöz: başlığı ve ilk paketi çağıran iş parçacığında hazırla, kalanı arka planda.
fn open_stream(path: &Path, looped: bool) -> rtrb::Consumer<f32> {
    let mut rdr = StreamDec::open(path, looped);
    // ~0,25 sn tampon: bellek dosya boyutundan bağımsız.
    let (mut prod, cons) = rtrb::RingBuffer::<f32>::new(common::SR as usize / 2);
    let mut pending: Vec<f32> = Vec::new();
    let fill = |rdr: &mut StreamDec, pending: &mut Vec<f32>| rdr.fill(pending);
    // İlk veriyi hemen üret (başlama gecikmesi için).
    while pending.is_empty() && fill(&mut rdr, &mut pending) {}
    let flush = |prod: &mut rtrb::Producer<f32>, pending: &mut Vec<f32>| {
        let n = pending.len().min(prod.slots());
        if n > 0 {
            if let Ok(mut ch) = prod.write_chunk(n) {
                let (a, b) = ch.as_mut_slices();
                let k = a.len();
                for (d, s) in a.iter_mut().zip(&pending[..k]) { *d = *s; }
                for (d, s) in b.iter_mut().zip(&pending[k..n]) { *d = *s; }
                ch.commit_all();
            }
            pending.drain(..n);
        }
    };
    flush(&mut prod, &mut pending);
    std::thread::spawn(move || {
        let mut live = true;
        while !prod.is_abandoned() {
            flush(&mut prod, &mut pending);
            if pending.is_empty() && live {
                live = fill(&mut rdr, &mut pending);
                continue;
            }
            if !live && pending.is_empty() { break; }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    cons
}

fn decode_clip(path: &Path) -> Arc<[f32]> {
    let mut rdr = OggStreamReader::new(BufReader::new(File::open(path).unwrap())).unwrap();
    let chans = rdr.ident_hdr.audio_channels as usize;
    let mut v = Vec::new();
    while let Ok(Some(p)) = rdr.read_dec_packet_itl() {
        for f in p.chunks(chans) {
            let l = f[0] as f32 / 32768.0;
            v.push(l);
            v.push(if chans > 1 { f[1] as f32 / 32768.0 } else { l });
        }
    }
    v.into()
}

struct Own {
    _stream: cpal::Stream,
    cmds: rtrb::Producer<Cmd>,
    trash: rtrb::Consumer<Box<Voice>>,
    next_id: u32,
    bgm: Option<u32>,
    xruns: Arc<AtomicU64>,
    sfx: Vec<Arc<[f32]>>, voice: Arc<[f32]>, ui: Arc<[f32]>,
}

impl Own {
    fn new(tap: Option<Tap>) -> Self {
        let host = cpal::default_host();
        let dev = host.default_output_device().expect("çıkış aygıtı yok");
        let buffer_size = match common::buf_frames() {
            Some(n) => cpal::BufferSize::Fixed(n),
            None => cpal::BufferSize::Default,
        };
        let config = cpal::StreamConfig { channels: 2, sample_rate: common::SR, buffer_size };
        let (cmd_p, cmd_c) = rtrb::RingBuffer::new(256);
        let (trash_p, trash_c) = rtrb::RingBuffer::new(256);
        let mut m = Mixer {
            voices: Vec::with_capacity(64), cmds: cmd_c, trash: trash_p,
            ch: [Smooth::new(1.0); NCH], duck: Smooth::new(1.0), sr: common::SR as f32, tap, mute: common::muted(),
        };
        let mut first = true;
        let mut last: Option<std::time::Instant> = None;
        let xruns = Arc::new(AtomicU64::new(0));
        let xr2 = xruns.clone();
        let stream = dev.build_output_stream::<f32, _, _>(
            config,
            move |out: &mut [f32], _| {
                if first { first = false; eprintln!("  cpal geri çağrı: {} kare", out.len() / 2); }
                let now = std::time::Instant::now();
                if let Some(l) = last { CB_MAX_GAP_US.fetch_max((now - l).as_micros() as u64, Ordering::Relaxed); }
                last = Some(now);
                CB_MAX_FRAMES.fetch_max(out.len() as u64 / 2, Ordering::Relaxed);
                CB_MIN_FRAMES.fetch_min(out.len() as u64 / 2, Ordering::Relaxed);
                m.render(out, 2)
            },
            move |e| { if e.kind() == cpal::ErrorKind::Xrun { xr2.fetch_add(1, Ordering::Relaxed); } else { eprintln!("ses hatası: {e}"); } },
            None,
        ).expect("akış kurulamadı");
        stream.play().unwrap();
        Own {
            _stream: stream, cmds: cmd_p, trash: trash_c, next_id: 1, bgm: None, xruns,
            sfx: (0..8).map(|i| decode_clip(&common::sfx_path(i))).collect(),
            voice: decode_clip(&common::asset("voice.ogg")),
            ui: decode_clip(&common::asset("ui.ogg")),
        }
    }
    fn send(&mut self, c: Cmd) {
        while let Ok(v) = self.trash.pop() { drop(v); }
        let _ = self.cmds.push(c);
    }
    fn play(&mut self, ch: Ch, src: Src, fade: Duration, probe: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut gain = Smooth::new(if fade.is_zero() { 1.0 } else { 0.0 });
        gain.go(1.0, fade.as_secs_f32(), common::SR as f32);
        self.send(Cmd::Play(Box::new(Voice { id, ch: ci(ch), src, gain, stop_at_zero: false, probe })));
        id
    }
    fn clip(&mut self, ch: Ch, data: Arc<[f32]>) { self.play(ch, Src::Clip { data, pos: 0 }, Duration::ZERO, ch == Ch::Sfx); }
}

impl Audio for Own {
    fn name(&self) -> &'static str { "cpal+own" }
    fn play_bgm(&mut self, path: &Path, fade: Duration) {
        self.stop_bgm(fade);
        let s = open_stream(path, true);
        self.bgm = Some(self.play(Ch::Bgm, Src::Stream(s), fade, true));
    }
    fn stop_bgm(&mut self, fade: Duration) {
        if let Some(id) = self.bgm.take() {
            // fade=0 da 2 ms rampayla kesilir: anlık kesme tık yapar.
            self.send(Cmd::Fade { id, to: 0.0, secs: fade.as_secs_f32().max(0.002), stop: true });
        }
    }
    fn play_sfx(&mut self, idx: usize) { let d = self.sfx[idx].clone(); self.clip(Ch::Sfx, d); }
    fn play_voice(&mut self) { let d = self.voice.clone(); self.clip(Ch::Voice, d); }
    fn play_ui(&mut self) { let d = self.ui.clone(); self.clip(Ch::Ui, d); }
    fn play_ambience_loop(&mut self) {
        let s = open_stream(&common::asset("ambience.ogg"), true);
        self.play(Ch::Ambience, Src::Stream(s), Duration::ZERO, false);
    }
    fn set_volume(&mut self, ch: Ch, v: f32, fade: Duration) {
        self.send(Cmd::Vol { ch: ci(ch), to: v, secs: fade.as_secs_f32() });
    }
    fn duck(&mut self, on: bool) { self.send(Cmd::Duck { to: if on { 0.3 } else { 1.0 }, secs: 0.3 }); }
    fn shutdown(&mut self) { std::thread::sleep(Duration::from_millis(200)); }
    fn xruns(&self) -> Option<u64> { Some(self.xruns.load(Ordering::Relaxed)) }
}

/// Adayı kur: (motor, isteğe bağlı çıkış kaydı). Masaüstü ikilisi ve Android uygulaması kullanır.
pub fn make(want_tap: bool) -> (Box<dyn Audio>, Option<common::TapReader>) {
        let (tap, reader) = if want_tap { let (t, r) = common::tap(25); (Some(t), Some(r)) } else { (None, None) };
        (Box::new(Own::new(tap)) as Box<dyn Audio>, reader)
    }

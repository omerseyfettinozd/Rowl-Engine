//! K6 adayı: rodio 0.23. rodio'da iz/tween yok: kanal = Player + kanal karıştırıcısı,
//! yumuşak geçiş/kısma = 5 ms'de bir Player::set_volume çağıran denetim iş parçacığı
//! (rodio kazancı zaten 5 ms'de bir okur).

use std::fs::File;
use std::io::BufReader;
use std::num::NonZero;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Audio, Ch, Tap};
use rodio::mixer::{self, Mixer};
use rodio::buffer::SamplesBuffer;
use rodio::{ChannelCount, Decoder, MixerDeviceSink, Player, SampleRate, Source};

/// Kısa ses: bellekte çözülmüş. (rodio 0.23'te `Source::buffered()` Symphonia çözücüsüyle
/// 0 örnek döndürüyor — `examples/dec.rs` gösterir; bu yüzden elle çözüp kopyalıyoruz.)
type Clip = SamplesBuffer;

/// Örnek geçirgen sargı: müzik yolu sondası ya da son karışım kaydı (+ sessiz kip).
struct Wrap<S> { inner: S, tap: Option<Tap>, probe: bool, l: f32, odd: bool, mute: bool }
fn wrap<S>(inner: S, probe: bool) -> Wrap<S> { Wrap { inner, tap: None, probe, l: 0.0, odd: false, mute: false } }
impl<S: Source> Iterator for Wrap<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.inner.next()?;
        if self.probe { common::probe_hit(s); }
        if let Some(t) = &mut self.tap {
            if self.odd { t.push(self.l, s); } else { self.l = s; }
            self.odd = !self.odd;
        }
        Some(if self.mute { 0.0 } else { s })
    }
}

/// Ogg Opus → rodio Source (rodio'nun Symphonia'sı Opus çözemez).
struct OpusSrc { f: common::opus_file::OpusFile, buf: Vec<f32>, pos: usize }
impl Iterator for OpusSrc {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.pos >= self.buf.len() {
            let s = self.f.next_stereo()?;
            self.buf.clear();
            self.buf.extend_from_slice(s);
            self.pos = 0;
        }
        self.pos += 1;
        Some(self.buf[self.pos - 1])
    }
}
impl Source for OpusSrc {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { NonZero::new(common::SR).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}
impl<S: Source> Source for Wrap<S> {
    fn current_span_len(&self) -> Option<usize> { self.inner.current_span_len() }
    fn channels(&self) -> ChannelCount { self.inner.channels() }
    fn sample_rate(&self) -> SampleRate { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { self.inner.total_duration() }
}

#[derive(Clone, Copy)]
struct Ramp { from: f32, to: f32, t0: Instant, dur: Duration }
impl Ramp {
    fn fixed(v: f32) -> Self { Ramp { from: v, to: v, t0: Instant::now(), dur: Duration::ZERO } }
    fn value(&self, now: Instant) -> f32 {
        if self.dur.is_zero() { return self.to; }
        let k = ((now - self.t0).as_secs_f32() / self.dur.as_secs_f32()).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * k
    }
    fn go(&mut self, to: f32, dur: Duration) {
        let now = Instant::now();
        *self = Ramp { from: self.value(now), to, t0: now, dur };
    }
}

/// Denetim durumu: kanal kazançları + müzik çalarlarının kendi geçiş kazancı.
struct Ctl {
    ch: [Ramp; 6],
    duck: Ramp,
    /// Kısa sesler: her biri ayrı Player (kanal kazancı denetim iş parçacığından).
    shots: Vec<(Ch, Player)>,
    bgm: Vec<(Player, Ramp)>, // son eleman = güncel müzik
}
fn ci(c: Ch) -> usize { common::CHANNELS.iter().position(|x| *x == c).unwrap() }

struct Rodio {
    _sink: MixerDeviceSink,
    top: Mixer,
    ctl: Arc<Mutex<Ctl>>,
    sfx_clips: Vec<Clip>, voice_clip: Clip, ui_clip: Clip,
    xruns: Arc<AtomicU64>,
}

fn open(p: &Path) -> BufReader<File> { BufReader::new(File::open(p).expect("dosya açılamadı")) }
fn clip(p: &Path) -> Clip {
    let d = Decoder::try_from(File::open(p).unwrap()).expect("çözülemedi");
    let (ch, sr) = (d.channels(), d.sample_rate());
    SamplesBuffer::new(ch, sr, d.collect::<Vec<f32>>())
}

impl Rodio {
    fn new(tap: Option<Tap>) -> Self {
        let xr = Arc::new(AtomicU64::new(0));
        let xr2 = xr.clone();
        let mut b = rodio::DeviceSinkBuilder::from_default_device().expect("ses aygıtı yok")
            .with_error_callback(move |e| { if e.kind() == rodio::CpalErrorKind::Xrun { xr2.fetch_add(1, Ordering::Relaxed); } });
        if let Some(n) = common::buf_frames() { b = b.with_buffer_size(rodio::cpal::BufferSize::Fixed(n)); }
        let mut sink = b.open_stream().expect("akış açılamadı");
        eprintln!("  rodio aygıt tamponu: {:?}", sink.config().buffer_size());
        sink.log_on_drop(false);
        let two = NonZero::new(2).unwrap();
        let sr = NonZero::new(common::SR).unwrap();
        let (top, top_src) = mixer::mixer(two, sr);
        sink.mixer().add(Wrap { inner: top_src, tap, probe: false, l: 0.0, odd: false, mute: common::muted() });
        // Boş karıştırıcı ilk okumada "bitti" sayılıp atılır (rodio belgesi): sonsuz sessizlikle canlı tut.
        top.add(rodio::source::Zero::new(two, sr));
        let ctl = Arc::new(Mutex::new(Ctl {
            ch: [Ramp::fixed(1.0); 6], duck: Ramp::fixed(1.0), shots: Vec::new(), bgm: Vec::new(),
        }));
        let c2 = ctl.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(5));
            let now = Instant::now();
            let mut c = c2.lock().unwrap();
            let master = c.ch[ci(Ch::Master)].value(now);
            let bgm_g = master * c.ch[ci(Ch::Bgm)].value(now) * c.duck.value(now);
            let gains: [f32; 6] = std::array::from_fn(|i| master * c.ch[i].value(now));
            c.shots.retain(|(ch, p)| { p.set_volume(gains[ci(*ch)]); !p.empty() });
            c.bgm.retain(|(p, r)| { let v = r.value(now); p.set_volume(v * bgm_g); !(v == 0.0 && r.to == 0.0) });
        });
        Rodio {
            sfx_clips: (0..8).map(|i| clip(&common::sfx_path(i))).collect(),
            voice_clip: clip(&common::asset("voice.ogg")),
            ui_clip: clip(&common::asset("ui.ogg")),
            _sink: sink, top, ctl, xruns: xr,
        }
    }
}

impl Rodio {
    fn shot<S: Source + Send + 'static>(&mut self, ch: Ch, src: S) {
        let (p, out) = Player::new();
        let mut c = self.ctl.lock().unwrap();
        let now = Instant::now();
        p.set_volume(c.ch[ci(Ch::Master)].value(now) * c.ch[ci(ch)].value(now));
        p.append(src);
        self.top.add(out);
        c.shots.push((ch, p));
    }
}

impl Audio for Rodio {
    fn name(&self) -> &'static str { "rodio" }
    fn play_bgm(&mut self, path: &Path, fade: Duration) {
        let (p, out) = Player::new();
        let mut c = self.ctl.lock().unwrap();
        let now = Instant::now();
        let g = c.ch[ci(Ch::Master)].value(now) * c.ch[ci(Ch::Bgm)].value(now) * c.duck.value(now);
        for (_, r) in c.bgm.iter_mut() { r.go(0.0, fade); }
        let mut r = Ramp::fixed(if fade.is_zero() { 1.0 } else { 0.0 });
        r.go(1.0, fade);
        p.set_volume(r.value(now) * g);
        if common::is_opus(path) {
            let f = common::opus_file::OpusFile::open(path, true).expect("opus açılamadı");
            p.append(wrap(OpusSrc { f, buf: Vec::new(), pos: 0 }, true));
        } else {
            p.append(wrap(Decoder::new_looped(open(path)).expect("akış açılamadı"), true));
        }
        self.top.add(out);
        c.bgm.push((p, r));
    }
    fn stop_bgm(&mut self, fade: Duration) {
        let mut c = self.ctl.lock().unwrap();
        if fade.is_zero() { for (p, _) in c.bgm.drain(..) { p.stop(); } }
        else { for (_, r) in c.bgm.iter_mut() { r.go(0.0, fade); } }
    }
    fn play_sfx(&mut self, idx: usize) { let c = self.sfx_clips[idx].clone(); self.shot(Ch::Sfx, wrap(c, true)); }
    fn play_voice(&mut self) { let c = self.voice_clip.clone(); self.shot(Ch::Voice, c); }
    fn play_ui(&mut self) { let c = self.ui_clip.clone(); self.shot(Ch::Ui, c); }
    fn play_ambience_loop(&mut self) {
        self.shot(Ch::Ambience, Decoder::new_looped(open(&common::asset("ambience.ogg"))).unwrap());
    }
    fn set_volume(&mut self, ch: Ch, v: f32, fade: Duration) { self.ctl.lock().unwrap().ch[ci(ch)].go(v, fade); }
    fn duck(&mut self, on: bool) {
        self.ctl.lock().unwrap().duck.go(if on { 0.3 } else { 1.0 }, Duration::from_millis(300));
    }
    fn shutdown(&mut self) { std::thread::sleep(Duration::from_millis(200)); }
    fn xruns(&self) -> Option<u64> { Some(self.xruns.load(Ordering::Relaxed)) }
}

/// Adayı kur: (motor, isteğe bağlı çıkış kaydı). Masaüstü ikilisi ve Android uygulaması kullanır.
pub fn make(want_tap: bool) -> (Box<dyn Audio>, Option<common::TapReader>) {
        let (tap, reader) = if want_tap { let (t, r) = common::tap(25); (Some(t), Some(r)) } else { (None, None) };
        (Box::new(Rodio::new(tap)) as Box<dyn Audio>, reader)
    }

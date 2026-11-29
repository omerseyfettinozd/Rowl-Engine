//! K6 adayı: rodio 0.23. rodio'da iz/tween yok: kanal = Player + kanal karıştırıcısı,
//! yumuşak geçiş/kısma = 5 ms'de bir Player::set_volume çağıran denetim iş parçacığı
//! (rodio kazancı zaten 5 ms'de bir okur).

use std::fs::File;
use std::io::BufReader;
use std::num::NonZero;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Audio, Ch, Tap};
use rodio::mixer::{self, Mixer};
use rodio::source::Buffered;
use rodio::{ChannelCount, Decoder, MixerDeviceSink, Player, SampleRate, Source};

type Clip = Buffered<Decoder<BufReader<File>>>;

/// Örnek geçirgen sargı: müzik yolu sondası ya da son karışım kaydı.
struct Wrap<S> { inner: S, tap: Option<Tap>, probe: bool, l: f32, odd: bool }
impl<S: Source> Iterator for Wrap<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.inner.next()?;
        if self.probe { common::probe_hit(s); }
        if let Some(t) = &mut self.tap {
            if self.odd { t.push(self.l, s); } else { self.l = s; }
            self.odd = !self.odd;
        }
        Some(s)
    }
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
    chan_players: Vec<(Ch, Player)>,
    bgm: Vec<(Player, Ramp)>, // son eleman = güncel müzik
}
fn ci(c: Ch) -> usize { common::CHANNELS.iter().position(|x| *x == c).unwrap() }

struct Rodio {
    _sink: MixerDeviceSink,
    top: Mixer,
    ctl: Arc<Mutex<Ctl>>,
    sfx: Mixer, voice: Mixer, amb: Mixer, ui: Mixer,
    sfx_clips: Vec<Clip>, voice_clip: Clip, ui_clip: Clip,
}

fn open(p: &Path) -> BufReader<File> { BufReader::new(File::open(p).expect("dosya açılamadı")) }
fn clip(p: &Path) -> Clip { Decoder::try_from(File::open(p).unwrap()).expect("çözülemedi").buffered() }

impl Rodio {
    fn new(tap: Option<Tap>) -> Self {
        let mut b = rodio::DeviceSinkBuilder::from_default_device().expect("ses aygıtı yok");
        if let Some(n) = common::buf_frames() { b = b.with_buffer_size(rodio::cpal::BufferSize::Fixed(n)); }
        let mut sink = b.open_stream().expect("akış açılamadı");
        eprintln!("  rodio aygıt tamponu: {:?}", sink.config().buffer_size());
        sink.log_on_drop(false);
        let two = NonZero::new(2).unwrap();
        let sr = NonZero::new(common::SR).unwrap();
        let (top, top_src) = mixer::mixer(two, sr);
        sink.mixer().add(Wrap { inner: top_src, tap, probe: false, l: 0.0, odd: false });
        let mut chan_players = Vec::new();
        let mut chan = |c: Ch| {
            let (m, src) = mixer::mixer(two, sr);
            let (p, out) = Player::new();
            p.append(src);
            top.add(out);
            chan_players.push((c, p));
            m
        };
        let (sfx, voice, amb, ui) = (chan(Ch::Sfx), chan(Ch::Voice), chan(Ch::Ambience), chan(Ch::Ui));
        let ctl = Arc::new(Mutex::new(Ctl {
            ch: [Ramp::fixed(1.0); 6], duck: Ramp::fixed(1.0), chan_players, bgm: Vec::new(),
        }));
        let c2 = ctl.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(5));
            let now = Instant::now();
            let mut c = c2.lock().unwrap();
            let master = c.ch[ci(Ch::Master)].value(now);
            let bgm_g = master * c.ch[ci(Ch::Bgm)].value(now) * c.duck.value(now);
            let gains: Vec<f32> = c.chan_players.iter().map(|(ch, _)| master * c.ch[ci(*ch)].value(now)).collect();
            for ((_, p), g) in c.chan_players.iter().zip(gains) { p.set_volume(g); }
            c.bgm.retain(|(p, r)| { let v = r.value(now); p.set_volume(v * bgm_g); !(v == 0.0 && r.to == 0.0) });
        });
        Rodio {
            sfx_clips: (0..8).map(|i| clip(&common::sfx_path(i))).collect(),
            voice_clip: clip(&common::asset("voice.ogg")),
            ui_clip: clip(&common::asset("ui.ogg")),
            _sink: sink, top, ctl, sfx, voice, amb, ui,
        }
    }
}

impl Audio for Rodio {
    fn name(&self) -> &'static str { "rodio" }
    fn play_bgm(&mut self, path: &Path, fade: Duration) {
        let dec = Decoder::new_looped(open(path)).expect("akış açılamadı");
        let (p, out) = Player::new();
        let mut c = self.ctl.lock().unwrap();
        let now = Instant::now();
        let g = c.ch[ci(Ch::Master)].value(now) * c.ch[ci(Ch::Bgm)].value(now) * c.duck.value(now);
        for (_, r) in c.bgm.iter_mut() { r.go(0.0, fade); }
        let mut r = Ramp::fixed(if fade.is_zero() { 1.0 } else { 0.0 });
        r.go(1.0, fade);
        p.set_volume(r.value(now) * g);
        p.append(Wrap { inner: dec, tap: None, probe: true, l: 0.0, odd: false });
        self.top.add(out);
        c.bgm.push((p, r));
    }
    fn stop_bgm(&mut self, fade: Duration) {
        let mut c = self.ctl.lock().unwrap();
        if fade.is_zero() { for (p, _) in c.bgm.drain(..) { p.stop(); } }
        else { for (_, r) in c.bgm.iter_mut() { r.go(0.0, fade); } }
    }
    fn play_sfx(&mut self, idx: usize) { self.sfx.add(self.sfx_clips[idx].clone()); }
    fn play_voice(&mut self) { self.voice.add(self.voice_clip.clone()); }
    fn play_ui(&mut self) { self.ui.add(self.ui_clip.clone()); }
    fn play_ambience_loop(&mut self) {
        self.amb.add(Decoder::new_looped(open(&common::asset("ambience.ogg"))).unwrap());
    }
    fn set_volume(&mut self, ch: Ch, v: f32, fade: Duration) { self.ctl.lock().unwrap().ch[ci(ch)].go(v, fade); }
    fn duck(&mut self, on: bool) {
        self.ctl.lock().unwrap().duck.go(if on { 0.3 } else { 1.0 }, Duration::from_millis(300));
    }
    fn shutdown(&mut self) { std::thread::sleep(Duration::from_millis(200)); }
}

fn main() {
    common::run(|want_tap| {
        let (tap, reader) = if want_tap { let (t, r) = common::tap(25); (Some(t), Some(r)) } else { (None, None) };
        (Box::new(Rodio::new(tap)) as Box<dyn Audio>, reader)
    });
}

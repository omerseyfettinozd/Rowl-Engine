//! K6 adayı: kira 0.12. Kanal = alt iz (sub-track); kısma = iz üstünde VolumeControl etkisi.

use std::path::Path;
use std::time::Duration;

use common::{Audio, Ch, Tap};
use kira::effect::volume_control::{VolumeControlBuilder, VolumeControlHandle};
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;
use kira::sound::static_sound::StaticSoundData;
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::sound::FromFileError;
use kira::track::{MainTrackBuilder, TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame, Tween};

fn db(v: f32) -> Decibels {
    if v <= 0.001 { Decibels::SILENCE } else { Decibels(20.0 * v.log10()) }
}
fn tw(d: Duration) -> Tween {
    Tween { duration: d, ..Default::default() }
}

/// bgm izine takılır: müzik yolundan geçen ilk sıfır olmayan örneği işaretler.
struct Probe;
impl Effect for Probe {
    fn process(&mut self, input: &mut [Frame], _dt: f64, _info: &Info) {
        if let Some(f) = input.iter().find(|f| f.left != 0.0) {
            common::probe_hit(f.left);
        }
    }
}
struct ProbeB;
impl EffectBuilder for ProbeB {
    type Handle = ();
    fn build(self) -> (Box<dyn Effect>, ()) { (Box::new(Probe), ()) }
}
/// Ana ize takılır: son karışımı kaydeder.
struct TapFx(Tap);
impl Effect for TapFx {
    fn process(&mut self, input: &mut [Frame], _dt: f64, _info: &Info) {
        for f in input.iter() { self.0.push(f.left, f.right); }
    }
}

/// Ogg Opus → kira akış çözücüsü (kira'nın Symphonia'sı Opus çözemez).
struct OpusDec(common::opus_file::OpusFile);
impl kira::sound::streaming::Decoder for OpusDec {
    type Error = std::io::Error;
    fn sample_rate(&self) -> u32 { common::SR }
    fn num_frames(&self) -> usize { self.0.total_frames() }
    fn decode(&mut self) -> Result<Vec<Frame>, Self::Error> {
        Ok(match self.0.next_stereo() {
            Some(s) => s.chunks(2).map(|f| Frame { left: f[0], right: f[1] }).collect(),
            None => Vec::new(),
        })
    }
    fn seek(&mut self, _index: usize) -> Result<usize, Self::Error> {
        self.0.rewind()?; // deneme: yalnız başa sarma (döngü için yeterli)
        Ok(0)
    }
}

enum Bgm {
    Vorbis(StreamingSoundHandle<FromFileError>),
    Opus(StreamingSoundHandle<std::io::Error>),
}
impl Bgm {
    fn stop(&mut self, t: Tween) {
        match self { Bgm::Vorbis(h) => h.stop(t), Bgm::Opus(h) => h.stop(t) }
    }
}

struct Kira {
    _mgr: AudioManager<DefaultBackend>,
    master: TrackHandle,
    bgm: TrackHandle,
    sfx: TrackHandle,
    voice: TrackHandle,
    amb: TrackHandle,
    ui: TrackHandle,
    duck: VolumeControlHandle,
    cur_bgm: Option<Bgm>,
    sfx_data: Vec<StaticSoundData>,
    voice_data: StaticSoundData,
    ui_data: StaticSoundData,
}

impl Kira {
    fn new(tap: Option<Tap>) -> Self {
        let mut main = MainTrackBuilder::new();
        if let Some(t) = tap { main.add_built_effect(Box::new(TapFx(t))); }
        if common::muted() { main = main.volume(Decibels::SILENCE); } // ana iz kazancı etkiden (kayıttan) sonra uygulanır
        let mut mgr = AudioManager::<DefaultBackend>::new(AudioManagerSettings {
            main_track_builder: main,
            backend_settings: kira::backend::cpal::CpalBackendSettings {
                config: common::buf_frames().map(|n| kira::backend::cpal::cpal::StreamConfig {
                    channels: 2,
                    sample_rate: common::SR,
                    buffer_size: kira::backend::cpal::cpal::BufferSize::Fixed(n),
                }),
                ..Default::default()
            },
            ..Default::default()
        }).expect("kira başlatılamadı");
        let mut master = mgr.add_sub_track(TrackBuilder::new()).unwrap();
        let mut bgm_b = TrackBuilder::new();
        bgm_b.add_effect(ProbeB);
        let duck = bgm_b.add_effect(VolumeControlBuilder::new(Decibels::IDENTITY));
        let bgm = master.add_sub_track(bgm_b).unwrap();
        let sfx = master.add_sub_track(TrackBuilder::new().with_effect(ProbeB)).unwrap();
        let voice = master.add_sub_track(TrackBuilder::new()).unwrap();
        let amb = master.add_sub_track(TrackBuilder::new()).unwrap();
        let ui = master.add_sub_track(TrackBuilder::new()).unwrap();
        let load = |p: &Path| StaticSoundData::from_file(p).expect("ses yüklenemedi");
        Kira {
            sfx_data: (0..8).map(|i| load(&common::sfx_path(i))).collect(),
            voice_data: load(&common::asset("voice.ogg")),
            ui_data: load(&common::asset("ui.ogg")),
            _mgr: mgr, master, bgm, sfx, voice, amb, ui, duck, cur_bgm: None,
        }
    }
    fn track(&mut self, ch: Ch) -> &mut TrackHandle {
        match ch {
            Ch::Master => &mut self.master, Ch::Bgm => &mut self.bgm, Ch::Sfx => &mut self.sfx,
            Ch::Voice => &mut self.voice, Ch::Ambience => &mut self.amb, Ch::Ui => &mut self.ui,
        }
    }
}

impl Audio for Kira {
    fn name(&self) -> &'static str { "kira" }
    fn play_bgm(&mut self, path: &Path, fade: Duration) {
        if let Some(mut old) = self.cur_bgm.take() { old.stop(tw(fade)); }
        let fin = if fade.is_zero() { None } else { Some(tw(fade)) };
        self.cur_bgm = Some(if common::is_opus(path) {
            let f = common::opus_file::OpusFile::open(path, false).expect("opus açılamadı");
            let data = StreamingSoundData::from_decoder(OpusDec(f)).loop_region(..).fade_in_tween(fin);
            Bgm::Opus(self.bgm.play(data).expect("çalınamadı"))
        } else {
            let data = StreamingSoundData::from_file(path).expect("akış açılamadı").loop_region(..).fade_in_tween(fin);
            Bgm::Vorbis(self.bgm.play(data).expect("çalınamadı"))
        });
    }
    fn stop_bgm(&mut self, fade: Duration) {
        if let Some(mut old) = self.cur_bgm.take() { old.stop(tw(fade)); }
    }
    fn play_sfx(&mut self, idx: usize) { let d = self.sfx_data[idx].clone(); self.sfx.play(d).unwrap(); }
    fn play_voice(&mut self) { let d = self.voice_data.clone(); self.voice.play(d).unwrap(); }
    fn play_ui(&mut self) { let d = self.ui_data.clone(); self.ui.play(d).unwrap(); }
    fn play_ambience_loop(&mut self) {
        let d = StreamingSoundData::from_file(common::asset("ambience.ogg")).unwrap().loop_region(..);
        self.amb.play(d).unwrap();
    }
    fn set_volume(&mut self, ch: Ch, v: f32, fade: Duration) { self.track(ch).set_volume(db(v), tw(fade)); }
    fn duck(&mut self, on: bool) {
        self.duck.set_volume(if on { db(0.3) } else { Decibels::IDENTITY }, tw(Duration::from_millis(300)));
    }
    fn shutdown(&mut self) { std::thread::sleep(Duration::from_millis(200)); }
}

/// Adayı kur: (motor, isteğe bağlı çıkış kaydı). Masaüstü ikilisi ve Android uygulaması kullanır.
pub fn make(want_tap: bool) -> (Box<dyn Audio>, Option<common::TapReader>) {
        let (tap, reader) = if want_tap { let (t, r) = common::tap(25); (Some(t), Some(r)) } else { (None, None) };
        (Box::new(Kira::new(tap)) as Box<dyn Audio>, reader)
    }

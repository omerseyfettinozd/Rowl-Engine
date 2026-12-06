//! K6 adayı: miniaudio 0.11.26 (C) — ma_engine + ses grupları, FFI ile.
//! Kanal = ma_sound_group; kısma = bgm grubunun altında ayrı grup; Opus = Rust veri kaynağı (vtable).
//! Bütün unsafe bu dosyada: FFI sınırı.

use std::ffi::{CString, c_void};
use std::mem::MaybeUninit;
use std::path::Path;
use std::time::Duration;

use common::{Audio, Ch, Tap};
use maudio_sys::ffi as ma;

const OK: ma::ma_result = ma::ma_result_MA_SUCCESS;

struct Proc { tap: Option<Tap>, mute: bool }

/// onProcess: motorun her okumasından sonra ses iş parçacığında çağrılır.
unsafe extern "C" fn on_process(user: *mut c_void, out: *mut f32, frames: ma::ma_uint64) {
    // SAFETY: user = Box<Proc> (motordan uzun yaşar); out = 2*frames f32.
    let p = unsafe { &mut *(user as *mut Proc) };
    let s = unsafe { std::slice::from_raw_parts_mut(out, frames as usize * 2) };
    if let Some(f) = s.iter().find(|x| **x != 0.0) { common::probe_hit(*f); }
    if let Some(t) = &mut p.tap { for f in s.chunks(2) { t.push(f[0], f[1]); } }
    if p.mute { s.fill(0.0); }
}

// ---------------------------------------------------------------- Opus veri kaynağı

#[repr(C)]
struct OpusDs {
    base: ma::ma_data_source_base, // ilk alan olmalı
    file: common::opus_file::OpusFile,
    buf: Vec<f32>,
    pos: usize,
    cursor: u64,
}
unsafe extern "C" fn ds_read(ds: *mut ma::ma_data_source, out: *mut c_void, n: ma::ma_uint64, read: *mut ma::ma_uint64) -> ma::ma_result {
    // SAFETY: ds bizim OpusDs'imiz (repr(C), base ilk alan); out = 2*n f32.
    let d = unsafe { &mut *(ds as *mut OpusDs) };
    let out = unsafe { std::slice::from_raw_parts_mut(out as *mut f32, n as usize * 2) };
    let mut w = 0;
    while w < out.len() {
        if d.pos >= d.buf.len() {
            match d.file.next_stereo() { Some(s) => { d.buf.clear(); d.buf.extend_from_slice(s); d.pos = 0; } None => break }
        }
        let k = (d.buf.len() - d.pos).min(out.len() - w);
        out[w..w + k].copy_from_slice(&d.buf[d.pos..d.pos + k]);
        w += k;
        d.pos += k;
    }
    d.cursor += (w / 2) as u64;
    if !read.is_null() { unsafe { *read = (w / 2) as u64 }; }
    if w == 0 { ma::ma_result_MA_AT_END } else { OK }
}
unsafe extern "C" fn ds_seek(ds: *mut ma::ma_data_source, _i: ma::ma_uint64) -> ma::ma_result {
    let d = unsafe { &mut *(ds as *mut OpusDs) };
    let _ = d.file.rewind();
    d.buf.clear();
    d.pos = 0;
    d.cursor = 0;
    OK
}
unsafe extern "C" fn ds_fmt(_ds: *mut ma::ma_data_source, f: *mut ma::ma_format, c: *mut ma::ma_uint32, sr: *mut ma::ma_uint32, _m: *mut ma::ma_channel, _cap: usize) -> ma::ma_result {
    unsafe { *f = ma::ma_format_ma_format_f32; *c = 2; *sr = common::SR; }
    OK
}
unsafe extern "C" fn ds_cursor(ds: *mut ma::ma_data_source, c: *mut ma::ma_uint64) -> ma::ma_result {
    unsafe { *c = (*(ds as *mut OpusDs)).cursor };
    OK
}
unsafe extern "C" fn ds_len(ds: *mut ma::ma_data_source, l: *mut ma::ma_uint64) -> ma::ma_result {
    unsafe { *l = (*(ds as *mut OpusDs)).file.total_frames() as u64 };
    OK
}
static VTABLE: ma::ma_data_source_vtable = ma::ma_data_source_vtable {
    onRead: Some(ds_read), onSeek: Some(ds_seek), onGetDataFormat: Some(ds_fmt),
    onGetCursor: Some(ds_cursor), onGetLength: Some(ds_len), onSetLooping: None, flags: 0,
};

// ---------------------------------------------------------------- motor

type Snd = Box<MaybeUninit<ma::ma_sound>>;
fn snd() -> Snd { Box::new(MaybeUninit::zeroed()) }

struct Live { s: Snd, _ds: Option<Box<OpusDs>> }

struct Mini {
    eng: Box<MaybeUninit<ma::ma_engine>>,
    _proc: Box<Proc>,
    groups: Vec<Snd>, // CHANNELS sırası; ardından kısma grubu
    bgm: Option<Live>,
    old: Vec<Live>,
}

impl Mini {
    fn e(&mut self) -> *mut ma::ma_engine { self.eng.as_mut_ptr() }
    fn g(&mut self, i: usize) -> *mut ma::ma_sound { self.groups[i].as_mut_ptr() }
    fn ci(c: Ch) -> usize { common::CHANNELS.iter().position(|x| *x == c).unwrap() }
    fn duck_g(&mut self) -> *mut ma::ma_sound { self.g(6) }

    fn new(tap: Option<Tap>) -> Self {
        let mut p = Box::new(Proc { tap, mute: common::muted() });
        let mut eng: Box<MaybeUninit<ma::ma_engine>> = Box::new(MaybeUninit::zeroed());
        unsafe {
            let mut cfg = ma::ma_engine_config_init();
            cfg.channels = 2;
            cfg.sampleRate = common::SR;
            if let Some(n) = common::buf_frames() { cfg.periodSizeInFrames = n; }
            cfg.onProcess = Some(on_process);
            cfg.pProcessUserData = (&mut *p) as *mut Proc as *mut c_void;
            assert_eq!(ma::ma_engine_init(&cfg, eng.as_mut_ptr()), OK, "ma_engine_init");
        }
        let mut m = Mini { eng, _proc: p, groups: Vec::new(), bgm: None, old: Vec::new() };
        // 0 = master (motor ucuna), 1..5 kanal (master altında), 6 = kısma (bgm altında)
        for i in 0..7 {
            let mut g = snd();
            let parent = match i { 0 => std::ptr::null_mut(), 6 => m.g(1), _ => m.g(0) };
            let e = m.e();
            unsafe { assert_eq!(ma::ma_sound_group_init(e, 0, parent, g.as_mut_ptr()), OK, "grup"); }
            m.groups.push(g);
        }
        m
    }
    fn file_sound(&mut self, path: &Path, flags: u32, group: *mut ma::ma_sound) -> Snd {
        let c = CString::new(path.to_str().unwrap()).unwrap();
        let mut s = snd();
        let e = self.e();
        unsafe {
            assert_eq!(ma::ma_sound_init_from_file(e, c.as_ptr(), flags, group, std::ptr::null_mut(), s.as_mut_ptr()), OK, "ses dosyası");
        }
        s
    }
    fn reap(&mut self) {
        self.old.retain_mut(|l| unsafe {
            if ma::ma_sound_is_playing(l.s.as_ptr()) == 0 { ma::ma_sound_uninit(l.s.as_mut_ptr()); false } else { true }
        });
    }
    fn one_shot(&mut self, path: &Path, ch: Ch) {
        self.reap();
        let g = self.g(Self::ci(ch));
        let mut s = self.file_sound(path, ma::ma_sound_flags_MA_SOUND_FLAG_DECODE, g); // önbellekli, çözülmüş
        unsafe { ma::ma_sound_start(s.as_mut_ptr()); }
        self.old.push(Live { s, _ds: None });
    }
    fn fade_group(&mut self, i: usize, to: f32, fade: Duration) {
        let g = self.g(i);
        unsafe {
            if fade.is_zero() { ma::ma_sound_group_set_volume(g, to) }
            else { ma::ma_sound_group_set_fade_in_milliseconds(g, -1.0, to, fade.as_millis() as u64) }
        }
    }
}

impl Drop for Mini {
    fn drop(&mut self) {
        unsafe {
            for l in self.old.iter_mut().chain(self.bgm.iter_mut()) { ma::ma_sound_uninit(l.s.as_mut_ptr()); }
            for g in self.groups.iter_mut().rev() { ma::ma_sound_group_uninit(g.as_mut_ptr()); }
            ma::ma_engine_uninit(self.eng.as_mut_ptr());
        }
    }
}

impl Audio for Mini {
    fn name(&self) -> &'static str { "miniaudio" }
    fn play_bgm(&mut self, path: &Path, fade: Duration) {
        self.stop_bgm(fade);
        self.reap();
        let duck = self.duck_g();
        let mut live = if common::is_opus(path) {
            let mut ds = Box::new(OpusDs {
                // SAFETY: base aşağıda ma_data_source_init ile kurulur.
                base: unsafe { std::mem::zeroed() },
                file: common::opus_file::OpusFile::open(path, true).expect("opus açılamadı"),
                buf: Vec::new(), pos: 0, cursor: 0,
            });
            let mut s = snd();
            let e = self.e();
            unsafe {
                let mut cfg = ma::ma_data_source_config_init();
                cfg.vtable = &VTABLE;
                assert_eq!(ma::ma_data_source_init(&cfg, (&mut *ds) as *mut OpusDs as *mut c_void), OK);
                assert_eq!(ma::ma_sound_init_from_data_source(e, (&mut *ds) as *mut OpusDs as *mut c_void, 0, duck, s.as_mut_ptr()), OK);
            }
            Live { s, _ds: Some(ds) }
        } else {
            let s = self.file_sound(path, ma::ma_sound_flags_MA_SOUND_FLAG_STREAM, duck);
            unsafe { ma::ma_sound_set_looping(s.as_ptr() as *mut _, 1); }
            Live { s, _ds: None }
        };
        unsafe {
            if !fade.is_zero() { ma::ma_sound_set_fade_in_milliseconds(live.s.as_mut_ptr(), 0.0, 1.0, fade.as_millis() as u64); }
            ma::ma_sound_start(live.s.as_mut_ptr());
        }
        self.bgm = Some(live);
    }
    fn stop_bgm(&mut self, fade: Duration) {
        if let Some(mut l) = self.bgm.take() {
            unsafe { ma::ma_sound_stop_with_fade_in_milliseconds(l.s.as_mut_ptr(), fade.as_millis().max(2) as u64); }
            self.old.push(l);
        }
    }
    fn play_sfx(&mut self, idx: usize) { self.one_shot(&common::sfx_path(idx), Ch::Sfx); }
    fn play_voice(&mut self) { self.one_shot(&common::asset("voice.ogg"), Ch::Voice); }
    fn play_ui(&mut self) { self.one_shot(&common::asset("ui.ogg"), Ch::Ui); }
    fn play_ambience_loop(&mut self) {
        let g = self.g(Self::ci(Ch::Ambience));
        let mut s = self.file_sound(&common::asset("ambience.ogg"), ma::ma_sound_flags_MA_SOUND_FLAG_STREAM, g);
        unsafe { ma::ma_sound_set_looping(s.as_mut_ptr(), 1); ma::ma_sound_start(s.as_mut_ptr()); }
        self.old.push(Live { s, _ds: None });
    }
    fn set_volume(&mut self, ch: Ch, v: f32, fade: Duration) { self.fade_group(Self::ci(ch), v, fade); }
    fn duck(&mut self, on: bool) { self.fade_group(6, if on { 0.3 } else { 1.0 }, Duration::from_millis(300)); }
    fn shutdown(&mut self) { std::thread::sleep(Duration::from_millis(200)); }
}

/// Adayı kur: (motor, isteğe bağlı çıkış kaydı). Masaüstü ikilisi ve Android uygulaması kullanır.
pub fn make(want_tap: bool) -> (Box<dyn Audio>, Option<common::TapReader>) {
        let (tap, reader) = if want_tap { let (t, r) = common::tap(25); (Some(t), Some(r)) } else { (None, None) };
        let mut m = Mini::new(tap);
        for i in 0..8 {
            let g = m.g(Mini::ci(Ch::Sfx));
            let s = m.file_sound(&common::sfx_path(i), ma::ma_sound_flags_MA_SOUND_FLAG_DECODE, g);
            m.old.push(Live { s, _ds: None }); // başlatılmadı → reap bırakır, önbellek kalır
        }
        (Box::new(m) as Box<dyn Audio>, reader)
    }

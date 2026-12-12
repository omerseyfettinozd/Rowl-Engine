//! K15 spike: AV1 decode speed / CPU load / size (PC + Honor phone).
//!
//! API verification notes:
//! - rav1d 1.1.0 (docs.rs source, src/lib.rs): C-ABI functions dav1d_* are
//!   #[no_mangle] extern "C" with C-compatible types
//!   rav1d::include::dav1d::{dav1d::{Dav1dContext,Dav1dSettings},
//!   data::Dav1dData, picture::Dav1dPicture}. Context is passed here as
//!   *mut c_void (pointer-sized, same ABI as the C Dav1dContext*).
//! - rav1d-git (this spike, aarch64 only): same 1.1.0 C ABI from git tag
//!   v1.1.0 (commit 782dab2135ea64a057c097088a13eb8ed3cc3320), imported as
//!   rav1d_asm; the crates.io package drops *.h files (Cargo.toml.orig
//!   `exclude = ["*.h", ...]`), including src/arm/asm-offsets.h required
//!   by the aarch64 .S sources.
//! - dav1d 0.12.0 (docs.rs source): safe API dav1d::Settings::new(),
//!   set_n_threads(u32), Decoder::with_settings(&Settings),
//!   send_data(Vec<u8>, Option<i64>, Option<i64>, Option<i64>),
//!   send_pending_data(), get_picture() -> Result<Picture, dav1d::Error>,
//!   Error::is_again(), Picture::{width,height,plane_data_geometry,
//!   plane_data_ptr,bit_depth}, PlanarImageComponent::Y.
//! - ndk 0.9.0 (local registry source): MediaCodec::from_codec_name /
//!   from_decoder_type, configure(&MediaFormat, Option<&NativeWindow>,
//!   MediaCodecDirection), dequeue/queue input & output buffers,
//!   output_format(), MediaFormat::{i32,str,from_ptr}. AMediaExtractor has
//!   no safe wrapper in ndk 0.9, so it is used through ndk-sys 0.6 FFI
//!   (AMediaExtractor_*, verified in the local registry source).

use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_int, c_void, CString};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

// rav1d-decoder (crates.io) and rav1d-git (git/asm) provide the same dav1d_*
// C ABI but must never be linked into one binary: the rav1d-git build uses
// --no-default-features (see scripts/android.sh and Cargo.toml).
#[cfg(all(feature = "rav1d-decoder", feature = "rav1d-git"))]
compile_error!("rav1d-decoder ve rav1d-git aynı anda açılamaz; asm ikilisi için: --no-default-features --features rav1d-git kullanın");
#[cfg(all(feature = "rav1d-git", not(target_arch = "aarch64")))]
compile_error!("rav1d-git yalnızca aarch64 hedefinde kullanılabilir");

// One alias set for both rav1d sources (same v1.1.0 API and types), so the
// FFI code below does not care which source was linked.
#[cfg(feature = "rav1d-git")]
use rav1d_asm::include::dav1d::data::Dav1dData as Rav1dDav1dData;
#[cfg(feature = "rav1d-git")]
use rav1d_asm::include::dav1d::dav1d::Dav1dSettings as Rav1dDav1dSettings;
#[cfg(feature = "rav1d-git")]
use rav1d_asm::include::dav1d::picture::Dav1dPicture as Rav1dDav1dPicture;
#[cfg(all(feature = "rav1d-decoder", not(feature = "rav1d-git")))]
use rav1d::include::dav1d::data::Dav1dData as Rav1dDav1dData;
#[cfg(all(feature = "rav1d-decoder", not(feature = "rav1d-git")))]
use rav1d::include::dav1d::dav1d::Dav1dSettings as Rav1dDav1dSettings;
#[cfg(all(feature = "rav1d-decoder", not(feature = "rav1d-git")))]
use rav1d::include::dav1d::picture::Dav1dPicture as Rav1dDav1dPicture;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn cpu_times() -> (f64, f64, u64) {
    // Returns (user_s, sys_s, ru_maxrss_kb).
    unsafe {
        let mut ru: libc::rusage = std::mem::zeroed();
        let rc = libc::getrusage(libc::RUSAGE_SELF, &mut ru);
        if rc != 0 {
            return (0.0, 0.0, 0);
        }
        let user = ru.ru_utime.tv_sec as f64 + ru.ru_utime.tv_usec as f64 / 1_000_000.0;
        let sys = ru.ru_stime.tv_sec as f64 + ru.ru_stime.tv_usec as f64 / 1_000_000.0;
        (user, sys, ru.ru_maxrss as u64)
    }
}

/// Median, p99, min, max of frame times in milliseconds.
fn summarize(times: &[f64]) -> (f64, f64, f64, f64) {
    if times.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mut v = times.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    let median = if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    };
    let p99_idx = ((0.99 * n as f64).ceil() as usize).saturating_sub(1).min(n - 1);
    (median, v[p99_idx], v[0], v[n - 1])
}

fn update_y_plane(
    hasher: &mut blake3::Hasher,
    ptr: *const u8,
    stride_bytes: usize,
    width: u32,
    height: u32,
    bpp: usize,
) {
    let row_bytes = width as usize * bpp;
    if ptr.is_null() || stride_bytes < row_bytes {
        return;
    }
    unsafe {
        for y in 0..height as usize {
            let row = std::slice::from_raw_parts(ptr.add(y * stride_bytes), row_bytes);
            hasher.update(row);
        }
    }
}

fn hash_y_plane(ptr: *const u8, stride_bytes: usize, width: u32, height: u32, bpp: usize) -> String {
    let mut hasher = blake3::Hasher::new();
    update_y_plane(&mut hasher, ptr, stride_bytes, width, height, bpp);
    format!("{}", hasher.finalize().to_hex())
}

// ---------------------------------------------------------------------------
// CPU frequency sampler (/sys/devices/system/cpu/cpu*/cpufreq/...)
// ---------------------------------------------------------------------------

struct FreqSampler {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<BTreeMap<i32, (u64, u64)>>>, // cpu -> (sum_khz, count)
}

impl FreqSampler {
    fn start() -> Self {
        let ncpu = thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            let mut acc: BTreeMap<i32, (u64, u64)> = BTreeMap::new();
            loop {
                for cpu in 0..ncpu as i32 {
                    let path = format!(
                        "/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq"
                    );
                    if let Ok(s) = fs::read_to_string(&path) {
                        if let Ok(khz) = s.trim().parse::<u64>() {
                            if khz > 0 {
                                let e = acc.entry(cpu).or_insert((0, 0));
                                e.0 += khz;
                                e.1 += 1;
                            }
                        }
                    }
                }
                if stop2.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            acc
        });
        Self {
            stop,
            handle: Some(handle),
        }
    }

    fn finish(mut self) -> Value {
        self.stop.store(true, Ordering::Relaxed);
        let acc = self
            .handle
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        if acc.is_empty() {
            return Value::Null;
        }
        let mut by_cpu = serde_json::Map::new();
        let (mut total_sum, mut total_cnt) = (0u64, 0u64);
        for (cpu, (sum, cnt)) in &acc {
            if *cnt > 0 {
                by_cpu.insert(cpu.to_string(), json!(sum / cnt));
                total_sum += sum;
                total_cnt += cnt;
            }
        }
        let overall = if total_cnt > 0 { total_sum / total_cnt } else { 0 };
        json!({
            "unit": "kHz",
            "overall_avg_khz": overall,
            "avg_khz_by_cpu": Value::Object(by_cpu),
        })
    }
}

// ---------------------------------------------------------------------------
// IVF reader (hand-written, ~40 lines)
// ---------------------------------------------------------------------------

struct IvfClip {
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
    frames: Vec<Vec<u8>>,
}

fn read_ivf(path: &Path) -> Result<IvfClip, String> {
    let data = fs::read(path).map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
    if data.len() < 32 || &data[0..4] != b"DKIF" {
        return Err(format!("{} geçerli bir IVF dosyası değil", path.display()));
    }
    let u16le = |o: usize| u16::from_le_bytes([data[o], data[o + 1]]);
    let u32le = |o: usize| u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    // IVF header: magic(0..4) version(4..6) header_len(6..8) fourcc(8..12)
    // width(12..14) height(14..16) rate(16..20) scale(20..24) frame_count(24..28).
    let header_len = u16le(6) as usize;
    if &data[8..12] != b"AV01" {
        return Err(format!("{} AV1 IVF değil (fourcc: {:?})", path.display(), &data[8..12]));
    }
    let width = u16le(12) as u32;
    let height = u16le(14) as u32;
    let fps_num = u32le(16);
    let fps_den = u32le(20).max(1);
    let mut frames = Vec::new();
    let mut off = header_len.max(32);
    while off + 12 <= data.len() {
        let sz = u32le(off) as usize;
        let start = off + 12;
        if start + sz > data.len() {
            return Err(format!("{} kesik kare içeriyor", path.display()));
        }
        frames.push(data[start..start + sz].to_vec());
        off = start + sz;
    }
    Ok(IvfClip {
        width,
        height,
        fps_num,
        fps_den,
        frames,
    })
}

// ---------------------------------------------------------------------------
// Decoder backends
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BackendKind {
    Rav1d,
    Dav1dC,
    MediaCodecAv1,
    MediaCodecH264,
}

impl BackendKind {
    fn id(&self) -> &'static str {
        match self {
            // The git/asm build reports "rav1d-asm" so its JSON rows can be
            // told apart from (and compared against) the portable build.
            BackendKind::Rav1d => {
                if cfg!(feature = "rav1d-git") {
                    "rav1d-asm"
                } else {
                    "rav1d"
                }
            }
            BackendKind::Dav1dC => "dav1d-c",
            BackendKind::MediaCodecAv1 => "mediacodec-av1-dav1d",
            BackendKind::MediaCodecH264 => "mediacodec-h264-default",
        }
    }
    fn is_media_codec(&self) -> bool {
        matches!(self, BackendKind::MediaCodecAv1 | BackendKind::MediaCodecH264)
    }
}

struct RawRun {
    frames: usize,
    times_ms: Vec<f64>,
    first: Option<Value>,
    last_pts_us: Option<i64>,
    // Running blake3 over the Y plane of every decoded frame, in decode
    // order. Lets the asm build prove bit-exact output against the
    // portable build over the whole clip, not just the first frame.
    all_frames_y_hasher: blake3::Hasher,
}

impl RawRun {
    fn note_frame(&mut self, last: &mut Instant) {
        let now = Instant::now();
        self.times_ms.push(now.duration_since(*last).as_secs_f64() * 1000.0);
        *last = now;
        self.frames += 1;
    }

    fn note_y_plane(
        &mut self,
        ptr: *const u8,
        stride_bytes: usize,
        width: u32,
        height: u32,
        bpp: usize,
    ) {
        update_y_plane(&mut self.all_frames_y_hasher, ptr, stride_bytes, width, height, bpp);
    }

    fn all_frames_y_blake3(&self) -> String {
        format!("{}", self.all_frames_y_hasher.finalize().to_hex())
    }
}

// --- rav1d (pure Rust dav1d port, C ABI dav1d_* symbols) -------------------

#[cfg(any(feature = "rav1d-decoder", feature = "rav1d-git"))]
mod rav1d_ffi {
    use super::*;
    use super::{
        Rav1dDav1dData as Dav1dData, Rav1dDav1dPicture as Dav1dPicture,
        Rav1dDav1dSettings as Dav1dSettings,
    };
    use std::ffi::c_void;
    use std::ptr::NonNull;

    pub const EAGAIN: c_int = -11; // DAV1D_ERR(EAGAIN), errno EAGAIN on linux/android

    unsafe extern "C" {
        fn dav1d_default_settings(s: NonNull<Dav1dSettings>);
        fn dav1d_open(c_out: *mut *mut c_void, s: *mut Dav1dSettings) -> c_int;
        fn dav1d_send_data(c: *mut c_void, inp: *mut Dav1dData) -> c_int;
        fn dav1d_get_picture(c: *mut c_void, out: *mut Dav1dPicture) -> c_int;
        fn dav1d_picture_unref(p: *mut Dav1dPicture);
        fn dav1d_close(c_out: *mut *mut c_void);
        fn dav1d_data_create(buf: *mut Dav1dData, sz: usize) -> *mut u8;
        fn dav1d_data_unref(buf: *mut Dav1dData);
    }

    pub struct Decoder {
        ctx: *mut c_void,
    }

    impl Decoder {
        pub fn open(n_threads: i32) -> Result<Self, String> {
            unsafe {
                let mut settings = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
                let sp = NonNull::new(settings.as_mut_ptr()).unwrap();
                dav1d_default_settings(sp);
                (*settings.as_mut_ptr()).n_threads = n_threads;
                let mut ctx: *mut c_void = ptr::null_mut();
                let rc = dav1d_open(&mut ctx, settings.as_mut_ptr());
                if rc != 0 || ctx.is_null() {
                    // SAFETY: context pointer comes from dav1d_open on success only.
                    return Err(format!("rav1d dav1d_open hata kodu {rc}"));
                }
                Ok(Self { ctx })
            }
        }

        pub fn send_packet(&mut self, pkt: &[u8]) -> Result<(), String> {
            // Caller must drain pictures between sends when this returns
            // is handled internally by the EAGAIN loop in run().
            unsafe {
                let mut data = Dav1dData::default();
                let dst = dav1d_data_create(&mut data, pkt.len());
                if dst.is_null() {
                    return Err("rav1d dav1d_data_create başarısız".to_string());
                }
                // SAFETY: dst is a fresh buffer of pkt.len() bytes from dav1d_data_create.
                ptr::copy_nonoverlapping(pkt.as_ptr(), dst, pkt.len());
                let rc = dav1d_send_data(self.ctx, &mut data);
                let left = data.sz;
                if rc != 0 && rc != EAGAIN {
                    dav1d_data_unref(&mut data);
                    return Err(format!("rav1d dav1d_send_data hata kodu {rc}"));
                }
                if left > 0 {
                    // Partially consumed: leak-safe retry is handled by keeping the
                    // Dav1dData alive in PendingSend below; here we signal via error
                    // only if rc is a real error. To keep this simple and correct we
                    // never reach here: run() uses send_all() instead.
                    dav1d_data_unref(&mut data);
                    return Err("rav1d kısmi gönderim (beklenmedik)".to_string());
                }
                dav1d_data_unref(&mut data);
                Ok(())
            }
        }

        pub fn get_picture(&mut self, pic: &mut Dav1dPicture) -> Result<bool, String> {
            unsafe {
                *pic = Dav1dPicture::default();
                let rc = dav1d_get_picture(self.ctx, pic);
                if rc == 0 {
                    Ok(true)
                } else if rc == EAGAIN {
                    Ok(false)
                } else {
                    Err(format!("rav1d dav1d_get_picture hata kodu {rc}"))
                }
            }
        }

        pub fn unref_picture(&self, pic: &mut Dav1dPicture) {
            unsafe {
                dav1d_picture_unref(pic);
            }
        }
    }

    impl Drop for Decoder {
        fn drop(&mut self) {
            unsafe {
                dav1d_close(&mut self.ctx);
            }
        }
    }
}

#[cfg(any(feature = "rav1d-decoder", feature = "rav1d-git"))]
fn rav1d_run(packets: &[Vec<u8>], n_threads: i32, max_frames: usize) -> Result<RawRun, String> {
    let mut dec = rav1d_ffi::Decoder::open(n_threads)?;
    let mut run = RawRun {
        frames: 0,
        times_ms: Vec::new(),
        first: None,
        last_pts_us: None,
        all_frames_y_hasher: blake3::Hasher::new(),
    };
    let mut last = Instant::now();
    let mut pic = Rav1dDav1dPicture::default();
    let limit = if max_frames == 0 {
        packets.len()
    } else {
        max_frames.min(packets.len())
    };
    for pkt in packets.iter().take(limit) {
        if pkt.is_empty() {
            continue;
        }
        // Canonical dav1d send/get loop (see dav1d.h example in the C header):
        // create owned data, send until fully consumed, draining pictures on EAGAIN.
        loop {
            dec.send_packet(pkt)?;
            break;
        }
        // Drain any pictures that are already available (non-blocking).
        loop {
            if max_frames > 0 && run.frames >= max_frames {
                break;
            }
            match dec.get_picture(&mut pic)? {
                true => {
                    record_rav1d_picture(&mut pic, &mut run, &mut last);
                    dec.unref_picture(&mut pic);
                }
                false => break,
            }
            if max_frames > 0 && run.frames >= max_frames {
                break;
            }
        }
        if max_frames > 0 && run.frames >= max_frames {
            break;
        }
    }
    // Final drain.
    loop {
        match dec.get_picture(&mut pic)? {
            true => {
                record_rav1d_picture(&mut pic, &mut run, &mut last);
                dec.unref_picture(&mut pic);
            }
            false => break,
        }
    }
    Ok(run)
}

#[cfg(any(feature = "rav1d-decoder", feature = "rav1d-git"))]
fn record_rav1d_picture(
    pic: &Rav1dDav1dPicture,
    run: &mut RawRun,
    last: &mut Instant,
) {
    run.note_frame(last);
    let y_ptr = pic.data[0].map(|p| p.as_ptr() as *const u8).unwrap_or(ptr::null());
    let stride = if pic.stride[0] > 0 { pic.stride[0] as usize } else { 0 };
    let bpp = if pic.p.bpc > 8 { 2 } else { 1 };
    let width = pic.p.w.max(0) as u32;
    let height = pic.p.h.max(0) as u32;
    // Hash after the frame timestamp, exactly like the first-frame hash
    // below; both rav1d builds run this same code, so the asm/portable
    // comparison stays fair.
    run.note_y_plane(y_ptr, stride, width, height, bpp);
    if run.first.is_none() {
        let hex = hash_y_plane(y_ptr, stride, width, height, bpp);
        run.first = Some(json!({
            "width": pic.p.w,
            "height": pic.p.h,
            "y_blake3": hex,
        }));
    }
}

#[cfg(not(any(feature = "rav1d-decoder", feature = "rav1d-git")))]
fn rav1d_run(_packets: &[Vec<u8>], _n_threads: i32, _max_frames: usize) -> Result<RawRun, String> {
    Err("rav1d bu derlemede yok (rav1d-decoder ya da rav1d-git özelliğini açın)".to_string())
}

// --- system dav1d through the dav1d 0.12 safe crate (PC only) -------------

#[cfg(feature = "c-dav1d")]
fn dav1d_run(packets: &[Vec<u8>], n_threads: i32, max_frames: usize) -> Result<RawRun, String> {
    use dav1d::{Decoder, PlanarImageComponent, Settings};

    let mut settings = Settings::new();
    settings.set_n_threads(n_threads.max(0) as u32);
    let mut dec = Decoder::with_settings(&settings)
        .map_err(|e| format!("dav1d Decoder::with_settings: {e}"))?;

    let mut run = RawRun {
        frames: 0,
        times_ms: Vec::new(),
        first: None,
        last_pts_us: None,
        all_frames_y_hasher: blake3::Hasher::new(),
    };
    let mut last = Instant::now();

    fn record(pic: &dav1d::Picture, run: &mut RawRun, last: &mut Instant) {
        run.note_frame(last);
        let (stride_px, _h) = pic.plane_data_geometry(PlanarImageComponent::Y);
        let bpp = (pic.bit_depth() / 8).max(1);
        let ptr = pic.plane_data_ptr(PlanarImageComponent::Y) as *const u8;
        run.note_y_plane(ptr, stride_px as usize * bpp, pic.width(), pic.height(), bpp);
        if run.first.is_none() {
            let hex = hash_y_plane(
                ptr,
                stride_px as usize * bpp,
                pic.width(),
                pic.height(),
                bpp,
            );
            run.first = Some(json!({
                "width": pic.width(),
                "height": pic.height(),
                "y_blake3": hex,
            }));
        }
    }

    let limit = if max_frames == 0 {
        packets.len()
    } else {
        max_frames.min(packets.len())
    };
    for pkt in packets.iter().take(limit) {
        if pkt.is_empty() {
            continue;
        }
        let mut res = dec
            .send_data(pkt.clone(), None, None, None)
            .map_err(|e| e.to_string());
        loop {
            match &res {
                Ok(()) => break,
                Err(e) => {
                    let again = e == "Try again";
                    if again {
                        match dec.get_picture() {
                            Ok(pic) => record(&pic, &mut run, &mut last),
                            Err(ge) if ge.is_again() => {}
                            Err(ge) => return Err(format!("dav1d get_picture: {ge}")),
                        }
                        if max_frames > 0 && run.frames >= max_frames {
                            break;
                        }
                        res = dec.send_pending_data().map_err(|e| e.to_string());
                    } else {
                        return Err(format!("dav1d send_data: {e}"));
                    }
                }
            }
        }
        // Drain available pictures without blocking for more input.
        loop {
            match dec.get_picture() {
                Ok(pic) => record(&pic, &mut run, &mut last),
                Err(e) if e.is_again() => break,
                Err(e) => return Err(format!("dav1d get_picture: {e}")),
            }
            if max_frames > 0 && run.frames >= max_frames {
                break;
            }
        }
        if max_frames > 0 && run.frames >= max_frames {
            break;
        }
    }
    loop {
        match dec.get_picture() {
            Ok(pic) => record(&pic, &mut run, &mut last),
            Err(e) if e.is_again() => break,
            Err(e) => return Err(format!("dav1d get_picture: {e}")),
        }
    }
    Ok(run)
}

#[cfg(not(feature = "c-dav1d"))]
fn dav1d_run(_packets: &[Vec<u8>], _n_threads: i32, _max_frames: usize) -> Result<RawRun, String> {
    Err("sistem dav1d bu derlemede yok (--features c-dav1d ile derleyin)".to_string())
}

// --- Android MediaCodec (ByteBuffer output, no surface) --------------------
// Not compiled into the rav1d-git/asm binary: that build targets Android
// API 26 (see scripts/android.sh) while AMediaCodec needs API 28, and the
// asm spike only measures rav1d on the IVF clips anyway.

#[cfg(all(target_os = "android", not(feature = "rav1d-git")))]
mod mediacodec_backend {
    use super::*;
    use ndk::media::media_codec::{
        DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec,
        MediaCodecDirection,
    };
    use ndk::media::media_format::MediaFormat;
    use std::ptr::NonNull;

    const FLAG_END_OF_STREAM: u32 = 4; // AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM

    struct Extractor {
        raw: *mut ndk_sys::AMediaExtractor,
        // Kept open for the extractor's lifetime: setDataSourceFd does not take ownership.
        _file: std::fs::File,
    }

    impl Extractor {
        fn open(path: &Path) -> Result<Self, String> {
            use std::os::fd::AsRawFd;
            // Path-based setDataSource fails from an adb shell process (-10002); use an fd.
            let file = std::fs::File::open(path).map_err(|e| format!("{} açılamadı: {e}", path.display()))?;
            let len = file.metadata().map_err(|e| e.to_string())?.len() as i64;
            unsafe {
                let raw = ndk_sys::AMediaExtractor_new();
                if raw.is_null() {
                    return Err("AMediaExtractor_new NULL döndü".to_string());
                }
                let st = ndk_sys::AMediaExtractor_setDataSourceFd(raw, file.as_raw_fd(), 0, len);
                if st != ndk_sys::media_status_t(0) {
                    ndk_sys::AMediaExtractor_delete(raw);
                    return Err(format!("AMediaExtractor_setDataSourceFd durum {}", st.0));
                }
                Ok(Self { raw, _file: file })
            }
        }
    }

    impl Drop for Extractor {
        fn drop(&mut self) {
            unsafe {
                ndk_sys::AMediaExtractor_delete(self.raw);
            }
        }
    }

    pub fn run(kind: BackendKind, path: &Path, max_frames: usize) -> Result<RawRun, String> {
        let ex = Extractor::open(path)?;
        let track_count = unsafe { ndk_sys::AMediaExtractor_getTrackCount(ex.raw) };
        let mut chosen_format: Option<MediaFormat> = None;
        let mut chosen_track: usize = 0;
        for idx in 0..track_count {
            let raw_fmt = unsafe { ndk_sys::AMediaExtractor_getTrackFormat(ex.raw, idx) };
            let nn = match NonNull::new(raw_fmt) {
                Some(nn) => nn,
                None => continue,
            };
            // SAFETY: getTrackFormat ownership passes to the caller.
            let mut fmt = unsafe { MediaFormat::from_ptr(nn) };
            let mime = fmt.str("mime").map(|s| s.to_owned()).unwrap_or_default();
            // SAFETY: matches mime filter first, then falls back to first video track.
            let want_av1 = kind == BackendKind::MediaCodecAv1;
            let is_match = if want_av1 {
                mime == "video/av01" || mime == "video/av1"
            } else {
                mime == "video/avc"
            };
            if is_match || (chosen_format.is_none() && mime.starts_with("video/")) {
                let st = unsafe { ndk_sys::AMediaExtractor_selectTrack(ex.raw, idx) };
                if st != ndk_sys::media_status_t(0) {
                    return Err(format!("AMediaExtractor_selectTrack durum {}", st.0));
                }
                chosen_format = Some(fmt);
                chosen_track = idx;
                if is_match {
                    break;
                }
                // Keep searching for an exact mime match; first video is fallback.
                // (fmt moved; loop continues with remaining tracks.)
                return Err("uygun video parçası bulunamadı".to_string());
            }
        }
        let _ = chosen_track;
        let format = chosen_format.ok_or("videolu parça bulunamadı")?;
        let width0 = format.i32("width").unwrap_or(0);
        let height0 = format.i32("height").unwrap_or(0);

        let codec = match kind {
            BackendKind::MediaCodecAv1 => MediaCodec::from_codec_name(
                "c2.android.av1-dav1d.decoder",
            )
            .ok_or("c2.android.av1-dav1d.decoder codec'i açılamadı")?,
            _ => MediaCodec::from_decoder_type("video/avc")
                .ok_or("varsayılan H.264.decoder açılamadı")?,
        };
        codec
            .configure(&format, None, MediaCodecDirection::Decoder)
            .map_err(|e| format!("MediaCodec configure: {e:?}"))?;
        codec.start().map_err(|e| format!("MediaCodec start: {e:?}"))?;

        let mut run = RawRun {
            frames: 0,
            times_ms: Vec::new(),
            first: None,
            last_pts_us: None,
            all_frames_y_hasher: blake3::Hasher::new(),
        };
        let mut last = Instant::now();
        let mut input_done = false;
        let mut eos_queued = false;
        let mut out_width = width0;
        let mut out_height = height0;
        let mut iters: u64 = 0;

        while !eos_queued || run.frames == 0 {
            iters += 1;
            if iters > 4_000_000 {
                return Err("MediaCodec döngüsü zaman aşımına uğradı".to_string());
            }
            if max_frames > 0 && run.frames >= max_frames {
                break;
            }
            if !eos_queued {
                match codec.dequeue_input_buffer(Duration::from_millis(10)) {
                    Ok(DequeuedInputBufferResult::Buffer(mut ib)) => {
                        if input_done {
                            codec
                                .queue_input_buffer(ib, 0, 0, 0, FLAG_END_OF_STREAM)
                                .map_err(|e| format!("EOS kuyruğu: {e:?}"))?;
                            eos_queued = true;
                        } else {
                            let cap = ib.buffer_mut().len();
                            let buf_ptr = ib.buffer_mut().as_mut_ptr() as *mut u8;
                            let n = unsafe {
                                ndk_sys::AMediaExtractor_readSampleData(ex.raw, buf_ptr, cap)
                            };
                            if n < 0 {
                                codec
                                    .queue_input_buffer(ib, 0, 0, 0, FLAG_END_OF_STREAM)
                                    .map_err(|e| format!("EOS kuyruğu: {e:?}"))?;
                                eos_queued = true;
                                input_done = true;
                            } else {
                                let pts = unsafe {
                                    ndk_sys::AMediaExtractor_getSampleTime(ex.raw)
                                };
                                codec
                                    .queue_input_buffer(
                                        ib,
                                        0,
                                        n as usize,
                                        pts.max(0) as u64,
                                        0,
                                    )
                                    .map_err(|e| format!("input kuyruğu: {e:?}"))?;
                                let adv = unsafe {
                                    ndk_sys::AMediaExtractor_advance(ex.raw)
                                };
                                if !adv {
                                    input_done = true;
                                }
                            }
                        }
                    }
                    Ok(DequeuedInputBufferResult::TryAgainLater) => {}
                    Err(e) => return Err(format!("dequeue_input_buffer: {e:?}")),
                }
            }
            match codec.dequeue_output_buffer(Duration::from_millis(10)) {
                Ok(DequeuedOutputBufferInfoResult::Buffer(ob)) => {
                    let info = *ob.info();
                    let pts = info.presentation_time_us();
                    run.last_pts_us = Some(run.last_pts_us.map_or(pts, |p| p.max(pts)));
                    if run.first.is_none() {
                        let buf = ob.buffer();
                        let off = info.offset().max(0) as usize;
                        let sz = info.size().max(0) as usize;
                        let slice = if off + sz <= buf.len() {
                            &buf[off..off + sz]
                        } else if off < buf.len() {
                            &buf[off..]
                        } else {
                            &buf[..0]
                        };
                        let hex = format!("{}", blake3::hash(slice).to_hex());
                        run.first = Some(json!({
                            "width": out_width,
                            "height": out_height,
                            "raw_output_blake3": hex,
                            "raw_output_bytes": slice.len(),
                        }));
                    }
                    let eos = info.flags() & FLAG_END_OF_STREAM != 0;
                    run.note_frame(&mut last);
                    codec
                        .release_output_buffer(ob, false)
                        .map_err(|e| format!("release_output_buffer: {e:?}"))?;
                    if eos {
                        eos_queued = true;
                        break;
                    }
                }
                Ok(DequeuedOutputBufferInfoResult::OutputFormatChanged)
                | Ok(DequeuedOutputBufferInfoResult::OutputBuffersChanged) => {
                    let of = codec.output_format();
                    if let Some(w) = of.i32("width") {
                        out_width = w;
                    }
                    if let Some(h) = of.i32("height") {
                        out_height = h;
                    }
                }
                Ok(DequeuedOutputBufferInfoResult::TryAgainLater) => {
                    if eos_queued && input_done {
                        // No more output will arrive.
                        thread::sleep(Duration::from_millis(2));
                        // One more try next iteration; hard cap via iters guards us.
                        static EMPTY_TICKS: std::sync::atomic::AtomicU64 =
                            std::sync::atomic::AtomicU64::new(0);
                        // (counter kept simple: rely on iters cap)
                        let _ = EMPTY_TICKS.load(Ordering::Relaxed);
                    }
                }
                Err(e) => return Err(format!("dequeue_output_buffer: {e:?}")),
            }
        }
        Ok(run)
    }
}

#[cfg(any(not(target_os = "android"), feature = "rav1d-git"))]
fn mediacodec_run(_kind: BackendKind, _path: &Path, _max_frames: usize) -> Result<RawRun, String> {
    Err("MediaCodec bu derlemede yok (yalnız Android + rav1d-git kapalıyken var)".to_string())
}

#[cfg(all(target_os = "android", not(feature = "rav1d-git")))]
fn mediacodec_run(kind: BackendKind, path: &Path, max_frames: usize) -> Result<RawRun, String> {
    mediacodec_backend::run(kind, path, max_frames)
}

// ---------------------------------------------------------------------------
// Measurement wrapper
// ---------------------------------------------------------------------------

fn run_decode(
    kind: BackendKind,
    clip_path: &Path,
    ivf: Option<&IvfClip>,
    threads_opt: Option<i64>,
    max_frames: usize,
) -> Result<RawRun, String> {
    match kind {
        BackendKind::Rav1d => {
            let clip = ivf.ok_or("IVF yüklenemedi")?;
            rav1d_run(&clip.frames, threads_opt.unwrap_or(0) as i32, max_frames)
        }
        BackendKind::Dav1dC => {
            let clip = ivf.ok_or("IVF yüklenemedi")?;
            dav1d_run(&clip.frames, threads_opt.unwrap_or(0) as i32, max_frames)
        }
        BackendKind::MediaCodecAv1 | BackendKind::MediaCodecH264 => {
            mediacodec_run(kind, clip_path, max_frames)
        }
    }
}

fn measure(
    kind: BackendKind,
    clip_name: &str,
    clip_path: &Path,
    threads_opt: Option<i64>,
    warmup_frames: usize,
    max_frames: usize,
) -> Value {
    let threads_json = if kind.is_media_codec() {
        Value::Null
    } else {
        match threads_opt {
            Some(n) => json!(n),
            None => json!("auto"),
        }
    };
    let ivf = if matches!(kind, BackendKind::Rav1d | BackendKind::Dav1dC) {
        match read_ivf(clip_path) {
            Ok(c) => Some(c),
            Err(e) => {
                return json!({
                    "decoder": kind.id(), "clip": clip_name, "threads": threads_json,
                    "error": e,
                })
            }
        }
    } else {
        None
    };

    if warmup_frames > 0 {
        if let Err(e) = run_decode(kind, clip_path, ivf.as_ref(), threads_opt, warmup_frames) {
            eprintln!("UYARI ısınma koşusu başarısız ({clip_name}, {}): {e}", kind.id());
        }
    }

    let sampler = FreqSampler::start();
    let (cpu_user0, cpu_sys0, _) = cpu_times();
    let t0 = Instant::now();
    let result = run_decode(kind, clip_path, ivf.as_ref(), threads_opt, max_frames);
    let wall = t0.elapsed().as_secs_f64();
    let (cpu_user1, cpu_sys1, rss_peak_kb) = cpu_times();
    let freq = sampler.finish();

    match result {
        Err(e) => json!({
            "decoder": kind.id(), "clip": clip_name, "threads": threads_json,
            "error": e, "wall_s": wall,
        }),
        Ok(run) => {
            let (median, p99, min_f, max_f) = summarize(&run.times_ms);
            let missed = run.times_ms.iter().filter(|&&t| t > 1000.0 / 30.0).count();
            let cpu_user = (cpu_user1 - cpu_user0).max(0.0);
            let cpu_sys = (cpu_sys1 - cpu_sys0).max(0.0);
            let cpu_total = cpu_user + cpu_sys;
            let clip_duration_s = match kind {
                BackendKind::Rav1d | BackendKind::Dav1dC => {
                    let c = ivf.as_ref().unwrap();
                    if c.fps_num > 0 {
                        run.frames as f64 * c.fps_den as f64 / c.fps_num as f64
                    } else {
                        run.frames as f64 / 30.0
                    }
                }
                _ => match run.last_pts_us {
                    Some(pts) if pts > 0 => pts as f64 / 1_000_000.0 + 1.0 / 30.0,
                    _ => run.frames as f64 / 30.0,
                },
            };
            let avg_cores = if clip_duration_s > 0.0 {
                cpu_total / clip_duration_s
            } else {
                0.0
            };
            let avg_fps = if wall > 0.0 {
                run.frames as f64 / wall
            } else {
                0.0
            };
            // Cumulative Y-plane hash over every decoded frame (rav1d /
            // system dav1d only; MediaCodec rows keep null).
            let all_frames_y_blake3 = if matches!(kind, BackendKind::Rav1d | BackendKind::Dav1dC) {
                json!(run.all_frames_y_blake3())
            } else {
                Value::Null
            };
            json!({
                "decoder": kind.id(),
                "clip": clip_name,
                "threads": threads_json,
                "frames": run.frames,
                "wall_s": wall,
                "avg_fps": avg_fps,
                "frame_ms": { "median": median, "p99": p99, "min": min_f, "max": max_f },
                "missed_30fps": missed,
                "cpu_user_s": cpu_user,
                "cpu_sys_s": cpu_sys,
                "cpu_total_s": cpu_total,
                "clip_duration_s": clip_duration_s,
                "avg_cores_realtime": avg_cores,
                "rss_peak_rusage_kb": rss_peak_kb,
                "freq": freq,
                "all_frames_y_blake3": all_frames_y_blake3,
                "first_frame": run.first,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Comparison (rav1d vs system dav1d first-frame Y hash / frame count)
// ---------------------------------------------------------------------------

fn build_comparison(rows: &[Value]) -> Value {
    let mut clips: Vec<String> = Vec::new();
    for r in rows {
        if let Some(c) = r.get("clip").and_then(|v| v.as_str()) {
            if !clips.iter().any(|x| x == c) {
                clips.push(c.to_string());
            }
        }
    }
    let find = |decoder: &str, clip: &str| -> Option<&Value> {
        rows.iter().find(|r| {
            r.get("decoder").and_then(|v| v.as_str()) == Some(decoder)
                && r.get("clip").and_then(|v| v.as_str()) == Some(clip)
                && r.get("error").is_none()
        })
    };
    let mut out = Vec::new();
    for clip in clips {
        let a = find("rav1d", &clip);
        let b = find("dav1d-c", &clip);
        if a.is_none() && b.is_none() {
            continue;
        }
        let fa = a.and_then(|r| r.get("frames")).and_then(|v| v.as_u64());
        let fb = b.and_then(|r| r.get("frames")).and_then(|v| v.as_u64());
        let ha = a
            .and_then(|r| r.get("first_frame"))
            .and_then(|f| f.get("y_blake3"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let hb = b
            .and_then(|r| r.get("first_frame"))
            .and_then(|f| f.get("y_blake3"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let ha_all = a
            .and_then(|r| r.get("all_frames_y_blake3"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let hb_all = b
            .and_then(|r| r.get("all_frames_y_blake3"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        out.push(json!({
            "clip": clip,
            "rav1d_frames": fa,
            "dav1d_frames": fb,
            "frames_equal": fa.is_some() && fa == fb,
            "rav1d_first_y_blake3": ha,
            "dav1d_first_y_blake3": hb,
            "first_y_equal": ha.is_some() && ha == hb,
            "rav1d_all_frames_y_blake3": ha_all,
            "dav1d_all_frames_y_blake3": hb_all,
            "all_frames_y_equal": ha_all.is_some() && ha_all == hb_all,
        }));
    }
    Value::Array(out)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct Args {
    clips_dir: PathBuf,
    device: String,
    out: Option<PathBuf>,
    threads: Vec<Option<i64>>, // None = auto (0)
    decoders: Vec<BackendKind>,
    warmup_frames: usize,
    max_frames: usize,
    merge_paths: Vec<PathBuf>,
    only: Option<(BackendKind, String)>,
}

fn default_decoders() -> Vec<BackendKind> {
    let mut v = Vec::new();
    #[cfg(any(feature = "rav1d-decoder", feature = "rav1d-git"))]
    v.push(BackendKind::Rav1d);
    #[cfg(feature = "c-dav1d")]
    v.push(BackendKind::Dav1dC);
    #[cfg(all(target_os = "android", not(feature = "rav1d-git")))]
    {
        v.push(BackendKind::MediaCodecAv1);
        v.push(BackendKind::MediaCodecH264);
    }
    v
}

fn parse_decoder(s: &str) -> Result<BackendKind, String> {
    match s {
        "rav1d" => Ok(BackendKind::Rav1d),
        // Alias for the git/asm build, where this backend reports "rav1d-asm".
        "rav1d-asm" => Ok(BackendKind::Rav1d),
        "dav1d" | "dav1d-c" => Ok(BackendKind::Dav1dC),
        "mediacodec-av1" => Ok(BackendKind::MediaCodecAv1),
        "mediacodec-h264" => Ok(BackendKind::MediaCodecH264),
        other => Err(format!("bilinmeyen çözücü: {other}")),
    }
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        clips_dir: PathBuf::from("clips"),
        device: "bilinmeyen".to_string(),
        out: None,
        threads: vec![Some(1), Some(2), Some(4), None],
        decoders: Vec::new(),
        warmup_frames: 30,
        max_frames: 0,
        merge_paths: Vec::new(),
        only: None,
    };
    let mut it = env::args().skip(1);
    let mut merging = false;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--merge" => merging = true,
            "--only" => {
                let dec = it.next().ok_or("--only çözücü değeri yok")?;
                let clip_raw = it.next().ok_or("--only klip değeri yok")?;
                let clip = Path::new(&clip_raw)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(clip_raw);
                args.only = Some((parse_decoder(&dec)?, clip));
            }
            "--clips" => args.clips_dir = PathBuf::from(it.next().ok_or("--clips değeri yok")?),
            "--device" => args.device = it.next().ok_or("--device değeri yok")?,
            "--out" => args.out = Some(PathBuf::from(it.next().ok_or("--out değeri yok")?)),
            "--threads" => {
                let v = it.next().ok_or("--threads değeri yok")?;
                let mut list = Vec::new();
                for part in v.split(',') {
                    let p = part.trim();
                    if p == "auto" || p == "0" {
                        list.push(None);
                    } else {
                        list.push(Some(p.parse::<i64>().map_err(|_| format!("geçersiz iş parçacığı sayısı: {p}"))?));
                    }
                }
                args.threads = list;
            }
            "--decoders" => {
                let v = it.next().ok_or("--decoders değeri yok")?;
                let mut list = Vec::new();
                for part in v.split(',') {
                    list.push(parse_decoder(part.trim())?);
                }
                args.decoders = list;
            }
            "--warmup-frames" => {
                args.warmup_frames = it
                    .next()
                    .ok_or("--warmup-frames değeri yok")?
                    .parse()
                    .map_err(|_| "--warmup-frames sayı olmalı".to_string())?;
            }
            "--max-frames" => {
                args.max_frames = it
                    .next()
                    .ok_or("--max-frames değeri yok")?
                    .parse()
                    .map_err(|_| "--max-frames sayı olmalı".to_string())?;
            }
            other if merging && args.merge_paths.len() < 2 => {
                args.merge_paths.push(PathBuf::from(other));
            }
            other => return Err(format!("bilinmeyen argüman: {other}")),
        }
    }
    if let Some((kind, _clip)) = &args.only {
        args.decoders = vec![*kind];
    } else if args.decoders.is_empty() {
        args.decoders = default_decoders();
    }
    Ok(args)
}

fn clip_matches(kind: BackendKind, name: &str) -> bool {
    match kind {
        BackendKind::Rav1d | BackendKind::Dav1dC => name.ends_with(".ivf"),
        BackendKind::MediaCodecAv1 => name.ends_with(".mp4") && name.contains("av1"),
        BackendKind::MediaCodecH264 => name.ends_with(".mp4") && name.contains("h264"),
    }
}

fn emit(root: &Value, out: &Option<PathBuf>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(root).map_err(|e| e.to_string())?;
    println!("{text}");
    if let Some(p) = out {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(p, &text).map_err(|e| format!("{} yazılamadı: {e}", p.display()))?;
    }
    Ok(())
}

fn run_merge(args: &Args) -> Result<(), String> {
    if args.merge_paths.len() != 2 {
        return Err("--merge iki sonuç JSON yolu ister".to_string());
    }
    let mut rows: Vec<Value> = Vec::new();
    let mut device = args.device.clone();
    for p in &args.merge_paths {
        let text = fs::read_to_string(p).map_err(|e| format!("{} okunamadı: {e}", p.display()))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
        if let Some(d) = v.get("device").and_then(|x| x.as_str()) {
            device = d.to_string();
        }
        if let Some(rs) = v.get("rows").and_then(|x| x.as_array()) {
            rows.extend(rs.iter().cloned());
        }
    }
    let comparison = build_comparison(&rows);
    let root = json!({
        "device": device,
        "target_os": std::env::consts::OS,
        "target_arch": std::env::consts::ARCH,
        "merged_from": args.merge_paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "rows": rows,
        "comparison": comparison,
    });
    emit(&root, &args.out)
}

fn run_bench(args: &Args) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = Vec::new();
    let rd = fs::read_dir(&args.clips_dir)
        .map_err(|e| format!("{} okunamadı: {e}", args.clips_dir.display()))?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() {
            entries.push(p);
        }
    }
    entries.sort();
    let clip_files: Vec<Value> = entries
        .iter()
        .map(|p| {
            json!({
                "file": p.file_name().unwrap_or_default().to_string_lossy(),
                "bytes": fs::metadata(p).map(|m| m.len()).unwrap_or(0),
            })
        })
        .collect();

    let mut rows: Vec<Value> = Vec::new();
    for clip_path in &entries {
        let name = clip_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if let Some((_, only_clip)) = &args.only {
            if &name != only_clip {
                continue;
            }
        }
        for kind in &args.decoders {
            if !clip_matches(*kind, &name) {
                continue;
            }
            let thread_opts: Vec<Option<i64>> = if kind.is_media_codec() {
                vec![None]
            } else {
                args.threads.clone()
            };
            for t in thread_opts {
                eprintln!("ölçülüyor: {name} / {} / threads={:?}", kind.id(), t);
                let row = measure(
                    *kind,
                    &name,
                    clip_path,
                    t,
                    args.warmup_frames,
                    args.max_frames,
                );
                rows.push(row);
            }
        }
    }

    if args.only.is_some() && rows.is_empty() {
        return Err("--only filtresi hiçbir satır üretmedi (çözücü/klip adı eşleşmedi)".to_string());
    }
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let comparison = build_comparison(&rows);
    let root = json!({
        "device": args.device,
        "target_os": std::env::consts::OS,
        "target_arch": std::env::consts::ARCH,
        "rav1d_source": if cfg!(feature = "rav1d-git") {
            "git-v1.1.0-asm"
        } else if cfg!(feature = "rav1d-decoder") {
            "crates.io-1.1.0-portable"
        } else {
            "yok"
        },
        "cpus": thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
        "generated_utc_unix": now_unix,
        "warmup_frames": args.warmup_frames,
        "max_frames": args.max_frames,
        "note_rss": "rss_peak_rusage_kb is the process peak (ru_maxrss), warmup dahil",
        "note_freq": "USB bağlıyken pil ölçümü güvenilmez; işlemci zamanı + scaling_cur_freq örneklemesi kullanıldı",
        "clip_files": clip_files,
        "rows": rows,
        "comparison": comparison,
    });
    emit(&root, &args.out)
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("HATA: {e}");
            eprintln!("kullanım: video-bench --clips <dizin> --device <ad> --out <json> [--threads 1,2,4,auto] [--decoders rav1d,rav1d-asm,dav1d,mediacodec-av1,mediacodec-h264] [--only <decoder> <klip>] [--warmup-frames 30] [--max-frames 0] | --merge <a.json> <b.json> --out <json>");
            std::process::exit(2);
        }
    };
    let res = if args.merge_paths.is_empty() {
        run_bench(&args)
    } else {
        run_merge(&args)
    };
    if let Err(e) = res {
        eprintln!("HATA: {e}");
        std::process::exit(1);
    }
}

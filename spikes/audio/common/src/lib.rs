//! Üç adayın ortak ölçüm iskeleti: aynı senaryo, aynı ölçüm.
//! Her aday `Audio` özelliğini uygular; `run()` komut satırına göre kipi seçer.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const SR: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ch {
    Master,
    Bgm,
    Sfx,
    Voice,
    Ambience,
    Ui,
}
pub const CHANNELS: [Ch; 6] = [Ch::Master, Ch::Bgm, Ch::Sfx, Ch::Voice, Ch::Ambience, Ch::Ui];

/// Bir adayın motora sunduğu en küçük yüzey.
pub trait Audio {
    fn name(&self) -> &'static str;
    /// Müziği akışla başlat; çalan müzik varsa `fade` boyunca çapraz geçiş yap.
    fn play_bgm(&mut self, path: &Path, fade: Duration);
    /// Müziği durdur (fade = 0 → hemen).
    fn stop_bgm(&mut self, fade: Duration);
    /// Önceden yüklenmiş efekt `idx` (0..8).
    fn play_sfx(&mut self, idx: usize);
    fn play_voice(&mut self);
    fn play_ui(&mut self);
    fn play_ambience_loop(&mut self);
    fn set_volume(&mut self, ch: Ch, v: f32, fade: Duration);
    /// Konuşma sırasında müziği kıs (kanal ayarından bağımsız ayrı kazanç).
    fn duck(&mut self, on: bool);
    /// Ölçümden önce sesi kesin olarak bitir.
    fn shutdown(&mut self) {}
}

// ---------------------------------------------------------------- yollar

/// ROWL_BUF=<kare> → sabit aygıt tamponu (üç adayda aynı); yoksa adayın varsayılanı.
pub fn buf_frames() -> Option<u32> {
    std::env::var("ROWL_BUF").ok().and_then(|v| v.parse().ok())
}

pub fn assets_dir() -> PathBuf {
    if let Ok(p) = std::env::var("ROWL_AUDIO_ASSETS") {
        return PathBuf::from(p);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets")
}
pub fn asset(name: &str) -> PathBuf {
    assets_dir().join(name)
}
pub fn sfx_path(i: usize) -> PathBuf {
    asset(&format!("sfx_{i}.ogg"))
}

// ---------------------------------------------------------------- ilk örnek sondası

static EPOCH: OnceLock<Instant> = OnceLock::new();
static ARMED: AtomicBool = AtomicBool::new(false);
static FIRED_NS: AtomicU64 = AtomicU64::new(0);

fn now_ns() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64
}
/// Çağrıdan hemen önce: saat başlar.
pub fn probe_arm() -> u64 {
    FIRED_NS.store(0, Ordering::SeqCst);
    let t = now_ns();
    ARMED.store(true, Ordering::SeqCst);
    t
}
/// Ses iş parçacığı müzik yolundan sıfır olmayan ilk örneği gördüğünde çağırır.
#[inline]
pub fn probe_hit(sample: f32) {
    if sample != 0.0 && ARMED.load(Ordering::Relaxed) {
        ARMED.store(false, Ordering::Relaxed);
        FIRED_NS.store(now_ns(), Ordering::SeqCst);
    }
}
fn probe_wait(t0: u64, timeout: Duration) -> Option<Duration> {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        let f = FIRED_NS.load(Ordering::SeqCst);
        if f != 0 {
            return Some(Duration::from_nanos(f - t0));
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    ARMED.store(false, Ordering::SeqCst);
    None
}

// ---------------------------------------------------------------- çıkış kaydı (tık analizi)

/// Ses iş parçacığında çıkışı (stereo, iç içe) yakalar. Gerçek zamanlı güvenli: tahsis yok.
pub struct Tap {
    prod: rtrb::Producer<f32>,
    pub dropped: u64,
}
pub struct TapReader {
    cons: rtrb::Consumer<f32>,
}
pub fn tap(seconds: u32) -> (Tap, TapReader) {
    let (prod, cons) = rtrb::RingBuffer::new((SR * 2 * seconds) as usize);
    (Tap { prod, dropped: 0 }, TapReader { cons })
}
impl Tap {
    #[inline]
    pub fn push(&mut self, l: f32, r: f32) {
        if self.prod.slots() >= 2 {
            let _ = self.prod.push(l);
            let _ = self.prod.push(r);
        } else {
            self.dropped += 1;
        }
    }
}
impl TapReader {
    pub fn drain(&mut self) -> Vec<f32> {
        let n = self.cons.slots();
        let mut v = Vec::with_capacity(n);
        if let Ok(chunk) = self.cons.read_chunk(n) {
            v.extend(chunk.into_iter());
        }
        v
    }
}

/// Tık sondası: ikinci fark |x[n]-2x[n-1]+x[n-2]|. Düzgün sinüs/çan için çok küçük,
/// ani kazanç sıçraması ya da kesilen dalga için büyüktür.
pub struct ClickReport {
    pub peak: f32,
    pub peak_at_s: f32,
    pub over_threshold: usize,
}
pub fn click_analysis(st: &[f32], threshold: f32) -> ClickReport {
    let mut peak = 0f32;
    let mut at = 0usize;
    let mut over = 0usize;
    for ch in 0..2 {
        let x: Vec<f32> = st.iter().skip(ch).step_by(2).copied().collect();
        let mut last_over = 0usize;
        for n in 2..x.len() {
            let d = (x[n] - 2.0 * x[n - 1] + x[n - 2]).abs();
            if d > peak {
                peak = d;
                at = n;
            }
            if d > threshold && n > last_over + (SR as usize / 100) {
                over += 1;
                last_over = n;
            }
        }
    }
    ClickReport { peak, peak_at_s: at as f32 / SR as f32, over_threshold: over }
}

pub fn write_wav(path: &Path, st: &[f32]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let data_len = (st.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&SR.to_le_bytes())?;
    f.write_all(&(SR * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in st {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        f.write_all(&v.to_le_bytes())?;
    }
    Ok(())
}

// ---------------------------------------------------------------- süreç ölçümleri (/proc, unsafe yok)

pub struct ProcStats {
    pub rss_kb: u64,
    pub hwm_kb: u64,
    pub cpu_s: f64,
}
pub fn proc_stats() -> ProcStats {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |key: &str| {
        status
            .lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // comm alanı boşluk içerebilir: ')' sonrasından say.
    let rest = stat.rsplit_once(')').map(|x| x.1).unwrap_or("");
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    // ')' sonrası 0=state; utime=11, stime=12. CLK_TCK Linux/Android'de 100.
    let cpu_s = (ticks(11) + ticks(12)) as f64 / 100.0;
    ProcStats { rss_kb: kb("VmRSS:"), hwm_kb: kb("VmHWM:"), cpu_s }
}

// ---------------------------------------------------------------- kipler

fn sleep(s: f64) {
    std::thread::sleep(Duration::from_secs_f64(s));
}

/// Başlama gecikmesi: 10 dk'lık dosyayı N kez baştan başlat, çağrı → ilk örnek.
pub fn mode_latency(a: &mut dyn Audio, n: usize) {
    let file = asset("gen/long_10min.ogg");
    let mut v = Vec::new();
    for i in 0..n {
        a.stop_bgm(Duration::ZERO);
        sleep(0.3 + i as f64 * 0.00137); // faz kaydır: geri çağrı periyoduna kilitlenme
        let t0 = probe_arm();
        a.play_bgm(&file, Duration::ZERO);
        let call = Duration::from_nanos(now_ns() - t0);
        match probe_wait(t0, Duration::from_secs(2)) {
            Some(d) => {
                v.push(d.as_secs_f64() * 1000.0);
                if i == 0 {
                    println!("  ilk deneme: çağrı {:.2} ms, ilk örnek {:.2} ms", call.as_secs_f64() * 1e3, d.as_secs_f64() * 1e3);
                }
            }
            None => println!("  deneme {i}: 2 sn içinde örnek yok"),
        }
    }
    a.stop_bgm(Duration::ZERO);
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        println!("RESULT {} latency_ms: ölçülemedi", a.name());
        return;
    }
    let med = v[v.len() / 2];
    let p90 = v[(v.len() * 9 / 10).min(v.len() - 1)];
    println!(
        "RESULT {} latency_ms min={:.2} median={:.2} p90={:.2} max={:.2} (n={})",
        a.name(), v[0], med, p90, v[v.len() - 1], v.len()
    );
}

/// Bellek: dosyayı 12 sn akışla çal, tepe RSS'i yaz.
pub fn mode_memory(a: &mut dyn Audio, file: &str) {
    let before = proc_stats();
    let p = asset(file);
    let size_kb = std::fs::metadata(&p).map(|m| m.len() / 1024).unwrap_or(0);
    a.play_bgm(&p, Duration::ZERO);
    sleep(12.0);
    let after = proc_stats();
    a.stop_bgm(Duration::ZERO);
    println!(
        "RESULT {} memory file={} file_kb={} rss_before_kb={} rss_kb={} hwm_kb={}",
        a.name(), file, size_kb, before.rss_kb, after.rss_kb, after.hwm_kb
    );
}

/// Tam senaryo (dinleme + CPU + tık analizi). Zaman çizelgesi MEASURE.md'de.
pub fn mode_scenario(a: &mut dyn Audio, tap: Option<TapReader>, wav: Option<&Path>) {
    let t_start = Instant::now();
    let c0 = proc_stats().cpu_s;
    let at = |s: f64| {
        let target = t_start + Duration::from_secs_f64(s);
        let now = Instant::now();
        if target > now {
            std::thread::sleep(target - now);
        }
    };
    let ms = Duration::from_millis;
    a.play_ambience_loop();
    a.set_volume(Ch::Ambience, 0.6, Duration::ZERO);
    a.play_bgm(&asset("music_a.ogg"), ms(500));
    at(2.0);
    a.play_ui();
    at(3.0);
    for i in 0..8 {
        a.play_sfx(i); // 8 efekt aynı anda
    }
    at(5.0);
    a.duck(true);
    a.play_voice(); // 3 sn
    at(8.3);
    a.duck(false);
    at(10.0);
    a.play_bgm(&asset("music_b.ogg"), ms(2000)); // 2 sn çapraz geçiş
    at(13.0);
    a.set_volume(Ch::Sfx, 0.5, ms(100));
    for i in 0..8 {
        a.play_sfx(i);
    }
    a.set_volume(Ch::Ambience, 0.0, ms(1000));
    at(15.0);
    a.set_volume(Ch::Bgm, 0.4, ms(500));
    a.play_ui();
    at(17.0);
    a.set_volume(Ch::Master, 0.0, ms(1500));
    at(19.0);
    let wall = t_start.elapsed().as_secs_f64();
    let cpu = proc_stats().cpu_s - c0;
    a.shutdown();
    println!(
        "RESULT {} scenario cpu_pct={:.2} (cpu_s={:.2} wall_s={:.2}, tek çekirdeğe göre)",
        a.name(), cpu / wall * 100.0, cpu, wall
    );
    if let Some(mut t) = tap {
        let st = t.drain();
        let r = click_analysis(&st, 0.05);
        println!(
            "RESULT {} clicks d2_peak={:.4} at={:.3}s over_0.05={} captured_s={:.2}",
            a.name(), r.peak, r.peak_at_s, r.over_threshold, st.len() as f32 / 2.0 / SR as f32
        );
        if let Some(w) = wav {
            write_wav(w, &st).expect("wav");
            println!("  çıkış kaydı: {}", w.display());
        }
    }
}

/// Ortak giriş: `<bin> latency|memory <dosya>|scenario [--wav out.wav]|listen`
pub fn run(make: impl FnOnce(bool) -> (Box<dyn Audio>, Option<TapReader>)) {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("scenario");
    let want_tap = mode == "scenario";
    let (mut a, tap) = make(want_tap);
    match mode {
        "latency" => mode_latency(a.as_mut(), 20),
        "memory" => mode_memory(a.as_mut(), args.get(2).map(String::as_str).unwrap_or("gen/long_10min.ogg")),
        "scenario" => {
            let wav = args.iter().position(|x| x == "--wav").and_then(|i| args.get(i + 1)).map(PathBuf::from);
            mode_scenario(a.as_mut(), tap, wav.as_deref());
        }
        other => eprintln!("bilinmeyen kip: {other} (latency | memory <dosya> | scenario [--wav f])"),
    }
}

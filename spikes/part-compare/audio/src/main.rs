//! Ses çözücü karşılaştırması. Opus: libopus (C) ↔ dört saf Rust paketi. Vorbis: lewton ↔ Symphonia.
//! Kullanım: bench-audio <ses klasörü> hiz [çözücü] | bozuk <çözücü>  → stdout'a JSON.
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Instant;

const MAX: usize = 5760 * 2;
const PASSES: usize = 5;
const FUZZ: usize = 5000;

trait Dec {
    /// Kanal başına örnek sayısı; hata → None.
    fn dec(&mut self, p: &[u8], out: &mut [f32], ch: usize) -> Option<usize>;
}
struct C(opus::Decoder);
struct OpusRs(opus_rs::OpusDecoder);
struct Rusty(Box<rusty_opus::OpusDecoder>);
struct Ru(ruopus::OpusDecoder);
struct One(Box<opus1::OpusDecoder>);
impl Dec for C {
    fn dec(&mut self, p: &[u8], o: &mut [f32], _: usize) -> Option<usize> {
        self.0.decode_float(p, o, false).ok()
    }
}
impl Dec for OpusRs {
    fn dec(&mut self, p: &[u8], o: &mut [f32], ch: usize) -> Option<usize> {
        self.0.decode(p, dur(p)?, &mut o[..MAX / 2 * ch]).ok()
    }
}
impl Dec for Rusty {
    fn dec(&mut self, p: &[u8], o: &mut [f32], ch: usize) -> Option<usize> {
        self.0.decode(p, dur(p)?, &mut o[..MAX / 2 * ch]).ok()
    }
}
impl Dec for Ru {
    fn dec(&mut self, p: &[u8], o: &mut [f32], ch: usize) -> Option<usize> {
        let v = self.0.decode_packet(p).ok()?;
        o[..v.len()].copy_from_slice(&v);
        Some(v.len() / ch)
    }
}
impl Dec for One {
    fn dec(&mut self, p: &[u8], o: &mut [f32], ch: usize) -> Option<usize> {
        self.0.decode(p, dur(p)?, &mut o[..MAX / 2 * ch]).ok()
    }
}

/// Paketin süresi (48 kHz örnek), RFC 6716 §3.1.
fn dur(p: &[u8]) -> Option<usize> {
    let t = *p.first()?;
    let c = (t >> 3) as usize;
    let f = match c {
        0..=11 => [480, 960, 1920, 2880][c % 4],
        12..=15 => [480, 960][c % 2],
        _ => [120, 240, 480, 960][c % 4],
    };
    let n = match t & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => (*p.get(1)? & 63) as usize,
    };
    (f * n <= 5760 && n > 0).then_some(f * n)
}

const NAMES: [&str; 5] = ["libopus", "opus-rs", "rusty-opus", "ruopus", "opus1"];
fn make(n: &str, ch: usize) -> Box<dyn Dec> {
    match n {
        "libopus" => {
            let c = if ch == 1 { opus::Channels::Mono } else { opus::Channels::Stereo };
            Box::new(C(opus::Decoder::new(48000, c).unwrap()))
        }
        "opus-rs" => Box::new(OpusRs(opus_rs::OpusDecoder::new(48000, ch).unwrap())),
        "rusty-opus" => Box::new(Rusty(Box::new(rusty_opus::OpusDecoder::new(48000, ch).ok().unwrap()))),
        "ruopus" => Box::new(Ru(ruopus::OpusDecoder::try_with_rate(48000, ch).ok().unwrap())),
        _ => Box::new(One(Box::new(opus1::OpusDecoder::new(opus1::SampleRate::Hz48000, if ch == 1 { opus1::Channels::Mono } else { opus1::Channels::Stereo }).ok().unwrap()))),
    }
}

fn packets(p: &Path) -> (Vec<Vec<u8>>, usize) {
    let mut r = ogg::PacketReader::new(std::io::Cursor::new(std::fs::read(p).unwrap()));
    let head = r.read_packet().unwrap().unwrap().data;
    r.read_packet().unwrap();
    let mut v = vec![];
    while let Some(p) = r.read_packet().unwrap() {
        v.push(p.data);
    }
    (v, head[9] as usize)
}

/// (örnekler, en iyi değil ortanca geçiş süresi, en yavaş paket µs, hatalı paket)
fn run(n: &str, pk: &[Vec<u8>], ch: usize) -> (Vec<f32>, f64, f64, usize) {
    let mut buf = vec![0f32; MAX];
    let (mut times, mut worst, mut pcm, mut bad) = (vec![], f64::MAX, vec![], 0);
    for pass in 0..PASSES {
        let mut d = make(n, ch);
        let (mut w, mut total) = (0f64, 0f64);
        for p in pk {
            let t = Instant::now();
            let r = black_box(d.dec(p, &mut buf, ch));
            let e = t.elapsed().as_secs_f64();
            total += e;
            w = w.max(e);
            if pass == 0 {
                match r {
                    Some(k) => pcm.extend_from_slice(&buf[..k * ch]),
                    None => bad += 1,
                }
            }
        }
        times.push(total);
        worst = worst.min(w); // en kötü paketin geçişler arası en düşüğü: işletim sistemi gürültüsünü ayıklar
    }
    times.sort_by(f64::total_cmp);
    (pcm, times[PASSES / 2], worst * 1e6, bad)
}

fn snr(a: &[f32], b: &[f32]) -> (f64, f64) {
    let n = a.len().min(b.len());
    let (mut s, mut e, mut m) = (0f64, 0f64, 0f64);
    for i in 0..n {
        let d = (a[i] - b[i]) as f64;
        s += (a[i] as f64).powi(2);
        e += d * d;
        m = m.max(d.abs());
    }
    (if e == 0.0 { 999.0 } else { 10.0 * (s / e).log10() }, m)
}

struct Rng(u64);
impl Rng {
    fn n(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize
    }
}
/// Bozuk paketler: bit çevirme, kırpma, rastgele içerik. Panik ve sonlu olmayan örnek sayılır.
fn fuzz(n: &str, pk: &[Vec<u8>], ch: usize) -> (usize, usize, usize) {
    let mut r = Rng(0x9E3779B97F4A7C15);
    let mut buf = vec![0f32; MAX];
    let mut d = make(n, ch);
    let (mut panics, mut nonfinite, mut ok) = (0, 0, 0);
    for i in 0..FUZZ {
        let mut p = pk[i % pk.len()].clone();
        match i % 3 {
            0 => (0..1 + r.n() % 8).for_each(|_| {
                let l = p.len();
                p[r.n() % l] ^= 1 << (r.n() % 8)
            }),
            1 => p.truncate(1 + r.n() % p.len()),
            _ => p.iter_mut().for_each(|b| *b = r.n() as u8),
        }
        match catch_unwind(AssertUnwindSafe(|| d.dec(&p, &mut buf, ch))) {
            Err(_) => {
                panics += 1;
                d = make(n, ch);
            }
            Ok(Some(k)) => {
                ok += 1;
                nonfinite += buf[..k * ch].iter().any(|x| !x.is_finite()) as usize;
            }
            Ok(None) => {}
        }
    }
    (panics, nonfinite, ok)
}

fn lewton_dec(b: &[u8]) -> Option<(Vec<f32>, usize)> {
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(b)).ok()?;
    let ch = r.ident_hdr.audio_channels as usize;
    let mut v = vec![];
    while let Some(p) = r.read_dec_packet_generic::<lewton::samples::InterleavedSamples<f32>>().ok()? {
        v.extend_from_slice(&p.samples);
    }
    Some((v, ch))
}
fn symph_dec(b: &[u8]) -> Option<(Vec<f32>, usize)> {
    use symphonia::core::{
        codecs::audio::AudioDecoderOptions,
        formats::{FormatOptions, TrackType, probe::Hint},
        io::MediaSourceStream,
        meta::MetadataOptions,
    };
    let m = MediaSourceStream::new(Box::new(std::io::Cursor::new(b.to_vec())), Default::default());
    let mut f = symphonia::default::get_probe()
        .probe(&Hint::new(), m, FormatOptions::default(), MetadataOptions::default())
        .ok()?;
    let par = f.default_track(TrackType::Audio)?.codec_params.as_ref()?.audio()?.clone();
    let mut d = symphonia::default::get_codecs().make_audio_decoder(&par, &AudioDecoderOptions::default()).ok()?;
    let (mut v, mut tmp, mut ch) = (vec![], vec![], 0);
    while let Some(p) = f.next_packet().ok()? {
        let a = d.decode(&p).ok()?;
        ch = a.spec().channels().count();
        a.copy_to_vec_interleaved(&mut tmp);
        v.extend_from_slice(&tmp);
    }
    Some((v, ch))
}
fn vfuzz(f: fn(&[u8]) -> Option<(Vec<f32>, usize)>, b: &[u8]) -> usize {
    let mut r = Rng(77);
    (0..60)
        .filter(|_| {
            let mut c = b[..b.len().min(60_000)].to_vec();
            (0..20).for_each(|_| {
                let i = 60 + r.n() % (c.len() - 60);
                c[i] = r.n() as u8
            });
            catch_unwind(AssertUnwindSafe(|| f(&c))).is_err()
        })
        .count()
}

fn stem(f: &Path) -> String {
    f.file_stem().unwrap().to_string_lossy().into()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut files: Vec<_> = std::fs::read_dir(&a[1]).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let of = |x: &str| files.iter().filter(|f| f.extension().is_some_and(|e| e == x)).cloned().collect::<Vec<_>>();
    let vorbis = [("lewton", lewton_dec as fn(&[u8]) -> _), ("symphonia", symph_dec)];
    let mut rows = vec![];
    if a[2] == "bozuk" {
        std::panic::set_hook(Box::new(|i| eprintln!("PANİK {}", i.location().unwrap())));
        for f in of("opus").iter().filter(|_| NAMES.contains(&a[3].as_str())) {
            let (pk, ch) = packets(f);
            let t = Instant::now();
            let (pan, nf, ok) = fuzz(&a[3], &pk, ch);
            rows.push(format!(
                r#"{{"dosya":"{}","cozucu":"{}","paket":{FUZZ},"panik":{pan},"sonsuz_ornek":{nf},"kabul":{ok},"sn":{:.1}}}"#,
                stem(f), a[3], t.elapsed().as_secs_f64()
            ));
        }
        for (f, (n, d)) in of("ogg").iter().flat_map(|f| vorbis.iter().map(move |v| (f, v))).filter(|x| x.1.0 == a[3]) {
            rows.push(format!(r#"{{"dosya":"{}.ogg","cozucu":"{n}","paket":60,"panik":{}}}"#, stem(f), vfuzz(*d, &std::fs::read(f).unwrap())));
        }
    } else {
        for f in of("opus") {
            let (pk, ch) = packets(&f);
            let secs = pk.iter().filter_map(|p| dur(p)).sum::<usize>() as f64 / 48000.0;
            let refr = run("libopus", &pk, ch).0;
            for n in NAMES.iter().filter(|n| a.get(3).is_none_or(|x| x == *n)) {
                let (pcm, t, w, bad) = run(n, &pk, ch);
                let (s, m) = snr(&refr, &pcm);
                rows.push(format!(
                    r#"{{"dosya":"{}","cozucu":"{n}","kat":{:.0},"en_yavas_paket_us":{w:.0},"snr_db":{s:.1},"en_buyuk_fark":{m:.6},"uzunluk_ayni":{},"hatali":{bad}}}"#,
                    stem(&f), secs / t, pcm.len() == refr.len()
                ));
            }
        }
        for f in of("ogg") {
            let b = std::fs::read(&f).unwrap();
            let (refr, ch) = lewton_dec(&b).unwrap();
            for (n, d) in vorbis {
                let mut ts: Vec<f64> = (0..PASSES)
                    .map(|_| {
                        let t = Instant::now();
                        black_box(d(&b));
                        t.elapsed().as_secs_f64()
                    })
                    .collect();
                ts.sort_by(f64::total_cmp);
                let o = d(&b).map(|x| x.0).unwrap_or_default();
                let (s, m) = snr(&refr, &o);
                rows.push(format!(
                    r#"{{"dosya":"{}.ogg","cozucu":"{n}","kat":{:.0},"snr_db":{s:.1},"en_buyuk_fark":{m:.6},"uzunluk_ayni":{}}}"#,
                    stem(&f), refr.len() as f64 / ch as f64 / 48000.0 / ts[PASSES / 2], o.len() == refr.len()
                ));
            }
        }
    }
    println!("[\n{}\n]", rows.join(",\n"));
}

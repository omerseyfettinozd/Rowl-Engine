//! Timing: warmup runs are discarded, then reps are timed over the whole
//! item set (one rep encodes/decodes every scene file). Reported both as
//! totals and divided per item.

use crate::codec::{decode, encode, Format};
use serde::{de::DeserializeOwned, Serialize};
use serde::Serialize as DeriveSerialize;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, DeriveSerialize)]
pub struct Stat {
    pub median_ms: f64,
    pub p99_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub samples: usize,
}

fn stat(samples: &[f64]) -> Stat {
    if samples.is_empty() {
        return Stat {
            median_ms: 0.0,
            p99_ms: 0.0,
            min_ms: 0.0,
            max_ms: 0.0,
            samples: 0,
        };
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    let p99_idx = (((0.99 * n as f64).ceil() as usize).max(1)).min(n) - 1;
    Stat {
        median_ms: median,
        p99_ms: sorted[p99_idx],
        min_ms: sorted[0],
        max_ms: sorted[n - 1],
        samples: n,
    }
}

fn per_item(samples: &[f64], count: usize) -> Stat {
    let c = count.max(1) as f64;
    stat(&samples.iter().map(|s| s / c).collect::<Vec<f64>>())
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

#[derive(Debug, Clone, DeriveSerialize)]
pub struct FormatMetrics {
    pub format: String,
    pub items: usize,
    pub bytes: u64,
    pub zstd_bytes: u64,
    pub write: Option<Stat>,
    pub write_per_item: Option<Stat>,
    pub read: Option<Stat>,
    pub read_per_item: Option<Stat>,
    pub disk_first_ms: Option<f64>,
    pub disk_warm: Option<Stat>,
    pub roundtrip_ok: bool,
    pub error: Option<String>,
}

fn decode_all<T: DeserializeOwned>(fmt: Format, blobs: &[Vec<u8>]) -> Result<Vec<T>, String> {
    blobs.iter().map(|b| decode(fmt, b)).collect()
}

fn disk_pass<T: DeserializeOwned>(
    fmt: Format,
    blobs: &[Vec<u8>],
    dir: &Path,
    reps: usize,
) -> Result<(f64, Vec<f64>), String> {
    let fmt_dir = dir.join(fmt.name());
    std::fs::create_dir_all(&fmt_dir).map_err(|e| format!("disk dizini açılamadı: {e}"))?;
    let mut paths: Vec<PathBuf> = Vec::with_capacity(blobs.len());
    for (i, blob) in blobs.iter().enumerate() {
        let p = fmt_dir.join(format!("{:04}.{}", i, fmt.ext()));
        std::fs::write(&p, blob).map_err(|e| format!("disk yazımı başarısız: {e}"))?;
        paths.push(p);
    }
    // Best effort only: needs root on Linux and usually fails on Android.
    // The first pass below can therefore still be warm in page cache; the
    // value is reported as disk_first_ms, not as a guaranteed cold read.
    #[cfg(target_os = "linux")]
    {
        let _ = std::fs::write("/proc/sys/vm/drop_caches", "3");
    }
    let t = Instant::now();
    for p in &paths {
        let bytes = std::fs::read(p).map_err(|e| format!("disk okuması başarısız: {e}"))?;
        let decoded: T = decode(fmt, &bytes)?;
        black_box(&decoded);
    }
    let first_ms = ms(t.elapsed());

    let mut warm = Vec::with_capacity(reps);
    for _ in 0..reps {
        let t = Instant::now();
        for p in &paths {
            let bytes = std::fs::read(p).map_err(|e| format!("disk okuması başarısız: {e}"))?;
            let decoded: T = decode(fmt, &bytes)?;
            black_box(&decoded);
        }
        warm.push(ms(t.elapsed()));
    }
    Ok((first_ms, warm))
}

pub fn measure<T>(
    fmt: Format,
    items: &[T],
    warmup: usize,
    reps: usize,
    disk_dir: Option<&Path>,
) -> FormatMetrics
where
    T: Serialize + DeserializeOwned + PartialEq + Clone,
{
    let mut out = FormatMetrics {
        format: fmt.name().to_string(),
        items: items.len(),
        bytes: 0,
        zstd_bytes: 0,
        write: None,
        write_per_item: None,
        read: None,
        read_per_item: None,
        disk_first_ms: None,
        disk_warm: None,
        roundtrip_ok: false,
        error: None,
    };

    let mut blobs: Vec<Vec<u8>> = Vec::with_capacity(items.len());
    for item in items {
        match encode(fmt, item) {
            Ok(b) => blobs.push(b),
            Err(e) => {
                out.error = Some(format!("yazma: {e}"));
                return out;
            }
        }
    }
    out.bytes = blobs.iter().map(|b| b.len() as u64).sum();
    let mut zstd_total: u64 = 0;
    for blob in &blobs {
        match zstd::encode_all(blob.as_slice(), 3) {
            Ok(c) => zstd_total += c.len() as u64,
            Err(e) => {
                out.zstd_bytes = zstd_total;
                out.error = Some(format!("zstd sıkıştırma: {e}"));
                return out;
            }
        }
    }
    out.zstd_bytes = zstd_total;

    match decode_all::<T>(fmt, &blobs) {
        Ok(decoded) => {
            out.roundtrip_ok = decoded.as_slice() == items;
            if !out.roundtrip_ok {
                out.error = Some("gidiş-dönüş eşitliği bozuk".to_string());
                return out;
            }
        }
        Err(e) => {
            out.error = Some(format!("okuma: {e}"));
            return out;
        }
    }

    let mut write_samples = Vec::with_capacity(reps);
    for rep in 0..warmup + reps {
        let t = Instant::now();
        for item in items {
            match encode(fmt, item) {
                Ok(b) => {
                    black_box(&b);
                }
                Err(e) => {
                    out.error = Some(format!("yazma: {e}"));
                    return out;
                }
            }
        }
        if rep >= warmup {
            write_samples.push(ms(t.elapsed()));
        }
    }
    out.write_per_item = Some(per_item(&write_samples, items.len()));
    out.write = Some(stat(&write_samples));

    let mut read_samples = Vec::with_capacity(reps);
    for rep in 0..warmup + reps {
        let t = Instant::now();
        for blob in &blobs {
            match decode::<T>(fmt, blob) {
                Ok(v) => {
                    black_box(&v);
                }
                Err(e) => {
                    out.error = Some(format!("okuma: {e}"));
                    return out;
                }
            }
        }
        if rep >= warmup {
            read_samples.push(ms(t.elapsed()));
        }
    }
    out.read_per_item = Some(per_item(&read_samples, items.len()));
    out.read = Some(stat(&read_samples));

    if let Some(dir) = disk_dir {
        match disk_pass::<T>(fmt, &blobs, dir, reps) {
            Ok((first_ms, warm)) => {
                out.disk_first_ms = Some(first_ms);
                out.disk_warm = Some(stat(&warm));
            }
            Err(e) => {
                out.error = Some(format!("disk: {e}"));
            }
        }
    }

    out
}

//! K8 spike: run one embedded guest wasm on three engines and emit exactly
//! one JSON document on stdout. Progress and errors go to stderr.
//!
//! Verified against the local registry sources for wasmtime 51.0.1 and
//! wasmi 2.0.5:
//! - wasmtime Pulley: Config::target("pulley64"). The public Strategy enum
//!   in 51 has no Pulley variant; target_lexicon pulley64 is the pulley
//!   selector used by wasmtime-environ's TripleExt::pulley_host.
//! - wasmtime fuel: Config::consume_fuel(true) plus Store::set_fuel.
//! - wasmtime epoch: Config::epoch_interruption(true), Store::set_epoch_deadline,
//!   Engine::increment_epoch from a ticker thread.
//! - wasmtime limits: StoreLimitsBuilder::memory_size, Store::limiter.
//! - wasmi fuel: Config::consume_fuel(true) plus Store::set_fuel.
//! - wasmi limits: StoreLimitsBuilder::memory_size, Store::limiter.
//! - wasmi eager translation is selected so Module::new carries the full
//!   translation cost instead of hiding it in the first call.

use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const WASM_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/guest.wasm"));
const MEM_LIMIT_BYTES: usize = 16 << 20;
const MEM_SMALL_MIB: i32 = 4;
const MEM_HOG_MIB: i32 = 64;

// ---------------------------------------------------------------------------
// Shared sampling and reporting helpers
// ---------------------------------------------------------------------------

struct Workload {
    quick: bool,
    warmup: usize,
    measured: usize,
    compile_reps: usize,
    instantiate_reps: usize,
    fib_n: i32,
    sieve_n: i32,
    mandel_w: i32,
    mandel_h: i32,
    mandel_iter: i32,
    hash_len: i32,
    host_calls_n: i32,
    alloc_n: i32,
    spin_fuel: u64,
    epoch_delay_ms: u64,
}

impl Workload {
    fn new(quick: bool) -> Self {
        if quick {
            Self {
                quick,
                warmup: 2,
                measured: 5,
                compile_reps: 2,
                instantiate_reps: 5,
                fib_n: 28,
                sieve_n: 200_000,
                mandel_w: 160,
                mandel_h: 120,
                mandel_iter: 60,
                hash_len: 256 * 1024,
                host_calls_n: 20_000,
                alloc_n: 200_000,
                spin_fuel: 2_000_000,
                epoch_delay_ms: 20,
            }
        } else {
            Self {
                quick,
                warmup: 5,
                measured: 15,
                compile_reps: 5,
                instantiate_reps: 20,
                fib_n: 32,
                sieve_n: 2_000_000,
                mandel_w: 384,
                mandel_h: 288,
                mandel_iter: 100,
                hash_len: 4 * 1024 * 1024,
                host_calls_n: 200_000,
                alloc_n: 2_000_000,
                spin_fuel: 20_000_000,
                epoch_delay_ms: 50,
            }
        }
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn median_us(samples: &[Duration]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut values: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1e6).collect();
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2.0
    }
}

fn stats_json(samples: &[Duration]) -> Value {
    if samples.is_empty() {
        return Value::Null;
    }
    let mut values: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1e6).collect();
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = values.len();
    let p99_index = ((0.99 * n as f64).ceil() as usize)
        .saturating_sub(1)
        .min(n - 1);
    json!({
        "n": n,
        "min_us": round1(values[0]),
        "median_us": round1(median_us(samples)),
        "p99_us": round1(values[p99_index]),
        "max_us": round1(values[n - 1]),
    })
}

fn first_line(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or(text)
        .chars()
        .take(240)
        .collect()
}

fn device_model() -> String {
    if let Ok(v) = std::env::var("ROWL_DEVICE_MODEL") {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(out) = std::process::Command::new("/system/bin/getprop")
        .arg("ro.product.model")
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
    }

    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in cpuinfo.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("model") || lower.starts_with("hardware") {
                if let Some((_, value)) = line.split_once(':') {
                    let trimmed = value.trim();
                    if !trimmed.is_empty() {
                        return trimmed.to_string();
                    }
                }
            }
        }
    }

    "bilinmiyor".to_string()
}

/// Runs warmup calls without recording them, then records measured calls.
/// Returns every measured duration plus the last observed result.
fn bench<T: Copy>(
    warmup: usize,
    measured: usize,
    mut call: impl FnMut() -> Result<T, String>,
) -> Result<(Vec<Duration>, T), String> {
    let mut last: Option<T> = None;
    for _ in 0..warmup {
        last = Some(call()?);
    }
    let mut samples = Vec::with_capacity(measured);
    for _ in 0..measured {
        let started = Instant::now();
        last = Some(call()?);
        samples.push(started.elapsed());
    }
    let value = last.ok_or_else(|| "olcumsuz kosu icin sonuc yok".to_string())?;
    Ok((samples, value))
}

// ---------------------------------------------------------------------------
// wasmtime: Cranelift JIT and Pulley interpreter
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum WtKind {
    Cranelift,
    Pulley,
}

impl WtKind {
    fn name(self) -> &'static str {
        match self {
            WtKind::Cranelift => "wasmtime-cranelift",
            WtKind::Pulley => "wasmtime-pulley",
        }
    }
}

struct WtState {
    limits: wasmtime::StoreLimits,
    ticks: u64,
}

fn wt_engine(kind: WtKind, fuel: bool, epoch: bool) -> Result<wasmtime::Engine, String> {
    let mut cfg = wasmtime::Config::new();
    match kind {
        WtKind::Cranelift => {
            cfg.strategy(wasmtime::Strategy::Cranelift);
        }
        WtKind::Pulley => {
            cfg.target("pulley64")
                .map_err(|e| format!("pulley64 hedefi kabul edilmedi: {e}"))?;
        }
    }
    if fuel {
        cfg.consume_fuel(true);
    }
    if epoch {
        cfg.epoch_interruption(true);
    }
    // One worker keeps compile samples comparable across engines; the
    // default parallel compilation would measure thread scheduling noise.
    cfg.parallel_compilation(false);
    wasmtime::Engine::new(&cfg).map_err(|e| format!("wasmtime motoru kurulamadi: {e}"))
}

fn wt_store(
    engine: &wasmtime::Engine,
    mem_limit: usize,
    trap_on_grow_failure: bool,
) -> wasmtime::Store<WtState> {
    let state = WtState {
        limits: wasmtime::StoreLimitsBuilder::new()
            .memory_size(mem_limit)
            .trap_on_grow_failure(trap_on_grow_failure)
            .build(),
        ticks: 0,
    };
    let mut store = wasmtime::Store::new(engine, state);
    store.limiter(|state| &mut state.limits);
    store
}

fn wt_linker(engine: &wasmtime::Engine) -> Result<wasmtime::Linker<WtState>, String> {
    let mut linker = wasmtime::Linker::new(engine);
    linker
        .func_wrap(
            "rowl",
            "host_tick",
            |mut caller: wasmtime::Caller<'_, WtState>, x: i32| {
                {
                    let state = caller.data_mut();
                    state.ticks = state.ticks.wrapping_add(1);
                }
                x.wrapping_add(1)
            },
        )
        .map_err(|e| format!("host_tick tanimlanamadi: {e}"))?;
    Ok(linker)
}

fn wt_memory_test(
    engine: &wasmtime::Engine,
    linker: &wasmtime::Linker<WtState>,
    module: &wasmtime::Module,
) -> Result<Value, String> {
    let mut store = wt_store(engine, MEM_LIMIT_BYTES, true);
    let instance = linker
        .instantiate(&mut store, module)
        .map_err(|e| format!("bellek testi orneklemesi basarisiz: {e}"))?;
    let hog = instance
        .get_typed_func::<i32, i32>(&mut store, "memory_hog")
        .map_err(|e| format!("memory_hog bulunamadi: {e}"))?;

    let small = hog.call(&mut store, MEM_SMALL_MIB);
    let pages_after_small = instance
        .get_memory(&mut store, "memory")
        .map(|memory| memory.size(&store));
    let hogged = hog.call(&mut store, MEM_HOG_MIB);

    let (small_ok, small_value) = match &small {
        Ok(v) => (true, json!(v)),
        Err(_) => (false, Value::Null),
    };
    let hog_error = match &hogged {
        Err(e) => first_line(&e.to_string()),
        Ok(v) => format!("HATA: 64 MiB bellek istegi reddedilmedi, deger={v}"),
    };

    // A fresh store proves the host and engine survived the rejected hog.
    let mut fresh_store = wt_store(engine, MEM_LIMIT_BYTES, false);
    let fresh_instance = linker
        .instantiate(&mut fresh_store, module)
        .map_err(|e| format!("bellek sonrasi ornekleme basarisiz: {e}"))?;
    let fib = fresh_instance
        .get_typed_func::<i32, i32>(&mut fresh_store, "fib")
        .map_err(|e| format!("bellek sonrasi fib bulunamadi: {e}"))?;
    let after_ok = matches!(fib.call(&mut fresh_store, 10), Ok(55));

    Ok(json!({
        "sinir_bytes": MEM_LIMIT_BYTES,
        "kucuk_mib": MEM_SMALL_MIB,
        "kucuk_ok": small_ok,
        "kucuk_deger": small_value,
        "kucuk_sonrasi_sayfa": pages_after_small,
        "buyuk_mib": MEM_HOG_MIB,
        "buyuk_reddedildi": hogged.is_err(),
        "buyuk_hata": hog_error,
        "sonrasi_fib10_ok": after_ok,
    }))
}

fn wt_interrupt(
    kind: WtKind,
    wasm: &[u8],
    wl: &Workload,
) -> Result<Value, String> {
    let engine = wt_engine(kind, true, true)?;
    let module = wasmtime::Module::new(&engine, wasm)
        .map_err(|e| format!("kesme derlemesi basarisiz: {e}"))?;
    let linker = wt_linker(&engine)?;

    let mut store = wt_store(&engine, MEM_LIMIT_BYTES, false);
    store
        .set_fuel(wl.spin_fuel)
        .map_err(|e| format!("yakıt ayarlanamadı: {e}"))?;
    store.set_epoch_deadline(1);
    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| format!("kesme orneklemesi basarisiz: {e}"))?;
    let spin = instance
        .get_typed_func::<(), i32>(&mut store, "spin")
        .map_err(|e| format!("spin bulunamadi: {e}"))?;

    let tick_slot: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    let stop = Arc::new(AtomicBool::new(false));
    let ticker_engine = engine.clone();
    let ticker_slot = Arc::clone(&tick_slot);
    let ticker_stop = Arc::clone(&stop);
    let delay_ms = wl.epoch_delay_ms;
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay_ms));
        if ticker_stop.load(Ordering::Relaxed) {
            return;
        }
        {
            let mut slot = ticker_slot.lock().unwrap();
            if slot.is_none() {
                *slot = Some(Instant::now());
            }
        }
        loop {
            if ticker_stop.load(Ordering::Relaxed) {
                break;
            }
            ticker_engine.increment_epoch();
            std::thread::sleep(Duration::from_millis(2));
        }
    });

    let started = Instant::now();
    let result = spin.call(&mut store, ());
    let finished = Instant::now();
    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();

    let tick_instant = *tick_slot
        .lock()
        .map_err(|_| "epoch tiklayici kilidi zehirlendi".to_string())?;
    let total = finished.duration_since(started);
    let propagation = tick_instant.and_then(|t| finished.checked_duration_since(t));
    let delay = propagation.unwrap_or(total);
    let error_text = match &result {
        Err(e) => first_line(&e.to_string()),
        Ok(v) => format!("HATA: spin kesilmeden dondu, deger={v}"),
    };

    Ok(json!({
        "yontem": "fuel+epoch",
        "basari": result.is_err(),
        "yakit": wl.spin_fuel,
        "toplam_ms": round1(total.as_secs_f64() * 1000.0),
        "kesme_gecikmesi_ms": round1(delay.as_secs_f64() * 1000.0),
        "hata": error_text,
    }))
}

fn run_wasmtime(kind: WtKind, wasm: &[u8], wl: &Workload) -> Result<Value, String> {
    let engine = wt_engine(kind, false, false)?;

    let mut compile_samples = Vec::new();
    let mut module_opt: Option<wasmtime::Module> = None;
    for _ in 0..wl.compile_reps {
        let started = Instant::now();
        let module = wasmtime::Module::new(&engine, wasm)
            .map_err(|e| format!("derleme basarisiz: {e}"))?;
        compile_samples.push(started.elapsed());
        module_opt = Some(module);
    }
    let module = module_opt.ok_or_else(|| "derleme ornegi uretilemedi".to_string())?;

    let linker = wt_linker(&engine)?;

    let mut instantiate_samples = Vec::new();
    for _ in 0..wl.instantiate_reps {
        let mut store = wt_store(&engine, MEM_LIMIT_BYTES, false);
        let started = Instant::now();
        let _instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| format!("ornekleme basarisiz: {e}"))?;
        instantiate_samples.push(started.elapsed());
    }

    let mut store = wt_store(&engine, MEM_LIMIT_BYTES, false);
    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| format!("ornek kurma basarisiz: {e}"))?;

    let fib = instance
        .get_typed_func::<i32, i32>(&mut store, "fib")
        .map_err(|e| format!("fib bulunamadi: {e}"))?;
    let sieve = instance
        .get_typed_func::<i32, i32>(&mut store, "sieve")
        .map_err(|e| format!("sieve bulunamadi: {e}"))?;
    let mandel = instance
        .get_typed_func::<(i32, i32, i32), i32>(&mut store, "mandel")
        .map_err(|e| format!("mandel bulunamadi: {e}"))?;
    let bytes_hash = instance
        .get_typed_func::<i32, i64>(&mut store, "bytes_hash")
        .map_err(|e| format!("bytes_hash bulunamadi: {e}"))?;
    let host_calls = instance
        .get_typed_func::<i32, i64>(&mut store, "host_calls")
        .map_err(|e| format!("host_calls bulunamadi: {e}"))?;
    let loop_only = instance
        .get_typed_func::<i32, i64>(&mut store, "loop_only")
        .map_err(|e| format!("loop_only bulunamadi: {e}"))?;
    let alloc_stress = instance
        .get_typed_func::<i32, i64>(&mut store, "alloc_stress")
        .map_err(|e| format!("alloc_stress bulunamadi: {e}"))?;

    let (fib_samples, fib_value) = bench(wl.warmup, wl.measured, || {
        fib.call(&mut store, wl.fib_n).map_err(|e| e.to_string())
    })?;
    let (sieve_samples, sieve_value) = bench(wl.warmup, wl.measured, || {
        sieve.call(&mut store, wl.sieve_n).map_err(|e| e.to_string())
    })?;
    let (mandel_samples, mandel_value) = bench(wl.warmup, wl.measured, || {
        mandel
            .call(&mut store, (wl.mandel_w, wl.mandel_h, wl.mandel_iter))
            .map_err(|e| e.to_string())
    })?;
    let (hash_samples, hash_value) = bench(wl.warmup, wl.measured, || {
        bytes_hash
            .call(&mut store, wl.hash_len)
            .map_err(|e| e.to_string())
    })?;

    let ticks_before = store.data().ticks;
    let (host_samples, host_value) = bench(wl.warmup, wl.measured, || {
        host_calls
            .call(&mut store, wl.host_calls_n)
            .map_err(|e| e.to_string())
    })?;
    let host_ticks = store.data().ticks.wrapping_sub(ticks_before);

    let (loop_samples, loop_value) = bench(wl.warmup, wl.measured, || {
        loop_only
            .call(&mut store, wl.host_calls_n)
            .map_err(|e| e.to_string())
    })?;
    let (alloc_samples, alloc_value) = bench(wl.warmup, wl.measured, || {
        alloc_stress
            .call(&mut store, wl.alloc_n)
            .map_err(|e| e.to_string())
    })?;

    let host_net_ns = round1(
        (median_us(&host_samples) - median_us(&loop_samples)) * 1000.0
            / f64::from(wl.host_calls_n.max(1)),
    );

    Ok(json!({
        "motor": kind.name(),
        "derleme": stats_json(&compile_samples),
        "ornekleme": stats_json(&instantiate_samples),
        "sureler_us": {
            "fib": stats_json(&fib_samples),
            "sieve": stats_json(&sieve_samples),
            "mandel": stats_json(&mandel_samples),
            "bytes_hash": stats_json(&hash_samples),
            "host_calls": stats_json(&host_samples),
            "loop_only": stats_json(&loop_samples),
            "alloc_stress": stats_json(&alloc_samples),
        },
        "host_cagri_basina_net_ns": host_net_ns,
        "host_tick_sayisi": host_ticks,
        "dogruluk_degerleri": {
            "fib": fib_value,
            "sieve": sieve_value,
            "mandel": mandel_value,
            "bytes_hash": hash_value,
            "host_calls": host_value,
            "loop_only": loop_value,
            "alloc_stress": alloc_value,
        },
        "bellek_siniri": wt_memory_test(&engine, &linker, &module)?,
        "kesme": wt_interrupt(kind, wasm, wl)?,
    }))
}

// ---------------------------------------------------------------------------
// wasmi interpreter
// ---------------------------------------------------------------------------

struct MiState {
    limits: wasmi::StoreLimits,
    ticks: u64,
}

fn mi_engine(fuel: bool) -> wasmi::Engine {
    let mut cfg = wasmi::Config::default();
    cfg.compilation_mode(wasmi::CompilationMode::Eager);
    if fuel {
        cfg.consume_fuel(true);
    }
    wasmi::Engine::new(&cfg)
}

fn mi_store(
    engine: &wasmi::Engine,
    mem_limit: usize,
    trap_on_grow_failure: bool,
) -> wasmi::Store<MiState> {
    let state = MiState {
        limits: wasmi::StoreLimitsBuilder::new()
            .memory_size(mem_limit)
            .trap_on_grow_failure(trap_on_grow_failure)
            .build(),
        ticks: 0,
    };
    let mut store = wasmi::Store::new(engine, state);
    store.limiter(|state| &mut state.limits);
    store
}

fn mi_linker(engine: &wasmi::Engine) -> Result<wasmi::Linker<MiState>, String> {
    let mut linker = wasmi::Linker::new(engine);
    linker
        .func_wrap(
            "rowl",
            "host_tick",
            |mut caller: wasmi::Caller<'_, MiState>, x: i32| {
                {
                    let state = caller.data_mut();
                    state.ticks = state.ticks.wrapping_add(1);
                }
                x.wrapping_add(1)
            },
        )
        .map_err(|e| format!("host_tick tanimlanamadi: {e}"))?;
    Ok(linker)
}

fn mi_memory_test(
    engine: &wasmi::Engine,
    linker: &wasmi::Linker<MiState>,
    module: &wasmi::Module,
) -> Result<Value, String> {
    let mut store = mi_store(engine, MEM_LIMIT_BYTES, true);
    let instance = linker
        .instantiate_and_start(&mut store, module)
        .map_err(|e| format!("wasmi bellek testi orneklemesi basarisiz: {e}"))?;
    let hog = instance
        .get_typed_func::<i32, i32>(&store, "memory_hog")
        .map_err(|e| format!("memory_hog bulunamadi: {e}"))?;

    let small = hog.call(&mut store, MEM_SMALL_MIB);
    let pages_after_small = instance
        .get_memory(&store, "memory")
        .map(|memory| memory.size(&store));
    let hogged = hog.call(&mut store, MEM_HOG_MIB);

    let (small_ok, small_value) = match &small {
        Ok(v) => (true, json!(v)),
        Err(_) => (false, Value::Null),
    };
    let hog_error = match &hogged {
        Err(e) => first_line(&e.to_string()),
        Ok(v) => format!("HATA: 64 MiB bellek istegi reddedilmedi, deger={v}"),
    };

    let mut fresh_store = mi_store(engine, MEM_LIMIT_BYTES, false);
    let fresh_instance = linker
        .instantiate_and_start(&mut fresh_store, module)
        .map_err(|e| format!("wasmi bellek sonrasi ornekleme basarisiz: {e}"))?;
    let fib = fresh_instance
        .get_typed_func::<i32, i32>(&fresh_store, "fib")
        .map_err(|e| format!("wasmi bellek sonrasi fib bulunamadi: {e}"))?;
    let after_ok = matches!(fib.call(&mut fresh_store, 10), Ok(55));

    Ok(json!({
        "sinir_bytes": MEM_LIMIT_BYTES,
        "kucuk_mib": MEM_SMALL_MIB,
        "kucuk_ok": small_ok,
        "kucuk_deger": small_value,
        "kucuk_sonrasi_sayfa": pages_after_small,
        "buyuk_mib": MEM_HOG_MIB,
        "buyuk_reddedildi": hogged.is_err(),
        "buyuk_hata": hog_error,
        "sonrasi_fib10_ok": after_ok,
    }))
}

fn mi_interrupt(wasm: &[u8], wl: &Workload) -> Result<Value, String> {
    let engine = mi_engine(true);
    let module = wasmi::Module::new(&engine, wasm)
        .map_err(|e| format!("wasmi kesme derlemesi basarisiz: {e}"))?;
    let linker = mi_linker(&engine)?;

    let mut store = mi_store(&engine, MEM_LIMIT_BYTES, false);
    store
        .set_fuel(wl.spin_fuel)
        .map_err(|e| format!("wasmi yakıt ayarlanamadı: {e}"))?;
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| format!("wasmi kesme orneklemesi basarisiz: {e}"))?;
    let spin = instance
        .get_typed_func::<(), i32>(&store, "spin")
        .map_err(|e| format!("spin bulunamadi: {e}"))?;

    let started = Instant::now();
    let result = spin.call(&mut store, ());
    let elapsed = started.elapsed();
    let error_text = match &result {
        Err(e) => first_line(&e.to_string()),
        Ok(v) => format!("HATA: spin kesilmeden dondu, deger={v}"),
    };

    Ok(json!({
        "yontem": "fuel",
        "basari": result.is_err(),
        "yakit": wl.spin_fuel,
        "toplam_ms": round1(elapsed.as_secs_f64() * 1000.0),
        "kesme_gecikmesi_ms": round1(elapsed.as_secs_f64() * 1000.0),
        "hata": error_text,
    }))
}

fn run_wasmi(wasm: &[u8], wl: &Workload) -> Result<Value, String> {
    let engine = mi_engine(false);

    let mut compile_samples = Vec::new();
    let mut module_opt: Option<wasmi::Module> = None;
    for _ in 0..wl.compile_reps {
        let started = Instant::now();
        let module = wasmi::Module::new(&engine, wasm)
            .map_err(|e| format!("wasmi derleme basarisiz: {e}"))?;
        compile_samples.push(started.elapsed());
        module_opt = Some(module);
    }
    let module = module_opt.ok_or_else(|| "wasmi derleme ornegi uretilemedi".to_string())?;

    let linker = mi_linker(&engine)?;

    let mut instantiate_samples = Vec::new();
    for _ in 0..wl.instantiate_reps {
        let mut store = mi_store(&engine, MEM_LIMIT_BYTES, false);
        let started = Instant::now();
        let _instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| format!("wasmi ornekleme basarisiz: {e}"))?;
        instantiate_samples.push(started.elapsed());
    }

    let mut store = mi_store(&engine, MEM_LIMIT_BYTES, false);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| format!("wasmi ornek kurma basarisiz: {e}"))?;

    let fib = instance
        .get_typed_func::<i32, i32>(&store, "fib")
        .map_err(|e| format!("fib bulunamadi: {e}"))?;
    let sieve = instance
        .get_typed_func::<i32, i32>(&store, "sieve")
        .map_err(|e| format!("sieve bulunamadi: {e}"))?;
    let mandel = instance
        .get_typed_func::<(i32, i32, i32), i32>(&store, "mandel")
        .map_err(|e| format!("mandel bulunamadi: {e}"))?;
    let bytes_hash = instance
        .get_typed_func::<i32, i64>(&store, "bytes_hash")
        .map_err(|e| format!("bytes_hash bulunamadi: {e}"))?;
    let host_calls = instance
        .get_typed_func::<i32, i64>(&store, "host_calls")
        .map_err(|e| format!("host_calls bulunamadi: {e}"))?;
    let loop_only = instance
        .get_typed_func::<i32, i64>(&store, "loop_only")
        .map_err(|e| format!("loop_only bulunamadi: {e}"))?;
    let alloc_stress = instance
        .get_typed_func::<i32, i64>(&store, "alloc_stress")
        .map_err(|e| format!("alloc_stress bulunamadi: {e}"))?;

    let (fib_samples, fib_value) = bench(wl.warmup, wl.measured, || {
        fib.call(&mut store, wl.fib_n).map_err(|e| e.to_string())
    })?;
    let (sieve_samples, sieve_value) = bench(wl.warmup, wl.measured, || {
        sieve.call(&mut store, wl.sieve_n).map_err(|e| e.to_string())
    })?;
    let (mandel_samples, mandel_value) = bench(wl.warmup, wl.measured, || {
        mandel
            .call(&mut store, (wl.mandel_w, wl.mandel_h, wl.mandel_iter))
            .map_err(|e| e.to_string())
    })?;
    let (hash_samples, hash_value) = bench(wl.warmup, wl.measured, || {
        bytes_hash
            .call(&mut store, wl.hash_len)
            .map_err(|e| e.to_string())
    })?;

    let ticks_before = store.data().ticks;
    let (host_samples, host_value) = bench(wl.warmup, wl.measured, || {
        host_calls
            .call(&mut store, wl.host_calls_n)
            .map_err(|e| e.to_string())
    })?;
    let host_ticks = store.data().ticks.wrapping_sub(ticks_before);

    let (loop_samples, loop_value) = bench(wl.warmup, wl.measured, || {
        loop_only
            .call(&mut store, wl.host_calls_n)
            .map_err(|e| e.to_string())
    })?;
    let (alloc_samples, alloc_value) = bench(wl.warmup, wl.measured, || {
        alloc_stress
            .call(&mut store, wl.alloc_n)
            .map_err(|e| e.to_string())
    })?;

    let host_net_ns = round1(
        (median_us(&host_samples) - median_us(&loop_samples)) * 1000.0
            / f64::from(wl.host_calls_n.max(1)),
    );

    Ok(json!({
        "motor": "wasmi",
        "derleme": stats_json(&compile_samples),
        "ornekleme": stats_json(&instantiate_samples),
        "sureler_us": {
            "fib": stats_json(&fib_samples),
            "sieve": stats_json(&sieve_samples),
            "mandel": stats_json(&mandel_samples),
            "bytes_hash": stats_json(&hash_samples),
            "host_calls": stats_json(&host_samples),
            "loop_only": stats_json(&loop_samples),
            "alloc_stress": stats_json(&alloc_samples),
        },
        "host_cagri_basina_net_ns": host_net_ns,
        "host_tick_sayisi": host_ticks,
        "dogruluk_degerleri": {
            "fib": fib_value,
            "sieve": sieve_value,
            "mandel": mandel_value,
            "bytes_hash": hash_value,
            "host_calls": host_value,
            "loop_only": loop_value,
            "alloc_stress": alloc_value,
        },
        "bellek_siniri": mi_memory_test(&engine, &linker, &module)?,
        "kesme": mi_interrupt(wasm, wl)?,
    }))
}

// ---------------------------------------------------------------------------
// Cross-engine correctness and entry point
// ---------------------------------------------------------------------------

fn dogruluk_kontrolu(motorlar: &[Value]) -> Value {
    let keys = [
        "fib",
        "sieve",
        "mandel",
        "bytes_hash",
        "host_calls",
        "loop_only",
        "alloc_stress",
    ];
    let mut farklar: Vec<String> = Vec::new();

    for key in keys {
        let mut values: Vec<Value> = Vec::new();
        for motor in motorlar {
            if let Some(value) = motor["dogruluk_degerleri"].get(key) {
                values.push(value.clone());
            }
        }
        if values.len() > 1 && values.iter().any(|v| v != &values[0]) {
            farklar.push(format!("{key}: motor degerleri ayni degil: {values:?}"));
        }
    }

    let eslesiyor = motorlar.len() == 3 && farklar.is_empty();
    json!({
        "anahtarlar": keys,
        "motor_sayisi": motorlar.len(),
        "eslesiyor": eslesiyor,
        "farklar": farklar,
    })
}

fn main() {
    let mut quick = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--quick" => quick = true,
            "--help" | "-h" => {
                eprintln!("Kullanim: wasm-bench [--quick]");
                return;
            }
            other => {
                eprintln!("Bilinmeyen arguman: {other}");
                eprintln!("Kullanim: wasm-bench [--quick]");
                std::process::exit(2);
            }
        }
    }

    let wl = Workload::new(quick);
    let mut motorlar: Vec<Value> = Vec::new();
    let mut hatalar: Vec<String> = Vec::new();

    for kind in [WtKind::Cranelift, WtKind::Pulley] {
        eprintln!("Motor basliyor: {}", kind.name());
        match run_wasmtime(kind, WASM_BYTES, &wl) {
            Ok(value) => motorlar.push(value),
            Err(e) => {
                let msg = format!("{}: {e}", kind.name());
                eprintln!("HATA: {msg}");
                hatalar.push(msg);
            }
        }
    }

    eprintln!("Motor basliyor: wasmi");
    match run_wasmi(WASM_BYTES, &wl) {
        Ok(value) => motorlar.push(value),
        Err(e) => {
            let msg = format!("wasmi: {e}");
            eprintln!("HATA: {msg}");
            hatalar.push(msg);
        }
    }

    let dogruluk = dogruluk_kontrolu(&motorlar);
    let testler_ok = motorlar.len() == 3
        && motorlar.iter().all(|m| {
            m["bellek_siniri"]["kucuk_ok"].as_bool() == Some(true)
                && m["bellek_siniri"]["buyuk_reddedildi"].as_bool() == Some(true)
                && m["bellek_siniri"]["sonrasi_fib10_ok"].as_bool() == Some(true)
                && m["kesme"]["basari"].as_bool() == Some(true)
        });
    let gecti = hatalar.is_empty()
        && dogruluk["eslesiyor"].as_bool() == Some(true)
        && testler_ok;
    let sonuc = if gecti { "gecti" } else { "kaldi" };

    let out = json!({
        "cihaz": {
            "model": device_model(),
            "arch": std::env::consts::ARCH,
            "os": std::env::consts::OS,
            "aile": std::env::consts::FAMILY,
            "wasm_bytes": WASM_BYTES.len(),
        },
        "olcum": {
            "quick": wl.quick,
            "warmup": wl.warmup,
            "measured": wl.measured,
            "compile_reps": wl.compile_reps,
            "instantiate_reps": wl.instantiate_reps,
            "fib_n": wl.fib_n,
            "sieve_n": wl.sieve_n,
            "mandel_w": wl.mandel_w,
            "mandel_h": wl.mandel_h,
            "mandel_iter": wl.mandel_iter,
            "hash_len": wl.hash_len,
            "host_calls_n": wl.host_calls_n,
            "alloc_n": wl.alloc_n,
            "spin_fuel": wl.spin_fuel,
            "epoch_delay_ms": wl.epoch_delay_ms,
            "wasm_bytes": WASM_BYTES.len(),
            "bellek_siniri_bytes": MEM_LIMIT_BYTES,
        },
        "motorlar": motorlar,
        "dogruluk": dogruluk,
        "hatalar": hatalar,
        "sonuc": sonuc,
    });

    let text = serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".to_string());
    println!("{text}");

    if !gecti {
        eprintln!(
            "HATA: olcum tamamlanamadi ya da dogruluk, bellek siniri veya kesme testlerinden biri kaldi; ayrinti JSON icinde."
        );
        std::process::exit(1);
    }
}

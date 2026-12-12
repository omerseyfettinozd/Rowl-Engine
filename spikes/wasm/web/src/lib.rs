//! K8 web spike: run the embedded guest wasm on wasmi inside a browser
//! (wasm inside wasm) and emit one JSON document.
//!
//! Time source: web_time::Instant, which maps to performance.now() on
//! wasm32-unknown-unknown. std::time::Instant panics on this target.
//!
//! Code sharing note: this file is a small copy of the wasmi-only half of
//! host/src/main.rs (workloads, statistics, the mi_* helpers and
//! run_wasmi). The host is a binary crate that also contains wasmtime,
//! threads, epoch ticking and /proc access, none of which exist on
//! wasm32-unknown-unknown, so it cannot be reused as a library here
//! without a larger refactor. Workload sizes, JSON keys and the
//! statistics formulas stay identical to the host; only the clock,
//! the device description and the output channel differ.

use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use web_time::{Duration, Instant};

const WASM_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/guest.wasm"));
const MEM_LIMIT_BYTES: usize = 16 << 20;
const MEM_SMALL_MIB: i32 = 4;
const MEM_HOG_MIB: i32 = 64;

// ---------------------------------------------------------------------------
// Shared sampling and reporting helpers (copied from the host)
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
    // Kept so the olcum block matches the host JSON exactly. The wasmi
    // interrupt test does not use an epoch delay.
    #[allow(dead_code)]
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

fn user_agent() -> String {
    let global = js_sys::global();
    let navigator = js_sys::Reflect::get(&global, &JsValue::from_str("navigator"));
    if let Ok(navigator) = navigator {
        if let Ok(agent) = js_sys::Reflect::get(&navigator, &JsValue::from_str("userAgent")) {
            if let Some(text) = agent.as_string() {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }
    "bilinmiyor".to_string()
}

// ---------------------------------------------------------------------------
// wasmi interpreter (copied from the host; only the clock differs)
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
        sieve
            .call(&mut store, wl.sieve_n)
            .map_err(|e| e.to_string())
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
// Report assembly and browser output
// ---------------------------------------------------------------------------

fn publish_report(text: &str) {
    let global = js_sys::global();

    if let Ok(parsed) = js_sys::JSON::parse(text) {
        let _ = js_sys::Reflect::set(&global, &JsValue::from_str("__wasmiReport"), &parsed);
    }

    if let Ok(console) = js_sys::Reflect::get(&global, &JsValue::from_str("console")) {
        if let Ok(log) = js_sys::Reflect::get(&console, &JsValue::from_str("log")) {
            if let Ok(log) = log.dyn_into::<js_sys::Function>() {
                let line = format!("WASMI_REPORT {text}");
                let _ = log.call1(&console, &JsValue::from_str(&line));
            }
        }
    }
}

/// Runs the wasmi measurement and returns the report as one compact JSON
/// string. The same JSON is written to the console as
/// `WASMI_REPORT <json>` and stored at `window.__wasmiReport`.
/// Pass `quick = true` for the host's --quick workload sizes.
#[wasm_bindgen]
pub fn run_wasmi_report(quick: bool) -> String {
    let wl = Workload::new(quick);
    let mut motorlar: Vec<Value> = Vec::new();
    let mut hatalar: Vec<String> = Vec::new();

    match run_wasmi(WASM_BYTES, &wl) {
        Ok(value) => motorlar.push(value),
        Err(e) => {
            let msg = format!("wasmi: {e}");
            hatalar.push(msg);
        }
    }

    let keys = [
        "fib",
        "sieve",
        "mandel",
        "bytes_hash",
        "host_calls",
        "loop_only",
        "alloc_stress",
    ];
    // One engine ran in this page, so there is no second engine to
    // compare against. eslesiyor only says the single run produced a
    // value for every key; cross-engine equality stays with the host.
    let gelen_degerler = motorlar.len() == 1
        && keys
            .iter()
            .all(|key| motorlar[0]["dogruluk_degerleri"].get(key).is_some());
    let dogruluk = json!({
        "anahtarlar": keys,
        "motor_sayisi": motorlar.len(),
        "eslesiyor": gelen_degerler,
        "farklar": Vec::<String>::new(),
        "not": "tek motor kosuldu; motorlar arasi karsilastirma yok",
    });
    let testler_ok = motorlar.len() == 1
        && motorlar.iter().all(|m| {
            m["bellek_siniri"]["kucuk_ok"].as_bool() == Some(true)
                && m["bellek_siniri"]["buyuk_reddedildi"].as_bool() == Some(true)
                && m["bellek_siniri"]["sonrasi_fib10_ok"].as_bool() == Some(true)
                && m["kesme"]["basari"].as_bool() == Some(true)
        });
    let gecti = hatalar.is_empty() && dogruluk["eslesiyor"].as_bool() == Some(true) && testler_ok;
    let sonuc = if gecti { "gecti" } else { "kaldi" };

    let out = json!({
        "cihaz": {
            "model": user_agent(),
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
            "zaman_kaynagi": "performance.now (web-time Instant)",
        },
        "motorlar": motorlar,
        "dogruluk": dogruluk,
        "hatalar": hatalar,
        "sonuc": sonuc,
    });

    let text = serde_json::to_string(&out).unwrap_or_else(|_| "{}".to_string());
    publish_report(&text);
    text
}

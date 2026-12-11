//! Workload guest for the K8 wasm spike.
//!
//! The guest deliberately uses std because the wasm32 allocator is needed
//! for the Vec-based workloads. The modules imported from the host use the
//! "rowl" module name and the single function "host_tick".

#[link(wasm_import_module = "rowl")]
unsafe extern "C" {
    fn host_tick(x: i32) -> i32;
}

// ---------------------------------------------------------------------------
// fib: naive recursion. The result fits in i32 for the benchmark sizes used
// by the host, and wrapping_add makes overflow behaviour explicit.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn fib(n: i32) -> i32 {
    if n < 2 {
        return n.max(0);
    }
    fib(n - 1).wrapping_add(fib(n - 2))
}

// ---------------------------------------------------------------------------
// sieve: byte-vector Eratosthenes. Returns pi(n) for n up to the host sizes.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn sieve(n: i32) -> i32 {
    if n < 2 {
        return 0;
    }
    let limit = n as usize;
    let mut is_prime = vec![1u8; limit + 1];
    is_prime[0] = 0;
    if limit >= 1 {
        is_prime[1] = 0;
    }

    let mut p = 2usize;
    while p * p <= limit {
        if is_prime[p] == 1 {
            let mut multiple = p * p;
            while multiple <= limit {
                is_prime[multiple] = 0;
                multiple += p;
            }
        }
        p += 1;
    }

    is_prime.iter().filter(|&&b| b == 1).count() as i32
}

// ---------------------------------------------------------------------------
// mandel: floating-point escape-time sum over a rectangular grid.
// The division denominators are clamped so a 1-wide or 1-high grid is safe.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn mandel(w: i32, h: i32, max_iter: i32) -> i32 {
    if w <= 0 || h <= 0 || max_iter <= 0 {
        return 0;
    }

    let x_denominator = (w - 1).max(1) as f64;
    let y_denominator = (h - 1).max(1) as f64;
    let mut total: i64 = 0;

    for y in 0..h {
        let ci = -1.2 + 2.4 * (y as f64) / y_denominator;
        for x in 0..w {
            let cr = -2.0 + 3.0 * (x as f64) / x_denominator;
            let mut zr: f64 = 0.0;
            let mut zi: f64 = 0.0;
            let mut iter = 0i32;
            while iter < max_iter {
                let next_r = zr * zr - zi * zi + cr;
                let next_i = 2.0 * zr * zi + ci;
                zr = next_r;
                zi = next_i;
                iter += 1;
                if zr * zr + zi * zi > 4.0 {
                    break;
                }
            }
            total += i64::from(iter);
        }
    }

    std::hint::black_box(total) as i32
}

// ---------------------------------------------------------------------------
// bytes_hash: FNV-1a 64 over a deterministic in-memory byte buffer.
// Returned as i64 so both engines transport the exact bit pattern.
// ---------------------------------------------------------------------------

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[unsafe(no_mangle)]
pub extern "C" fn bytes_hash(len: i32) -> i64 {
    if len <= 0 {
        return FNV_OFFSET as i64;
    }

    let n = len as usize;
    let mut buf: Vec<u8> = Vec::with_capacity(n);
    for i in 0..n {
        let byte = (i.wrapping_mul(31).wrapping_add(17) & 0xff) as u8;
        buf.push(byte);
    }

    let mut hash = FNV_OFFSET;
    for &byte in &buf {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }

    std::hint::black_box(&buf);
    hash as i64
}

// ---------------------------------------------------------------------------
// loop_only: same loop shape as host_calls, without an imported call.
// The host subtracts its median duration from host_calls to estimate the
// net bridge cost. black_box inside the loop prevents the compiler from
// replacing the loop with a closed-form sum.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn loop_only(n: i32) -> i64 {
    let mut acc: i64 = 0;
    for i in 0..n.max(0) {
        let value = std::hint::black_box(i);
        acc = acc.wrapping_add(i64::from(value));
    }
    std::hint::black_box(acc)
}

// ---------------------------------------------------------------------------
// host_calls: one imported host call per iteration. This is the bridge-cost
// workload measured by the host.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn host_calls(n: i32) -> i64 {
    let mut acc: i64 = 0;
    for i in 0..n.max(0) {
        // SAFETY: host_tick is provided by every host linker in this spike
        // with the matching (i32) -> i32 signature.
        let result = unsafe { host_tick(i) };
        acc = acc.wrapping_add(i64::from(result));
    }
    std::hint::black_box(acc)
}

// ---------------------------------------------------------------------------
// alloc_stress: repeated Vec growth without reserving capacity, followed by
// a strided checksum so the pushes cannot be optimized away.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn alloc_stress(n: i32) -> i64 {
    let count = n.max(0) as usize;
    let mut values: Vec<u8> = Vec::new();
    let mut checksum: u64 = 0;

    for i in 0..count {
        let mixed = (i as u32).wrapping_mul(2_654_435_761);
        let byte = (mixed >> 24) as u8;
        values.push(byte);
        checksum = checksum.wrapping_add(u64::from(byte));
    }

    for &byte in values.iter().skip(4096).step_by(4096) {
        checksum = checksum.wrapping_add(u64::from(byte));
    }

    checksum ^= values.len() as u64;
    std::hint::black_box(&values);
    checksum as i64
}

// ---------------------------------------------------------------------------
// memory_hog: allocate the requested number of MiB and touch one byte per
// page. A host memory limit turns the allocation into a clean trap error
// instead of a host crash; without a limit it returns a positive checksum.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn memory_hog(mib: i32) -> i32 {
    if mib <= 0 {
        return 0;
    }

    let len = (mib as usize).checked_mul(1024 * 1024).unwrap_or(usize::MAX);
    let mut data = vec![0u8; len];

    let mut touch: u64 = 0;
    let mut i = 0usize;
    while i < len {
        data[i] = (i >> 12) as u8;
        touch += u64::from(data[i]);
        i += 4096;
    }

    std::hint::black_box(&data);
    touch as i32
}

// ---------------------------------------------------------------------------
// spin: never returns. The host interrupts it with fuel (plus epoch ticks
// for wasmtime). black_box keeps every iteration observable.
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn spin() -> i32 {
    let mut x: i32 = 0;
    loop {
        x = x.wrapping_add(1);
        std::hint::black_box(x);
    }
}

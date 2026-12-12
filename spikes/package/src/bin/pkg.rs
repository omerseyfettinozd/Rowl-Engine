//! pkg bench   — hashing / signing / obfuscation costs, open + scene-load times on a ~150 MB package
//! pkg tamper  — every known attack must be rejected with the right error
//! pkg fuzz N  — random mutations: no panic, no accepted-but-different content when signed
//! pkg compat <package> <public-key> — verify a package written by another build
//!               (public-key: file with 32 raw bytes, file with hex text, or 64-char hex);
//!               one JSON line on stdout, exit 0 iff the package verifies

use aes_gcm::aead::{AeadInPlace, KeyInit};
use package_spike::*;
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(n + 8);
        while v.len() < n {
            v.extend_from_slice(&self.next().to_le_bytes());
        }
        v.truncate(n);
        v
    }
}

fn scene_json(i: usize) -> Vec<u8> {
    let mut s = format!("{{\"id\":\"scene-{i}\",\"nodes\":[");
    for k in 0..200 {
        s += &format!("{{\"id\":\"n{k}\",\"type\":\"say\",\"who\":\"anna\",\"text\":\"Line {k} of scene {i}, the rain keeps falling.\",\"next\":\"n{}\"}},", k + 1);
    }
    s += "{}]}";
    s.into_bytes()
}

/// ~150 MB "game": 60 images (1.5 MB, already compressed → stored), 40 audio (1 MB), 300 scenes (zstd).
fn game(rng: &mut Rng) -> Builder {
    let mut b = Builder::new();
    for i in 0..60 {
        b.add(&format!("images/bg{i:03}.webp"), rng.bytes(1_500_000), false);
    }
    for i in 0..40 {
        b.add(&format!("audio/track{i:03}.opus"), rng.bytes(1_000_000), false);
    }
    for i in 0..300 {
        b.add(&format!("scenes/s{i:03}.json"), scene_json(i), true);
    }
    b
}

fn ms(t: Instant) -> f64 {
    (t.elapsed().as_secs_f64() * 1e5).round() / 100.0
}

fn mbps(bytes: usize, t: Instant) -> f64 {
    (bytes as f64 / 1e6 / t.elapsed().as_secs_f64()).round()
}

fn bench() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    let buf = rng.bytes(64 << 20);
    let t = Instant::now();
    std::hint::black_box(blake3::hash(&buf));
    let blake = mbps(buf.len(), t);
    let t = Instant::now();
    {
        use sha2::Digest;
        std::hint::black_box(sha2::Sha256::digest(&buf));
    }
    let sha = mbps(buf.len(), t);
    let key = obf_key(b"game-secret");
    let mut b2 = buf.clone();
    let t = Instant::now();
    {
        use chacha20::cipher::{KeyIvInit, StreamCipher};
        chacha20::ChaCha20::new(&key.into(), &[0u8; 12].into()).apply_keystream(&mut b2);
    }
    let chacha = mbps(b2.len(), t);
    let t = Instant::now();
    let tag = aes_gcm::Aes256Gcm::new_from_slice(&key).unwrap().encrypt_in_place_detached(&[0u8; 12].into(), b"", &mut b2).unwrap();
    std::hint::black_box(tag);
    let aes = mbps(b2.len(), t);
    let t = Instant::now();
    let z = zstd::bulk::compress(&scene_json(1).repeat(400), 3).unwrap();
    let t2 = Instant::now();
    let unz = zstd::bulk::decompress(&z, 64 << 20).unwrap();
    let zstd_out = mbps(unz.len(), t2);
    let _ = t;

    let sk = test_key("author");
    let msg = [7u8; 72];
    let t = Instant::now();
    for _ in 0..1000 {
        use ed25519_dalek::Signer;
        std::hint::black_box(sk.sign(&msg));
    }
    let sign_us = t.elapsed().as_secs_f64() * 1e3;
    let sig = {
        use ed25519_dalek::Signer;
        sk.sign(&msg)
    };
    let pk = sk.verifying_key();
    let t = Instant::now();
    for _ in 0..1000 {
        pk.verify_strict(&msg, &sig).unwrap();
    }
    let verify_us = t.elapsed().as_secs_f64() * 1e3;

    let mut out = serde_json::Map::new();
    let policy = Policy { require_signature: true, trusted: vec![pk] };
    for obf in [false, true] {
        let mut rng = Rng(42);
        let t = Instant::now();
        let pkg = game(&mut rng).build(obf.then_some(&key), Some(&sk));
        let build = ms(t);
        let t = Instant::now();
        let p = Package::open(&pkg, &policy).unwrap();
        let open = ms(t);
        let t = Instant::now();
        p.verify_all().unwrap();
        let verify_all = ms(t);
        // One scene: 2 backgrounds, 1 track, 1 scene file.
        let names = ["images/bg007.webp", "images/bg008.webp", "audio/track003.opus", "scenes/s042.json"];
        let mut samples = Vec::new();
        for _ in 0..20 {
            let t = Instant::now();
            let mut n = 0;
            for name in names {
                n += p.read(name, Some(&key)).unwrap().len();
            }
            std::hint::black_box(n);
            samples.push(t.elapsed().as_secs_f64() * 1e3);
        }
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
        // Same bytes with a plain memcpy, as the floor.
        let t = Instant::now();
        for name in names {
            let e = p.entries.iter().find(|e| e.path == name).unwrap();
            std::hint::black_box(pkg[e.off as usize..(e.off + e.stored) as usize].to_vec());
        }
        let floor = ms(t);
        let t = Instant::now();
        let mut total = 0;
        for e in &p.entries {
            total += p.read(&e.path, Some(&key)).unwrap().len();
        }
        let all = ms(t);
        let tag = if obf { "obf" } else { "plain" };
        out.insert(format!("{tag}_package_mb"), ((pkg.len() as f64 / 1e6).round()).into());
        out.insert(format!("{tag}_build_ms"), build.into());
        out.insert(format!("{tag}_open_ms"), open.into());
        out.insert(format!("{tag}_verify_all_ms"), verify_all.into());
        out.insert(format!("{tag}_scene_load_p50_ms"), ((samples[10] * 100.0).round() / 100.0).into());
        out.insert(format!("{tag}_scene_copy_floor_ms"), floor.into());
        out.insert(format!("{tag}_read_all_ms"), all.into());
        out.insert(format!("{tag}_read_all_mb"), ((total as f64 / 1e6).round()).into());
    }
    out.insert("blake3_mb_s".into(), blake.into());
    out.insert("sha256_mb_s".into(), sha.into());
    out.insert("chacha20_mb_s".into(), chacha.into());
    out.insert("aes256gcm_mb_s".into(), aes.into());
    out.insert("zstd_decompress_mb_s".into(), zstd_out.into());
    out.insert("ed25519_sign_us".into(), ((sign_us * 100.0).round() / 100.0).into());
    out.insert("ed25519_verify_us".into(), ((verify_us * 100.0).round() / 100.0).into());
    out.insert("arch".into(), std::env::consts::ARCH.into());
    println!("PKG_BENCH {}", serde_json::Value::Object(out));
}

/// Builds an unsigned package from a hand-written index (to reach the reader's checks).
fn craft(blobs: &[&[u8]], entries: serde_json::Value) -> Vec<u8> {
    let mut out = vec![0u8; HEADER];
    for b in blobs {
        out.extend_from_slice(b);
    }
    let idx = serde_json::to_vec(&entries).unwrap();
    out[0..8].copy_from_slice(MAGIC);
    out[8..12].copy_from_slice(&2u32.to_le_bytes());
    let idx_off = out.len() as u64;
    out[16..24].copy_from_slice(&idx_off.to_le_bytes());
    out[24..32].copy_from_slice(&(idx.len() as u64).to_le_bytes());
    out.extend_from_slice(&idx);
    out
}

fn tamper() {
    let author = test_key("author");
    let attacker = test_key("attacker");
    let strict = Policy { require_signature: true, trusted: vec![author.verifying_key()] };
    let dev = Policy { require_signature: false, trusted: vec![author.verifying_key()] };
    let mut b = Builder::new();
    b.add("scenes/a.json", b"{\"id\":\"a\"}".repeat(100), true);
    b.add("images/x.webp", vec![9u8; 5000], false);
    let good = b.build(None, Some(&author));
    let idx_off = u64::from_le_bytes(good[16..24].try_into().unwrap()) as usize;
    let mut pass = 0;
    let mut fail = 0;
    let mut check = |name: &str, r: Result<(), Error>, want: &dyn Fn(&Error) -> bool| {
        let ok = matches!(&r, Err(e) if want(e));
        if ok { pass += 1 } else { fail += 1 }
        println!("PKG_TAMPER\t{}\t{name}\t{:?}", if ok { "GECTI" } else { "KALDI" }, r.err());
    };
    let read_all = |d: &[u8], pol: &Policy| -> Result<(), Error> {
        let p = Package::open(d, pol)?;
        for e in &p.entries {
            p.read(&e.path, None)?;
        }
        Ok(())
    };
    // Baseline must succeed.
    let base = read_all(&good, &strict);
    println!("PKG_TAMPER\t{}\tsaglam_paket\t{:?}", if base.is_ok() { "GECTI" } else { "KALDI" }, base.err());

    let mut d = good.clone();
    d[HEADER + 3] ^= 1;
    check("veri_bayti_degisti", read_all(&d, &strict), &|e| matches!(e, Error::Hash(_)));
    let mut d = good.clone();
    d[idx_off + 5] ^= 1;
    check("dizin_bayti_degisti", read_all(&d, &strict), &|e| matches!(e, Error::BadSignature));
    // Rewrite payload + its hash in the index, keep the old signature.
    {
        let mut p: Vec<Entry> = serde_json::from_slice(&good[idx_off..good.len() - FOOTER]).unwrap();
        let mut d = good[..idx_off].to_vec();
        let e = p.iter_mut().find(|e| e.comp == "none").unwrap();
        d[e.off as usize] ^= 0xff;
        e.hash = blake3::hash(&d[e.off as usize..(e.off + e.stored) as usize]).to_hex().to_string();
        let idx = serde_json::to_vec(&p).unwrap();
        d[24..32].copy_from_slice(&(idx.len() as u64).to_le_bytes());
        d.extend_from_slice(&idx);
        d.extend_from_slice(&good[good.len() - FOOTER..]);
        check("veri+ozet_yeniden_yazildi_eski_imza", read_all(&d, &strict), &|e| matches!(e, Error::BadSignature));
    }
    let mut d = good.clone();
    d[12] ^= 1;
    check("bayrak_degisti", read_all(&d, &strict), &|e| matches!(e, Error::BadSignature));
    {
        let mut b = Builder::new();
        b.add("scenes/a.json", b"{\"id\":\"evil\"}".to_vec(), true);
        let evil = b.build(None, Some(&attacker));
        check("saldirgan_anahtariyla_imzali", read_all(&evil, &strict), &|e| matches!(e, Error::UntrustedKey));
        // Attacker keeps the author's public key + key id but signs with their own key.
        let mut d = evil.clone();
        let n = d.len();
        let f = n - FOOTER;
        let pk = author.verifying_key();
        d[f..f + 8].copy_from_slice(&key_id(&pk));
        d[f + 8..f + 40].copy_from_slice(pk.as_bytes());
        check("yazar_anahtari_saldirgan_imzasi", read_all(&d, &strict), &|e| matches!(e, Error::BadSignature));
    }
    {
        let mut b = Builder::new();
        b.add("scenes/a.json", b"{}".to_vec(), true);
        let unsigned = b.build(None, None);
        check("imzasiz_paket_imza_zorunlu", read_all(&unsigned, &strict), &|e| matches!(e, Error::Unsigned));
        // Strip the footer and clear the signed flag.
        let mut d = good[..good.len() - FOOTER].to_vec();
        d[12] &= !2;
        check("imza_sokuldu", read_all(&d, &strict), &|e| matches!(e, Error::Unsigned));
    }
    {
        // Another package by the same author: signature from it pasted onto this one.
        let mut b = Builder::new();
        b.add("scenes/a.json", b"{\"id\":\"b\"}".to_vec(), true);
        let other = b.build(None, Some(&author));
        let mut d = good.clone();
        let n = d.len();
        d[n - FOOTER..].copy_from_slice(&other[other.len() - FOOTER..]);
        check("baska_paketin_imzasi", read_all(&d, &strict), &|e| matches!(e, Error::BadSignature));
    }
    check("kesik_dosya", read_all(&good[..good.len() - 30], &strict), &|e| matches!(e, Error::Format(_)));
    check("bos_dosya", read_all(&[], &strict), &|e| matches!(e, Error::Format(_)));

    // Reader limits (dev policy: unsigned allowed, so the parser itself is the guard).
    let blob = vec![1u8; 100];
    let ent = |path: &str, off: u64, stored: u64, raw: u64, comp: &str, data: &[u8]| {
        serde_json::json!({"path": path, "off": off, "stored": stored, "raw": raw, "comp": comp, "hash": blake3::hash(data).to_hex().to_string()})
    };
    for (name, path) in [
        ("yol_ust_dizin", "../../etc/passwd"),
        ("yol_ic_ust_dizin", "images/../../x"),
        ("yol_mutlak", "/etc/passwd"),
        ("yol_ters_bolu", "images\\..\\x"),
        ("yol_surucu", "C:/x"),
        ("yol_bos_bolum", "images//x"),
        ("yol_nokta", "./x"),
        ("yol_nul", "a\u{0}b"),
    ] {
        let d = craft(&[&blob], serde_json::json!([ent(path, 32, 100, 100, "none", &blob)]));
        check(name, read_all(&d, &dev), &|e| matches!(e, Error::Path(_)));
    }
    let d = craft(&[&blob, &blob], serde_json::json!([ent("A.png", 32, 100, 100, "none", &blob), ent("a.png", 132, 100, 100, "none", &blob)]));
    check("yinelenen_ad_buyuk_kucuk", read_all(&d, &dev), &|e| matches!(e, Error::Path(_)));
    let d = craft(&[&blob], serde_json::json!([ent("a", 32, 100, 100, "none", &blob), ent("b", 82, 50, 50, "none", &blob[..50])]));
    check("ust_uste_binen", read_all(&d, &dev), &|e| matches!(e, Error::Format(_)));
    let d = craft(&[&blob], serde_json::json!([ent("a", 32, 5000, 5000, "none", &blob)]));
    check("dizin_disina_tasan", read_all(&d, &dev), &|e| matches!(e, Error::Format(_)));
    let d = craft(&[&blob], serde_json::json!([ent("a", 32, u64::MAX - 10, 0, "none", &blob)]));
    check("tamsayi_tasmasi", read_all(&d, &dev), &|e| matches!(e, Error::Format(_)));
    let bomb = zstd::bulk::compress(&vec![0u8; 50 << 20], 19).unwrap();
    println!("PKG_TAMPER\tBILGI\tbomba_boyutu\t{} bayt → 50 MiB (oran {})", bomb.len(), (50 << 20) / bomb.len());
    let d = craft(&[&bomb], serde_json::json!([ent("b.json", 32, bomb.len() as u64, 50 << 20, "zstd", &bomb)]));
    check("sikistirma_bombasi_dogru_beyan", read_all(&d, &dev), &|e| matches!(e, Error::Bomb(_)));
    let d = craft(&[&bomb], serde_json::json!([ent("b.json", 32, bomb.len() as u64, 1000, "zstd", &bomb)]));
    check("sikistirma_bombasi_yalan_beyan", read_all(&d, &dev), &|e| matches!(e, Error::Bomb(_)));
    let d = craft(&[&blob], serde_json::json!([ent("a", 32, 100, 1 << 40, "zstd", &blob)]));
    check("dev_ham_boyut", read_all(&d, &dev), &|e| matches!(e, Error::Bomb(_)));
    let d = craft(&[&blob], serde_json::json!([ent("a", 32, 100, 100, "lz4", &blob)]));
    check("bilinmeyen_sikistirma", read_all(&d, &dev), &|e| matches!(e, Error::Format(_)));
    let mut d = craft(&[&blob], serde_json::json!([ent("a", 32, 100, 100, "none", &blob)]));
    d[24..32].copy_from_slice(&(1u64 << 40).to_le_bytes());
    check("dev_dizin_uzunlugu", read_all(&d, &dev), &|e| matches!(e, Error::Format(_)));
    println!("PKG_TAMPER_SUMMARY {{\"pass\":{pass},\"fail\":{fail}}}");
}

fn fuzz(n: u64) {
    let author = test_key("author");
    let strict = Policy { require_signature: true, trusted: vec![author.verifying_key()] };
    let dev = Policy { require_signature: false, trusted: vec![author.verifying_key()] };
    let mut b = Builder::new();
    b.add("scenes/a.json", b"{\"id\":\"a\",\"t\":\"hello\"}".repeat(50), true);
    b.add("images/x.webp", (0..3000u32).map(|i| (i * 7) as u8).collect(), false);
    let key = obf_key(b"s");
    let signed = b.build(Some(&key), Some(&author));
    let mut b = Builder::new();
    b.add("scenes/a.json", b"{\"id\":\"a\",\"t\":\"hello\"}".repeat(50), true);
    b.add("images/x.webp", (0..3000u32).map(|i| (i * 7) as u8).collect(), false);
    let unsigned = b.build(None, None);
    let contents = |d: &[u8], pol: &Policy, k: Option<&[u8; 32]>| -> Result<Vec<(String, Vec<u8>)>, Error> {
        let p = Package::open(d, pol)?;
        let mut v = Vec::new();
        for e in &p.entries {
            v.push((e.path.clone(), p.read(&e.path, k)?));
        }
        Ok(v)
    };
    std::panic::set_hook(Box::new(|_| {}));
    for (label, base, pol, k) in [("imzali", &signed, &strict, Some(&key)), ("imzasiz_gelistirme", &unsigned, &dev, None)] {
        let want = contents(base, pol, k).unwrap();
        let (mut rejected, mut same, mut different, mut panics) = (0u64, 0u64, 0u64, 0u64);
        let mut rng = Rng(0xfeed ^ n);
        let t = Instant::now();
        for _ in 0..n {
            let mut d = base.clone();
            match rng.next() % 4 {
                0 | 1 => {
                    for _ in 0..1 + rng.next() % 8 {
                        let i = (rng.next() as usize) % d.len();
                        d[i] ^= 1 << (rng.next() % 8);
                    }
                }
                2 => {
                    let cut = (rng.next() as usize) % d.len();
                    d.truncate(cut);
                }
                _ => {
                    let i = (rng.next() as usize) % d.len();
                    let len = 1 + (rng.next() % 16) as usize;
                    let b = rng.bytes(len);
                    d.splice(i..i, b);
                }
            }
            match std::panic::catch_unwind(|| contents(&d, pol, k)) {
                Err(_) => panics += 1,
                Ok(Err(_)) => rejected += 1,
                Ok(Ok(v)) if v == want => same += 1,
                Ok(Ok(_)) => different += 1,
            }
        }
        println!(
            "PKG_FUZZ {}",
            serde_json::json!({"mode": label, "cases": n, "rejected": rejected, "accepted_same": same, "accepted_different": different, "panics": panics, "secs": (t.elapsed().as_secs_f64()*10.0).round()/10.0})
        );
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn hex_decode_key(text: &str) -> Result<[u8; 32], String> {
    fn nibble(c: u8) -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err("açık anahtar hex değil".to_string()),
        }
    }
    let t = text.trim();
    let t = t.strip_prefix("0x").unwrap_or(t);
    let b = t.as_bytes();
    if b.len() != 64 {
        return Err("açık anahtar hex metni 64 hane olmalı".to_string());
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = (nibble(b[2 * i])? << 4) | nibble(b[2 * i + 1])?;
    }
    Ok(out)
}

/// Public key argument: an existing file (32 raw bytes, or hex text), else 64-char hex.
fn parse_public_key(arg: &str) -> Result<ed25519_dalek::VerifyingKey, String> {
    let raw: [u8; 32] = if std::path::Path::new(arg).exists() {
        let bytes = std::fs::read(arg).map_err(|e| format!("açık anahtar dosyası okunamadı: {e}"))?;
        if bytes.len() == 32 {
            let mut a = [0u8; 32];
            a.copy_from_slice(&bytes);
            a
        } else {
            let text = std::str::from_utf8(&bytes).map_err(|_| "açık anahtar dosyası 32 bayt ya da hex metin olmalı".to_string())?;
            hex_decode_key(text)?
        }
    } else {
        hex_decode_key(arg)?
    };
    ed25519_dalek::VerifyingKey::from_bytes(&raw).map_err(|e| format!("açık anahtar geçersiz: {e:?}"))
}

/// Compatibility check for a package built by another version: signature +
/// index (`Package::open`), every stored hash (`verify_all`), and, when the
/// package is not obfuscated, decompression of every entry. Prints exactly
/// one JSON line; returns the `ok` value (also the exit-code decision).
fn compat(package_path: &str, key_arg: &str) -> bool {
    let mut out = serde_json::json!({
        "command": "compat",
        "ok": false,
        "signature_ok": false,
        "hashes_ok": false,
        "decompressed_ok": serde_json::Value::Null,
        "decompress_note": serde_json::Value::Null,
        "package": package_path,
        "package_len": serde_json::Value::Null,
        "public_key_hex": serde_json::Value::Null,
        "key_id_hex": serde_json::Value::Null,
        "entries": serde_json::Value::Null,
        "paths": [],
        "total_raw_bytes": serde_json::Value::Null,
        "error": serde_json::Value::Null,
    });
    fn fail(out: &mut serde_json::Value, msg: String) -> bool {
        out["error"] = serde_json::Value::String(msg);
        println!("{out}");
        false
    }
    let pk = match parse_public_key(key_arg) {
        Ok(pk) => pk,
        Err(e) => return fail(&mut out, e),
    };
    out["public_key_hex"] = hex_encode(pk.as_bytes()).into();
    let data = match std::fs::read(package_path) {
        Ok(d) => d,
        Err(e) => return fail(&mut out, format!("paket okunamadı: {e}")),
    };
    out["package_len"] = data.len().into();
    let policy = Policy { require_signature: true, trusted: vec![pk] };
    let pkg = match Package::open(&data, &policy) {
        Ok(p) => p,
        Err(e) => return fail(&mut out, format!("imza/dizin doğrulanamadı: {e:?}")),
    };
    out["signature_ok"] = true.into();
    if let Some(id) = pkg.signer {
        out["key_id_hex"] = hex_encode(&id).into();
    }
    out["entries"] = pkg.entries.len().into();
    out["paths"] = serde_json::json!(pkg.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>());
    match pkg.verify_all() {
        Ok(()) => out["hashes_ok"] = true.into(),
        Err(e) => return fail(&mut out, format!("kayıt özetleri doğrulanamadı: {e:?}")),
    }
    // Decompress every entry unless obfuscation blocks it; an obfuscated
    // package whose signature and hashes verified is still compatible.
    let mut total_raw: u64 = 0;
    let mut obfuscated = false;
    for e in &pkg.entries {
        match pkg.read(&e.path, None) {
            Ok(bytes) => total_raw += bytes.len() as u64,
            Err(Error::Format("karıştırma anahtarı yok")) => {
                obfuscated = true;
                break;
            }
            Err(e) => {
                out["decompressed_ok"] = false.into();
                return fail(&mut out, format!("kayıt açılamadı: {e:?}"));
            }
        }
    }
    if obfuscated {
        out["decompress_note"] = "karıştırmalı paket: kayıtlar açılmadan imza+özet doğrulandı".into();
    } else {
        out["decompressed_ok"] = true.into();
        out["total_raw_bytes"] = total_raw.into();
    }
    out["ok"] = true.into();
    println!("{out}");
    true
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("bench") => bench(),
        Some("tamper") => tamper(),
        Some("fuzz") => fuzz(a.get(1).and_then(|s| s.parse().ok()).unwrap_or(20_000)),
        Some("compat") => match (a.get(1), a.get(2)) {
            (Some(p), Some(k)) => {
                if !compat(p, k) {
                    std::process::exit(1);
                }
            }
            _ => {
                eprintln!("kullanım: pkg compat <paket> <açık-anahtar: 32 baytlık dosya, hex metin dosyası ya da 64 haneli hex>");
                std::process::exit(2);
            }
        },
        _ => eprintln!("kullanım: pkg bench|tamper|fuzz [N]|compat <paket> <açık-anahtar>"),
    }
}

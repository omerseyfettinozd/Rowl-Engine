//! K34 + K46 spike: signed `.rowlpkg` v2.
//!
//! Layout:
//! ```text
//! [0..8)   magic "RWLPKG2\0"
//! [8..12)  version (u32 LE) = 2
//! [12..16) flags (bit0 = obfuscated entries, bit1 = signed)
//! [16..24) index offset (u64)      [24..32) index length (u64)
//! [32..)   entry data, then the index (JSON), then the footer if signed:
//!          key id (8) | public key (32) | signature (64) | "RWLSIG2\0" (8)
//! ```
//! The signature covers `"rowl-pkg-v2\0" || header[0..32] || blake3(index)`. Every index entry
//! carries blake3 of its *stored* bytes, so one signature check at open time plus a hash check
//! per read covers the whole file. Reads are lazy: only the entries a scene needs are hashed.

use chacha20::cipher::{KeyIvInit, StreamCipher};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAGIC: &[u8; 8] = b"RWLPKG2\0";
pub const SIG_MAGIC: &[u8; 8] = b"RWLSIG2\0";
pub const HEADER: usize = 32;
pub const FOOTER: usize = 8 + 32 + 64 + 8;
const DOMAIN: &[u8] = b"rowl-pkg-v2\0";

/// Reader limits (all checked before any allocation that depends on file contents).
pub const MAX_INDEX: u64 = 64 << 20;
pub const MAX_ENTRIES: usize = 1 << 20;
pub const MAX_ENTRY_RAW: u64 = 4 << 30;
pub const MAX_RATIO: u64 = 200;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub off: u64,
    pub stored: u64,
    pub raw: u64,
    /// "none" | "zstd"
    pub comp: String,
    /// blake3 of the stored bytes, hex.
    pub hash: String,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Format(&'static str),
    Path(String),
    Unsigned,
    UntrustedKey,
    BadSignature,
    Hash(String),
    Bomb(String),
    Missing,
}

pub struct Builder {
    entries: Vec<(String, Vec<u8>, bool)>,
}

/// Key for K46 obfuscation. In a shipped game this is derived from a secret compiled into the
/// game binary, so it only stops casual extraction (anyone with the binary can recover it).
pub fn obf_key(game_secret: &[u8]) -> [u8; 32] {
    blake3::derive_key("rowl obfuscation v1", game_secret)
}

fn obf_apply(key: &[u8; 32], path: &str, data: &mut [u8]) {
    let nonce: [u8; 12] = blake3::hash(path.as_bytes()).as_bytes()[..12].try_into().unwrap();
    let mut c = chacha20::ChaCha20::new(key.into(), &nonce.into());
    c.apply_keystream(data);
}

/// Path rules: relative, '/'-separated, no empty / "." / ".." segments, no backslash, no NUL,
/// no drive letters, ≤ 512 bytes.
pub fn check_path(p: &str) -> Result<(), Error> {
    let bad = |why: &str| Err(Error::Path(format!("{why}: {p:?}")));
    if p.is_empty() || p.len() > 512 {
        return bad("uzunluk");
    }
    if p.starts_with('/') || p.contains('\\') || p.contains('\0') || p.contains(':') {
        return bad("mutlak ya da yasak karakter");
    }
    if p.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
        return bad("yasak bölüm");
    }
    if p.chars().any(|c| c.is_control()) {
        return bad("denetim karakteri");
    }
    Ok(())
}

impl Builder {
    pub fn new() -> Self {
        Builder { entries: Vec::new() }
    }
    pub fn add(&mut self, path: &str, data: Vec<u8>, compress: bool) {
        self.entries.push((path.to_string(), data, compress));
    }

    pub fn build(self, obf: Option<&[u8; 32]>, signer: Option<&SigningKey>) -> Vec<u8> {
        let mut out = vec![0u8; HEADER];
        let mut index = Vec::new();
        for (path, data, compress) in self.entries {
            let raw = data.len() as u64;
            let (mut stored, comp) = if compress {
                (zstd::bulk::compress(&data, 3).unwrap(), "zstd")
            } else {
                (data, "none")
            };
            if let Some(k) = obf {
                obf_apply(k, &path, &mut stored);
            }
            index.push(Entry {
                path,
                off: out.len() as u64,
                stored: stored.len() as u64,
                raw,
                comp: comp.into(),
                hash: blake3::hash(&stored).to_hex().to_string(),
            });
            out.extend_from_slice(&stored);
        }
        let idx = serde_json::to_vec(&index).unwrap();
        let flags = obf.is_some() as u32 | ((signer.is_some() as u32) << 1);
        out[0..8].copy_from_slice(MAGIC);
        out[8..12].copy_from_slice(&2u32.to_le_bytes());
        out[12..16].copy_from_slice(&flags.to_le_bytes());
        let idx_off = out.len() as u64;
        out[16..24].copy_from_slice(&idx_off.to_le_bytes());
        out[24..32].copy_from_slice(&(idx.len() as u64).to_le_bytes());
        out.extend_from_slice(&idx);
        if let Some(sk) = signer {
            let msg = signed_message(&out[..HEADER], &idx);
            let sig = sk.sign(&msg);
            let pk = sk.verifying_key();
            out.extend_from_slice(&key_id(&pk));
            out.extend_from_slice(pk.as_bytes());
            out.extend_from_slice(&sig.to_bytes());
            out.extend_from_slice(SIG_MAGIC);
        }
        out
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

pub fn key_id(pk: &VerifyingKey) -> [u8; 8] {
    blake3::hash(pk.as_bytes()).as_bytes()[..8].try_into().unwrap()
}

fn signed_message(header: &[u8], index: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(DOMAIN.len() + HEADER + 32);
    m.extend_from_slice(DOMAIN);
    m.extend_from_slice(&header[..HEADER]);
    m.extend_from_slice(blake3::hash(index).as_bytes());
    m
}

pub struct Policy {
    pub require_signature: bool,
    pub trusted: Vec<VerifyingKey>,
}

pub struct Package<'a> {
    data: &'a [u8],
    pub entries: Vec<Entry>,
    pub signer: Option<[u8; 8]>,
    obf: bool,
}

fn u64_at(d: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(d[o..o + 8].try_into().unwrap())
}

impl<'a> Package<'a> {
    /// Checks the header, signature, index and every entry's bounds. Does not hash entry data.
    pub fn open(data: &'a [u8], policy: &Policy) -> Result<Self, Error> {
        if data.len() < HEADER || &data[0..8] != MAGIC {
            return Err(Error::Format("başlık"));
        }
        if u32::from_le_bytes(data[8..12].try_into().unwrap()) != 2 {
            return Err(Error::Format("sürüm"));
        }
        let flags = u32::from_le_bytes(data[12..16].try_into().unwrap());
        if flags & !3 != 0 {
            return Err(Error::Format("bilinmeyen bayrak"));
        }
        let signed = flags & 2 != 0;
        let (idx_off, idx_len) = (u64_at(data, 16), u64_at(data, 24));
        let body_end = if signed {
            if data.len() < HEADER + FOOTER || &data[data.len() - 8..] != SIG_MAGIC {
                return Err(Error::Format("imza sonu"));
            }
            data.len() - FOOTER
        } else {
            data.len()
        };
        if idx_len > MAX_INDEX || idx_off < HEADER as u64 || idx_off.checked_add(idx_len) != Some(body_end as u64) {
            return Err(Error::Format("dizin sınırları"));
        }
        let idx = &data[idx_off as usize..body_end];
        let signer = if signed {
            let f = &data[body_end..];
            let pk = VerifyingKey::from_bytes(f[8..40].try_into().unwrap()).map_err(|_| Error::BadSignature)?;
            if f[0..8] != key_id(&pk) {
                return Err(Error::BadSignature);
            }
            if !policy.trusted.iter().any(|k| k == &pk) {
                return Err(Error::UntrustedKey);
            }
            let sig = Signature::from_bytes(f[40..104].try_into().unwrap());
            pk.verify_strict(&signed_message(&data[..HEADER], idx), &sig).map_err(|_| Error::BadSignature)?;
            Some(key_id(&pk))
        } else {
            if policy.require_signature {
                return Err(Error::Unsigned);
            }
            None
        };
        let entries: Vec<Entry> = serde_json::from_slice(idx).map_err(|_| Error::Format("dizin JSON"))?;
        if entries.len() > MAX_ENTRIES {
            return Err(Error::Format("çok fazla kayıt"));
        }
        let mut seen = HashSet::new();
        let mut ranges = Vec::with_capacity(entries.len());
        for e in &entries {
            check_path(&e.path)?;
            if !seen.insert(e.path.to_lowercase()) {
                return Err(Error::Path(format!("yinelenen (büyük/küçük harf duyarsız): {}", e.path)));
            }
            let end = e.off.checked_add(e.stored).ok_or(Error::Format("taşma"))?;
            if e.off < HEADER as u64 || end > idx_off {
                return Err(Error::Format("kayıt sınırları"));
            }
            if e.hash.len() != 64 || !e.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::Format("özet"));
            }
            if e.raw > MAX_ENTRY_RAW {
                return Err(Error::Bomb(format!("{}: {} bayt", e.path, e.raw)));
            }
            match e.comp.as_str() {
                "none" if e.raw == e.stored => {}
                "none" => return Err(Error::Format("ham boyut uyuşmuyor")),
                "zstd" if e.raw <= e.stored.max(1) * MAX_RATIO => {}
                "zstd" => return Err(Error::Bomb(format!("{}: oran {}", e.path, e.raw / e.stored.max(1)))),
                _ => return Err(Error::Format("sıkıştırma türü")),
            }
            ranges.push((e.off, end));
        }
        ranges.sort_unstable();
        if ranges.windows(2).any(|w| w[1].0 < w[0].1) {
            return Err(Error::Format("üst üste binen kayıtlar"));
        }
        Ok(Package { data, entries, signer, obf: flags & 1 != 0 })
    }

    /// Verifies the entry hash, then de-obfuscates and decompresses into exactly `raw` bytes.
    pub fn read(&self, path: &str, obf_key: Option<&[u8; 32]>) -> Result<Vec<u8>, Error> {
        let e = self.entries.iter().find(|e| e.path == path).ok_or(Error::Missing)?;
        let stored = &self.data[e.off as usize..(e.off + e.stored) as usize];
        if blake3::hash(stored).to_hex().as_str() != e.hash {
            return Err(Error::Hash(e.path.clone()));
        }
        let mut buf = stored.to_vec();
        if self.obf {
            let k = obf_key.ok_or(Error::Format("karıştırma anahtarı yok"))?;
            obf_apply(k, &e.path, &mut buf);
        }
        if e.comp == "zstd" {
            let out = zstd::bulk::decompress(&buf, e.raw as usize).map_err(|_| Error::Bomb(format!("{}: açılamadı/fazla", e.path)))?;
            if out.len() as u64 != e.raw {
                return Err(Error::Format("açılan boyut uyuşmuyor"));
            }
            Ok(out)
        } else {
            Ok(buf)
        }
    }

    /// Re-hashes every entry (install-time / "verify package" button).
    pub fn verify_all(&self) -> Result<(), Error> {
        for e in &self.entries {
            let stored = &self.data[e.off as usize..(e.off + e.stored) as usize];
            if blake3::hash(stored).to_hex().as_str() != e.hash {
                return Err(Error::Hash(e.path.clone()));
            }
        }
        Ok(())
    }
}

/// Deterministic key for tests/benchmarks (a real author key comes from the OS keychain).
pub fn test_key(seed: &str) -> SigningKey {
    SigningKey::from_bytes(blake3::hash(seed.as_bytes()).as_bytes())
}

/// Fresh author signing key from the OS CSPRNG.
///
/// ed25519-dalek 3 exposes `SigningKey::generate` over a `rand_core::CryptoRng`
/// (rand_core 0.10); `getrandom::SysRng` is fallible (`TryRng` with
/// `Error = getrandom::Error`), so `UnwrapErr` lifts it to the infallible
/// `CryptoRng` bound. Like dalek's own docs example, this panics if the OS
/// RNG fails; key generation runs once on the author side, never on a
/// verification path.
pub fn generate_key() -> SigningKey {
    use getrandom::rand_core::UnwrapErr;
    let mut csprng = UnwrapErr(getrandom::SysRng);
    SigningKey::generate(&mut csprng)
}

//! K34: verify an AndroidKeyStore Ed25519 signature (spikes/keystore/results/honor.json) with ed25519-dalek.
use ed25519_dalek::{Signature, VerifyingKey};
fn unhex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
fn field<'a>(j: &'a str, k: &str, from: usize) -> &'a str {
    let p = j[from..].find(&format!("\"{k}\"")).unwrap() + from;
    let s = j[p..].find(':').unwrap() + p; let a = j[s..].find('"').unwrap() + s + 1;
    &j[a..a + j[a..].find('"').unwrap()]
}
fn main() {
    let j = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let d = j.find("\"direct\"").unwrap();
    let data = unhex(field(&j, "data_hex", 0));
    assert!(data.iter().enumerate().all(|(i, b)| *b as usize == i % 251) && data.len() == 1024);
    let pk: [u8; 32] = unhex(field(&j, "public_key_hex", d)).try_into().unwrap();
    let sig: [u8; 64] = unhex(field(&j, "signature_hex", d)).try_into().unwrap();
    let vk = VerifyingKey::from_bytes(&pk).unwrap();
    let ok = vk.verify_strict(&data, &Signature::from_bytes(&sig)).is_ok();
    let mut bad = data.clone(); bad[0] ^= 1;
    let rej = vk.verify_strict(&bad, &Signature::from_bytes(&sig)).is_err();
    println!("KS_VERIFY {{\"verify_strict\":{ok},\"tampered_rejected\":{rej}}}");
    assert!(ok && rej);
}

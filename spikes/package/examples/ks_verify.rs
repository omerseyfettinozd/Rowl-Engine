//! K34: verify an AndroidKeyStore Ed25519 signature (spikes/keystore/results/honor.json) with ed25519-dalek.
use ed25519_dalek::{Signature, VerifyingKey};
fn unhex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
fn main() {
    let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    let s = |v: &serde_json::Value| unhex(v.as_str().expect("missing hex field"));
    let d = &j["direct"];
    assert_eq!(d["public_key_is_ed25519"], true, "direct key is not Ed25519");
    let data = s(&j["data_hex"]);
    assert!(data.len() == 1024 && data.iter().enumerate().all(|(i, b)| *b as usize == i % 251));
    let pk: [u8; 32] = s(&d["public_key_hex"]).try_into().unwrap();
    let sig = Signature::from_bytes(&s(&d["signature_hex"]).try_into().unwrap());
    let vk = VerifyingKey::from_bytes(&pk).unwrap();
    let ok = vk.verify_strict(&data, &sig).is_ok();
    let mut bad = data.clone(); bad[0] ^= 1;
    let rej = vk.verify_strict(&bad, &sig).is_err();
    println!("KS_VERIFY {{\"verify_strict\":{ok},\"tampered_rejected\":{rej}}}");
    assert!(ok && rej);
}

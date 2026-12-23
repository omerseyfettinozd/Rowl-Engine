//! A frame that unpacks to far more than it claims. Alone in its process, to watch the memory.
#![deny(unsafe_code)]

mod common;

use std::io;

use common::{p, pack, packed};
use rowl_vfs::PackageError;

/// The highest resident size of this process so far.
fn peak_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

#[test]
fn a_bomb_is_refused_with_little_memory() {
    // A valid entry of 1 MiB whose stored frame is then swapped for one of 100 MiB. A smaller
    // claim would not get this far: the frame would be too long for it.
    let claimed = vec![0; 1 << 20];
    let honest = packed(&claimed);
    let bomb = zstd::stream::encode_all(io::Read::take(io::repeat(0), 100 << 20), 3).unwrap();
    // The writer refuses to sign it, so sign around it by hand.
    let template = pack(&[("a", honest)]);
    let bytes = forge(&template, &bomb, &claimed);
    let package = common::open(bytes).unwrap();

    let before = peak_kib();
    let result = package.read(&p("a"), 1 << 30);
    assert!(matches!(result, Err(PackageError::Corrupt("zstd frame"))));
    if let (Some(before), Some(after)) = (before, peak_kib()) {
        assert!(after - before < 32 << 10, "grew by {} KiB", after - before);
    }
}

fn forge(template: &[u8], stored: &[u8], content: &[u8]) -> Vec<u8> {
    use ed25519_dalek::Signer;
    let mut index = 1u32.to_le_bytes().to_vec();
    index.extend(1u16.to_le_bytes());
    index.push(b'a');
    index.push(1);
    index.extend((stored.len() as u64).to_le_bytes());
    index.extend((content.len() as u64).to_le_bytes());
    index.extend(blake3::hash(content).as_bytes());

    let mut out = template[..12].to_vec();
    out.extend((156 + stored.len() as u64).to_le_bytes());
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(blake3::hash(&index).as_bytes());
    out.extend(common::key().verifying_key().as_bytes());
    let message = [b"rowl-pkg-v2".as_slice(), &out].concat();
    out.extend(common::key().sign(&message).to_bytes());
    out.extend(stored);
    out.extend(index);
    out
}

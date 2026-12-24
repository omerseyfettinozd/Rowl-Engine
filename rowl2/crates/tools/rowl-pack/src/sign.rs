//! Signs an APK as Android wants it (APK Signature Scheme v2, Android 7 and newer), and a bundle as
//! Google Play wants it (the signed JAR files of Java).

use std::io::{self, Read, Seek, SeekFrom, Write};

use p256::ecdsa::signature::Signer;
use p256::ecdsa::{DerSignature, SigningKey};
use rsa::PrivateKey;
use rsa::traits::PublicKeyParts;
use sha2::{Digest, Sha256};

const CHUNK: u64 = 1 << 20;
const V2: u32 = 0x7109_871a;
/// ECDSA with SHA-256.
const HOW: u32 = 0x0201;
const END: [u8; 4] = [0x50, 0x4b, 5, 6];

fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let content = parts.concat();
    let mut out = vec![tag];
    let length = content.len().to_be_bytes();
    let length = &length[length.iter().take_while(|byte| **byte == 0).count()..];
    match *length {
        [] => out.push(0),
        [short] if short < 0x80 => out.push(short),
        _ => {
            out.push(0x80 | length.len() as u8);
            out.extend(length);
        }
    }
    out.extend(content);
    out
}

const SEQUENCE: u8 = 0x30;
const BITS: u8 = 0x03;

fn public(key: &SigningKey) -> Vec<u8> {
    // id-ecPublicKey, prime256v1
    let kind = der(6, &[&[0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1]]);
    let curve = der(6, &[&[0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7]]);
    let point = key.verifying_key().to_sec1_point(false);
    let bits = der(BITS, &[&[0], point.as_bytes()]);
    der(SEQUENCE, &[&der(SEQUENCE, &[&kind, &curve]), &bits])
}

fn sign(key: &SigningKey, data: &[u8]) -> Vec<u8> {
    let signature: DerSignature = key.sign(data);
    signature.as_bytes().to_vec()
}

/// A certificate that says only that this key is that of the author. It is always the same one for
/// the same key: Android compares it when a game is updated.
fn certificate(key: &SigningKey) -> Vec<u8> {
    // ecdsa-with-SHA256
    let how = der(6, &[&[0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2]]);
    let how = der(SEQUENCE, &[&how]);
    let (told, _) = told(&public(key), &how);
    let signature = der(BITS, &[&[0], &sign(key, &told)]);
    der(SEQUENCE, &[&told, &how, &signature])
}

/// What a certificate says, and by whom and with which number of theirs it is.
fn told(public: &[u8], how: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let common_name = der(6, &[&[0x55, 4, 3]]);
    let who = der(
        SEQUENCE,
        &[&common_name, &der(0x0c, &[b"Rowl game author"])],
    );
    let who = der(SEQUENCE, &[&der(0x31, &[&who])]);
    let from = der(0x17, &[b"200101000000Z"]);
    let until = der(0x18, &[b"21000101000000Z"]);
    let valid = der(SEQUENCE, &[&from, &until]);
    let version = der(0xa0, &[&der(2, &[&[2]])]);
    // A number of its own; the first byte keeps it positive.
    let mut serial = Sha256::digest(public)[..9].to_vec();
    serial[0] = 1;
    let serial = der(2, &[&serial]);
    let told = der(
        SEQUENCE,
        &[&version, &serial, how, &who, &valid, &who, public],
    );
    (told, [who, serial].concat())
}

/// `rsaEncryption` or, with 11, `sha256WithRSAEncryption`.
fn rsa(kind: u8) -> Vec<u8> {
    let kind = der(6, &[&[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, kind]]);
    der(SEQUENCE, &[&kind, &der(5, &[])])
}

/// A number that is not negative.
fn whole(bytes: &[u8]) -> Vec<u8> {
    // As short as it can be, and the first bit says whether it is negative.
    let start = bytes.iter().take_while(|byte| **byte == 0).count();
    let bytes = bytes.get(start..).unwrap_or_default();
    let sign: &[u8] = match bytes.first() {
        Some(first) if first >> 7 == 0 => &[],
        _ => &[0],
    };
    der(2, &[sign, bytes])
}

fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let all = (0..3).fold(0, |all, at| {
            (all << 8) | usize::from(part.get(at).copied().unwrap_or(0))
        });
        for at in 0..4 {
            let sign = SIGNS[(all >> (18 - 6 * at)) & 63];
            out.push(if at > part.len() { '=' } else { sign.into() });
        }
    }
    out
}

/// What a list says of a file.
fn listed(name: &str, digest: &[u8]) -> String {
    let (mut out, mut length) = (String::new(), 0);
    for sign in "Name: ".chars().chain(name.chars()) {
        // No line has more than 72 bytes; one that begins with a space goes on with the last.
        if length + sign.len_utf8() > 70 {
            out.push_str("\r\n ");
            length = 1;
        }
        out.push(sign);
        length += sign.len_utf8();
    }
    let digest = base64(digest);
    out + &format!("\r\nSHA-256-Digest: {digest}\r\n\r\n")
}

/// The files that sign these ones, given by their names and digests, inside of one zip file.
pub(crate) fn sign_files(
    files: &[(&str, [u8; 32])],
    key: &PrivateKey,
) -> rsa::Result<[(&'static str, Vec<u8>); 3]> {
    let mut list = String::from("Manifest-Version: 1.0\r\n\r\n");
    let mut parts = String::new();
    for (name, digest) in files {
        let part = listed(name, digest);
        // Java takes a file for signed only if its part of the list is named here, too.
        parts.push_str(&listed(name, &Sha256::digest(&part)));
        list.push_str(&part);
    }
    let digest = base64(&Sha256::digest(&list));
    let about =
        format!("Signature-Version: 1.0\r\nSHA-256-Digest-Manifest: {digest}\r\n\r\n{parts}");

    let numbers = der(SEQUENCE, &[&whole(&key.n_bytes()), &whole(&key.e_bytes())]);
    let public = der(SEQUENCE, &[&rsa(1), &der(BITS, &[&[0], &numbers])]);
    let (told, who) = told(&public, &rsa(11));
    let signature = key.pkcs1v15_sign::<Sha256>(&told)?;
    let signature = der(BITS, &[&[0], &signature]);
    let certificate = der(SEQUENCE, &[&told, &rsa(11), &signature]);

    // PKCS #7: signed data, whose data lies elsewhere.
    let kind = |kind: u8| der(6, &[&[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 7, kind]]);
    let sha = der(6, &[&[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 1]]);
    let sha = der(SEQUENCE, &[&sha, &der(5, &[])]);
    let version = der(2, &[&[1]]);
    let signature = der(4, &[&key.pkcs1v15_sign::<Sha256>(about.as_bytes())?]);
    let who = der(SEQUENCE, &[&who]);
    let signer = der(SEQUENCE, &[&version, &who, &sha, &rsa(1), &signature]);
    let data = der(SEQUENCE, &[&kind(1)]);
    let all = der(
        SEQUENCE,
        &[
            &version,
            &der(0x31, &[&sha]),
            &data,
            &der(0xa0, &[&certificate]),
            &der(0x31, &[&signer]),
        ],
    );
    let block = der(SEQUENCE, &[&kind(2), &der(0xa0, &[&all])]);
    Ok([
        ("META-INF/MANIFEST.MF", list.into_bytes()),
        ("META-INF/ROWL.SF", about.into_bytes()),
        ("META-INF/ROWL.RSA", block),
    ])
}

fn sized(parts: &[&[u8]]) -> Vec<u8> {
    let length: usize = parts.iter().map(|part| part.len()).sum();
    let mut out = (length as u32).to_le_bytes().to_vec();
    out.extend(parts.concat());
    out
}

fn wrong(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

fn number(bytes: &[u8]) -> u64 {
    let bytes = bytes.iter().rev();
    bytes.fold(0, |all, byte| (all << 8) | u64::from(*byte))
}

struct Digests(Vec<u8>, u32);

impl Digests {
    fn add(&mut self, mut from: impl Read, mut left: u64) -> io::Result<()> {
        let mut chunk = Vec::new();
        while left > 0 {
            let size = left.min(CHUNK);
            chunk.clear();
            from.by_ref().take(size).read_to_end(&mut chunk)?;
            if chunk.len() as u64 != size {
                return Err(wrong("the file is shorter than it says"));
            }
            let mut one = Sha256::new();
            one.update([0xa5]);
            one.update((size as u32).to_le_bytes());
            one.update(&chunk);
            self.0.extend(one.finalize());
            (self.1, left) = (self.1 + 1, left - size);
        }
        Ok(())
    }
}

/// Puts the signature into an APK that has none.
pub fn sign_apk(apk: &mut (impl Read + Write + Seek), key: &SigningKey) -> io::Result<()> {
    // The end of a zip file says where the list of its files is. Ours have no comment after that.
    let size = apk.seek(SeekFrom::End(0))?;
    let end_at = size.checked_sub(22).ok_or_else(|| wrong("no zip file"))?;
    apk.seek(SeekFrom::Start(end_at))?;
    let mut end = [0; 22];
    apk.read_exact(&mut end)?;
    let (list_size, list_at) = (number(&end[12..16]), number(&end[16..20]));
    if end[..4] != END || list_at + list_size != end_at {
        return Err(wrong("no zip file that Android can read"));
    }
    let mut list = vec![0; list_size as usize];
    apk.seek(SeekFrom::Start(list_at))?;
    apk.read_exact(&mut list)?;

    let mut digests = Digests(Vec::new(), 0);
    apk.seek(SeekFrom::Start(0))?;
    digests.add(&mut *apk, list_at)?;
    digests.add(&list[..], list_size)?;
    // The place of the list counts as if there were no signature.
    digests.add(&end[..], 22)?;
    let mut all = Sha256::new();
    all.update([0x5a]);
    all.update(digests.1.to_le_bytes());
    all.update(&digests.0);
    let digest = all.finalize();

    let how = HOW.to_le_bytes();
    let digest = sized(&[&sized(&[&how, &sized(&[digest.as_slice()])])]);
    let certificates = sized(&[&sized(&[&certificate(key)])]);
    let signed = [digest, certificates, sized(&[])].concat();
    let signature = sized(&[&sized(&[&how, &sized(&[&sign(key, &signed)])])]);
    let signer = sized(&[&sized(&[&signed]), &signature, &sized(&[&public(key)])]);
    let block = sized(&[&signer]);

    let mut pairs = (block.len() as u64 + 4).to_le_bytes().to_vec();
    pairs.extend(V2.to_le_bytes());
    pairs.extend(&block);
    let length = (pairs.len() as u64 + 24).to_le_bytes();
    let list_now = list_at + pairs.len() as u64 + 32;
    let list_now = u32::try_from(list_now).map_err(|_| wrong("the game is too large"))?;
    end[16..20].copy_from_slice(&list_now.to_le_bytes());
    apk.seek(SeekFrom::Start(list_at))?;
    for part in [
        &length[..],
        &pairs,
        &length,
        b"APK Sig Block 42",
        &list,
        &end,
    ] {
        apk.write_all(part)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::whole;

    #[test]
    fn a_number_is_as_short_as_it_can_be() {
        assert_eq!(whole(&[1, 0, 1]), [2, 3, 1, 0, 1]);
        assert_eq!(whole(&[0, 0, 5]), [2, 1, 5]);
        assert_eq!(whole(&[0x80]), [2, 2, 0, 0x80]);
        assert_eq!(whole(&[0]), [2, 1, 0]);
    }
}

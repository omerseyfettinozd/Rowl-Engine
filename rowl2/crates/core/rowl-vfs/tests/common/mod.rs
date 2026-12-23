// Each test binary uses its own part of these.
#![allow(dead_code)]

use std::collections::BTreeMap;

use rowl_platform::RelPath;
use rowl_vfs::{Content, Package, PackageError, SigningKey, Trust, write_package};

pub fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

pub fn p(path: &str) -> RelPath {
    RelPath::new(path).unwrap()
}

pub fn raw(data: &[u8]) -> Content {
    Content {
        data: data.to_vec(),
        zstd: None,
    }
}

pub fn packed(data: &[u8]) -> Content {
    Content {
        data: data.to_vec(),
        zstd: Some(zstd::bulk::compress(data, 3).unwrap()),
    }
}

pub fn pack(entries: &[(&str, Content)]) -> Vec<u8> {
    let map: BTreeMap<RelPath, Content> = entries
        .iter()
        .map(|(path, content)| (p(path), content.clone()))
        .collect();
    let mut out = Vec::new();
    write_package(&mut out, &key(), map.keys().cloned().collect(), |path| {
        Ok(map[path].clone())
    })
    .unwrap();
    out
}

pub fn open(bytes: Vec<u8>) -> Result<Package, PackageError> {
    Package::open(bytes, &Trust::Keys(vec![key().verifying_key()]))
}

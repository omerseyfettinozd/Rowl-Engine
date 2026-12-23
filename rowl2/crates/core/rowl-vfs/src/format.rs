//! The layout of a version 2 package, shared by the reader and the writer.

pub(crate) const MAGIC: [u8; 7] = *b"ROWLPKG";
pub(crate) const VERSION: u8 = 2;
/// magic 8, flags 4, index offset 8, index length 8, index hash 32, signer 32, signature 64
pub(crate) const HEADER_LEN: usize = 156;
/// The part of the header that the signature covers.
pub(crate) const SIGNED_LEN: usize = HEADER_LEN - 64;
const DOMAIN: &[u8] = b"rowl-pkg-v2";
pub(crate) const MAX_INDEX: u64 = 64 << 20;
/// Largest zstd window a frame may ask for; levels up to 19 stay within it.
pub(crate) const MAX_WINDOW: u64 = 8 << 20;
/// Largest zstd frame worth storing for `len` bytes of content.
///
/// A frame may hold any number of empty blocks; without a limit a tiny entry could take minutes.
pub(crate) fn max_frame(len: u64) -> u64 {
    len.saturating_add(len / 256).saturating_add(1024)
}
pub(crate) const RAW: u8 = 0;
pub(crate) const ZSTD: u8 = 1;
/// Index bytes of an entry besides its path: length, method, two sizes, hash.
pub(crate) const ENTRY_FIXED: usize = 2 + 1 + 8 + 8 + 32;

pub(crate) fn signed_message(header: &[u8; SIGNED_LEN]) -> Vec<u8> {
    [DOMAIN, header].concat()
}

/// Whether one of two different paths needs the other to be a directory.
///
/// `previous` is the stack of earlier paths that are text prefixes of the latest one. Paths must
/// come in ascending byte order; then only the top of the stack has to be compared.
pub(crate) fn nests<'a>(previous: &mut Vec<&'a str>, path: &'a str) -> Option<&'a str> {
    while previous.last().is_some_and(|top| !path.starts_with(top)) {
        previous.pop();
    }
    if let Some(&top) = previous.last()
        && path.as_bytes().get(top.len()) == Some(&b'/')
    {
        return Some(top);
    }
    previous.push(path);
    None
}

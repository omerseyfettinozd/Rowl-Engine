//! The package format: round trips, hostile input and the writer.
#![deny(unsafe_code)]

mod common;

use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::{key, open, p, pack, packed, raw};
use ed25519_dalek::Signer;
use rowl_platform::{DirStorage, RandomRead, Storage};
use rowl_util::Coded;
use rowl_vfs::{Content, Package, PackageError as E, SigningKey, Trust, WriteError, write_package};

const HEADER: usize = 156;

fn text() -> Vec<u8> {
    "the quick brown fox jumps over the lazy dog. "
        .repeat(40)
        .into_bytes()
}

/// Opens and reads everything; the first failure wins.
fn read_all(bytes: Vec<u8>) -> Result<Vec<(String, Vec<u8>)>, E> {
    let package = open(bytes)?;
    package
        .entries()
        .iter()
        .map(|entry| {
            let data = package.read(entry.path(), 1 << 20)?;
            Ok((entry.path().to_string(), data))
        })
        .collect()
}

#[test]
fn round_trip() {
    let big: Vec<u8> = (0..3_000_000u32)
        .flat_map(|i| (i / 7).to_le_bytes())
        .collect();
    let entries = [
        ("a.txt", raw(b"hello")),
        ("big.bin", packed(&big)),
        ("dir/empty", raw(b"")),
        ("dir/empty.z", packed(b"")),
        ("dir/text", packed(&text())),
        ("sahne/çayır 雨.png", raw(b"\0\xff")),
    ];
    let package = open(pack(&entries)).unwrap();
    assert_eq!(package.signer(), &key().verifying_key());
    assert_eq!(package.entries().len(), entries.len());
    for (info, (path, content)) in package.entries().iter().zip(&entries) {
        assert_eq!(info.path().as_str(), *path);
        assert_eq!(info.len(), content.data.len() as u64);
        assert_eq!(info.is_empty(), content.data.is_empty());
        assert_eq!(info.is_compressed(), content.zstd.is_some());
        let stored = content.zstd.as_ref().unwrap_or(&content.data);
        assert_eq!(info.stored_len(), stored.len() as u64);
        assert_eq!(package.read(&p(path), info.len()).unwrap(), content.data);
    }
    assert!(package.entry(&p("dir")).is_none());
    assert!(matches!(package.read(&p("nope"), 10), Err(E::NotFound(path)) if path == p("nope")));
    assert!(matches!(
        package.read(&p("a.txt"), 4),
        Err(E::TooLarge { len: 5, max: 4 })
    ));
    assert!(format!("{package:?}").contains("entries: 6"));

    let empty = pack(&[]);
    assert_eq!(empty.len(), HEADER + 4);
    assert!(open(empty).unwrap().entries().is_empty());
}

#[test]
fn frames_of_other_shapes_are_read() {
    let data = text();
    // No content size in the header, and a content checksum after the last block.
    let mut encoder = zstd::stream::Encoder::new(Vec::new(), 19).unwrap();
    encoder.include_checksum(true).unwrap();
    encoder.write_all(&data).unwrap();
    let frame = encoder.finish().unwrap();
    let content = Content {
        data: data.clone(),
        zstd: Some(frame),
    };
    assert_eq!(read_all(pack(&[("f", content)])).unwrap()[0].1, data);
}

#[test]
fn same_input_same_bytes() {
    let entries = [("b", packed(&text())), ("a", raw(b"1")), ("c/d", raw(b"2"))];
    let first = pack(&entries);
    assert_eq!(first, pack(&entries));
    // The order the paths are given in does not matter either.
    let mut out = Vec::new();
    write_package(&mut out, &key(), vec![p("c/d"), p("a"), p("b")], |path| {
        Ok(entries.iter().find(|e| p(e.0) == *path).unwrap().1.clone())
    })
    .unwrap();
    assert_eq!(out, first);
}

#[test]
fn trust_is_checked() {
    let bytes = pack(&[("a", raw(b"x"))]);
    let other = SigningKey::from_bytes(&[9; 32]).verifying_key();
    let mine = key().verifying_key();
    for keys in [vec![], vec![other]] {
        let error = Package::open(bytes.clone(), &Trust::Keys(keys)).unwrap_err();
        assert!(matches!(error, E::Untrusted(k) if k == mine.to_bytes()));
        assert!(
            error.to_string().ends_with(
                &mine
                    .to_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            )
        );
    }
    Package::open(bytes.clone(), &Trust::Keys(vec![other, mine])).unwrap();
    let any = Package::open(bytes.clone(), &Trust::AnySigner).unwrap();
    assert_eq!(any.signer(), &mine);

    let mut bad = bytes;
    bad[HEADER - 1] ^= 1;
    assert!(matches!(
        Package::open(bad, &Trust::AnySigner),
        Err(E::BadSignature)
    ));
}

#[test]
fn magic_version_and_flags() {
    let bytes = pack(&[]);
    let with = |at: usize, value: u8| {
        let mut bytes = bytes.clone();
        bytes[at] = value;
        open(bytes).unwrap_err()
    };
    assert!(matches!(with(0, b'X'), E::NotAPackage));
    assert!(matches!(with(7, 1), E::NotAPackage));
    assert!(matches!(with(7, 3), E::Newer));
    assert!(matches!(with(8, 1), E::Newer));
    assert!(matches!(with(11, 0x80), E::Newer));
    assert!(matches!(open(vec![]), Err(E::NotAPackage)));
    assert!(matches!(open(b"ROWLPKG".to_vec()), Err(E::NotAPackage)));
    assert!(matches!(open(b"ROWLPKG\x02".to_vec()), Err(E::Corrupt(_))));
    assert!(matches!(open(b"ROWLPKG\x03".to_vec()), Err(E::Newer)));
}

#[test]
fn every_flip_of_a_raw_package_is_refused() {
    let bytes = pack(&[("a", raw(b"hello")), ("b/c", raw(b"world!"))]);
    for at in 0..bytes.len() {
        for bit in [0x01, 0x80, 0xff] {
            let mut bad = bytes.clone();
            bad[at] ^= bit;
            assert!(read_all(bad).is_err(), "byte {at} ^ {bit:#x}");
        }
    }
}

/// Stored zstd bytes are not hashed: some header bits change nothing the decoder yields.
#[test]
fn no_flip_of_a_compressed_package_changes_content() {
    let bytes = pack(&[("a", packed(&text())), ("b", packed(b"abc"))]);
    let good = read_all(bytes.clone()).unwrap();
    for at in 0..bytes.len() {
        for bit in [0x01, 0x10, 0x80, 0xff] {
            let mut bad = bytes.clone();
            bad[at] ^= bit;
            if let Ok(read) = read_all(bad) {
                assert_eq!(read, good, "byte {at} ^ {bit:#x}");
            }
        }
    }
}

#[test]
fn cut_and_extended_files_are_refused() {
    let bytes = pack(&[("a", raw(b"hello")), ("b", packed(&text()))]);
    for len in 0..bytes.len() {
        assert!(open(bytes[..len].to_vec()).is_err(), "length {len}");
    }
    let mut longer = bytes;
    longer.push(0);
    assert!(matches!(
        open(longer),
        Err(E::Corrupt("file length does not match"))
    ));
}

/// A correctly signed package around any data and index.
struct Forge {
    data: Vec<u8>,
    index: Vec<u8>,
    index_offset: Option<u64>,
    index_len: Option<u64>,
    hash: Option<[u8; 32]>,
}

impl Forge {
    fn new(data: &[u8], index: Vec<u8>) -> Self {
        Self {
            data: data.to_vec(),
            index,
            index_offset: None,
            index_len: None,
            hash: None,
        }
    }

    fn build(&self) -> Vec<u8> {
        let mut out = b"ROWLPKG\x02\0\0\0\0".to_vec();
        let offset = self
            .index_offset
            .unwrap_or((HEADER + self.data.len()) as u64);
        out.extend(offset.to_le_bytes());
        out.extend(
            self.index_len
                .unwrap_or(self.index.len() as u64)
                .to_le_bytes(),
        );
        out.extend(self.hash.unwrap_or(*blake3::hash(&self.index).as_bytes()));
        out.extend(key().verifying_key().as_bytes());
        let message = [b"rowl-pkg-v2".as_slice(), &out].concat();
        out.extend(key().sign(&message).to_bytes());
        assert_eq!(out.len(), HEADER);
        out.extend(&self.data);
        out.extend(&self.index);
        out
    }
}

/// An index entry: path, method, stored length, length, content.
type Line<'a> = (&'a [u8], u8, u64, u64, &'a [u8]);

fn index(count: u32, lines: &[Line]) -> Vec<u8> {
    let mut out = count.to_le_bytes().to_vec();
    for (path, method, stored, len, content) in lines {
        out.extend((path.len() as u16).to_le_bytes());
        out.extend(*path);
        out.push(*method);
        out.extend(stored.to_le_bytes());
        out.extend(len.to_le_bytes());
        out.extend(blake3::hash(content).as_bytes());
    }
    out
}

fn line<'a>(path: &'a str, content: &'a [u8]) -> Line<'a> {
    let len = content.len() as u64;
    (path.as_bytes(), 0, len, len, content)
}

#[track_caller]
fn corrupt(bytes: Vec<u8>, what: &str) {
    match open(bytes) {
        Err(E::Corrupt(found)) => assert_eq!(found, what),
        other => panic!("expected {what}, got {other:?}"),
    }
}

#[test]
fn forged_baseline_is_accepted() {
    let forged = Forge::new(b"xy", index(2, &[line("a", b"x"), line("b", b"y")])).build();
    assert_eq!(forged, pack(&[("a", raw(b"x")), ("b", raw(b"y"))]));
}

#[test]
fn hostile_indexes_are_refused() {
    let two = |a, b| Forge::new(b"xy", index(2, &[line(a, b"x"), line(b, b"y")])).build();
    corrupt(two("b", "a"), "paths are not in order");
    corrupt(two("a", "a"), "paths are not in order");
    corrupt(two("a", "a/b"), "an entry is inside another");
    for bad in ["../x", "/x", "x/", "a//b", "a\\b", "con", ".."] {
        let one = Forge::new(b"x", index(1, &[line(bad, b"x")])).build();
        corrupt(one, "bad path");
    }
    let empty = Forge::new(b"x", index(1, &[line("", b"x")])).build();
    corrupt(empty, "index is cut off");
    let padded = index(2, &[line("", b""), line(&"p".repeat(99), b"")]);
    corrupt(Forge::new(b"", padded).build(), "paths are not in order");
    // Other names sort between a file and what would be inside it.
    let apart = index(
        4,
        &[
            line("a", b""),
            line("a b", b""),
            line("a.b", b""),
            line("a/b", b""),
        ],
    );
    corrupt(Forge::new(b"", apart).build(), "an entry is inside another");
    let near = index(3, &[line("a", b""), line("a.b", b""), line("ab/c", b"")]);
    open(Forge::new(b"", near).build()).unwrap();

    let text = index(1, &[(b"\xff", 0, 0, 0, b"")]);
    corrupt(Forge::new(b"", text).build(), "path is not text");
    let method = index(1, &[(b"a", 2, 0, 0, b"")]);
    corrupt(Forge::new(b"", method).build(), "unknown method");
    let lengths = index(1, &[(b"a", 0, 1, 2, b"xx")]);
    corrupt(Forge::new(b"x", lengths).build(), "raw lengths differ");

    for huge in [2, u64::MAX, u64::MAX - HEADER as u64] {
        let one = index(1, &[(b"a", 1, huge, 1, b"x")]);
        corrupt(Forge::new(b"x", one).build(), "entry reaches past the data");
    }
    let wrap = index(2, &[line("a", b"x"), (b"b", 1, u64::MAX, 1, b"y")]);
    corrupt(
        Forge::new(b"xy", wrap).build(),
        "entry reaches past the data",
    );
    corrupt(
        Forge::new(b"xy", index(1, &[line("a", b"x")])).build(),
        "unused data",
    );

    for count in [2, u32::MAX] {
        let one = Forge::new(b"x", index(count, &[line("a", b"x")])).build();
        corrupt(one, "index is cut off");
    }
    corrupt(
        Forge::new(b"x", index(0, &[line("a", b"x")])).build(),
        "bytes left in the index",
    );
    corrupt(Forge::new(b"", vec![0, 0, 0]).build(), "index is cut off");
    let mut long = index(1, &[line("a", b"")]);
    long[4] = 200;
    corrupt(Forge::new(b"", long).build(), "index is cut off");
    // Cut anywhere inside the second entry, which the count check cannot see.
    let full = index(
        2,
        &[
            line("a-rather-long-name-to-pad-the-first-entry-well", b""),
            line("b", b""),
        ],
    );
    let second = full.len() - (1 + 51);
    for len in second..full.len() {
        let cut = Forge::new(b"", full[..len].to_vec()).build();
        assert!(matches!(open(cut), Err(E::Corrupt(_))), "length {len}");
    }
}

#[test]
fn hostile_headers_are_refused() {
    let base = || Forge::new(b"x", index(1, &[line("a", b"x")]));
    let mut forged = base();
    forged.hash = Some([0; 32]);
    corrupt(forged.build(), "index hash");
    for offset in [0, HEADER as u64 - 1, HEADER as u64, u64::MAX] {
        let mut forged = base();
        forged.index_offset = Some(offset);
        corrupt(forged.build(), "file length does not match");
    }
    // An index that overlaps the header but ends where the file ends.
    let mut forged = base();
    let total = forged.build().len() as u64;
    forged.index_offset = Some(100);
    forged.index_len = Some(total - 100);
    corrupt(forged.build(), "file length does not match");
    for len in [(64 << 20) + 1, u64::MAX] {
        let mut forged = base();
        forged.index_len = Some(len);
        corrupt(forged.build(), "index is too large");
    }
    let mut forged = base();
    forged.index_len = Some(64 << 20);
    corrupt(forged.build(), "file length does not match");
}

#[test]
fn wrong_content_is_refused() {
    let forged = Forge::new(b"x", index(1, &[(b"a", 0, 1, 1, b"y")])).build();
    let package = open(forged).unwrap();
    assert!(matches!(
        package.read(&p("a"), 1),
        Err(E::Corrupt("content hash"))
    ));
}

/// A signed package with one zstd entry that claims to hold `content`.
fn framed(stored: &[u8], len: u64, content: &[u8]) -> Package {
    let index = index(1, &[(b"a", 1, stored.len() as u64, len, content)]);
    open(Forge::new(stored, index).build()).unwrap()
}

#[test]
fn bad_frames_are_refused() {
    let data = text();
    let len = data.len() as u64;
    let good = zstd::bulk::compress(&data, 3).unwrap();
    assert_eq!(framed(&good, len, &data).read(&p("a"), len).unwrap(), data);
    let trailing = [good.as_slice(), b"\0"].concat();
    let twice = [good.as_slice(), &good].concat();
    let skippable = [b"\x50\x2a\x4d\x18\x01\0\0\0\0".as_slice(), &good].concat();
    for (stored, claimed) in [
        (&good[..good.len() - 1], len),
        (&good[..3], len),
        (&[][..], len),
        (&[][..], 0),
        (&data[..], len),
        (&trailing[..], len),
        (&twice[..], len),
        (&skippable[..], len),
        (&good[..], len - 1),
        (&good[..], len + 1),
        (&good[..], 0),
    ] {
        let result = framed(stored, claimed, &data).read(&p("a"), u64::MAX);
        assert!(
            matches!(result, Err(E::Corrupt("zstd frame"))),
            "{claimed}: {result:?}"
        );
    }
}

#[test]
fn an_impossible_length_is_too_large() {
    let package = framed(b"", u64::MAX, b"");
    assert!(matches!(
        package.read(&p("a"), u64::MAX),
        Err(E::TooLarge {
            len: u64::MAX,
            max: u64::MAX
        })
    ));
}

#[test]
fn the_window_is_limited() {
    let data = vec![3u8; 40 << 20];
    let frame = |window_log| {
        let mut encoder = zstd::stream::Encoder::new(Vec::new(), 1).unwrap();
        encoder.window_log(window_log).unwrap();
        encoder.write_all(&data).unwrap();
        encoder.finish().unwrap()
    };
    let len = data.len() as u64;
    let fits = framed(&frame(23), len, &data);
    assert!(fits.read(&p("a"), len).unwrap() == data);
    let wide = framed(&frame(24), len, &data);
    assert!(matches!(
        wide.read(&p("a"), len),
        Err(E::Corrupt("zstd frame"))
    ));
}

/// Fails every read from the given one on.
struct Flaky {
    bytes: Vec<u8>,
    reads: Arc<AtomicUsize>,
    good: usize,
}

impl RandomRead for Flaky {
    fn len(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        if self.reads.fetch_add(1, Ordering::Relaxed) >= self.good {
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        self.bytes.read_at(offset, buf)
    }
}

#[test]
fn source_failures_are_io_errors() {
    let noise: Vec<u8> = (0..20_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    for content in [raw(&text()), packed(&text()), packed(&noise)] {
        let bytes = pack(&[("a", content)]);
        let count = |good: usize| {
            let reads = Arc::new(AtomicUsize::new(0));
            let source = Flaky {
                bytes: bytes.clone(),
                reads: reads.clone(),
                good,
            };
            let result = Package::open(source, &Trust::AnySigner)
                .and_then(|package| package.read(&p("a"), 1 << 20));
            (result.err(), reads.load(Ordering::Relaxed))
        };
        let (error, reads) = count(usize::MAX);
        assert!(error.is_none());
        for good in 0..reads {
            let (error, _) = count(good);
            assert!(
                matches!(&error, Some(E::Io(e)) if e.kind() == io::ErrorKind::ConnectionReset),
                "read {good}: {error:?}"
            );
        }
    }
}

#[test]
fn errors_say_what_happened() {
    let all = [
        (E::NotAPackage, "vfs.not_a_package"),
        (E::Newer, "vfs.package_newer"),
        (E::Untrusted([0; 32]), "vfs.untrusted_signer"),
        (E::BadSignature, "vfs.bad_signature"),
        (E::Corrupt("why"), "vfs.package_corrupt"),
        (E::NotFound(p("x")), "vfs.not_found"),
        (E::TooLarge { len: 2, max: 1 }, "vfs.too_large"),
        (E::from(io::Error::other("boom")), "vfs.package_io"),
    ];
    for (error, code) in all {
        assert_eq!(error.code().as_str(), code);
        assert!(!error.to_string().is_empty());
        let has_source = std::error::Error::source(&error).is_some();
        assert_eq!(has_source, code == "vfs.package_io");
    }
    let all = [
        (WriteError::Duplicate(p("x")), "vfs.pack_duplicate"),
        (WriteError::Nested(p("x"), p("x/y")), "vfs.pack_nested"),
        (WriteError::BadCompressed(p("x")), "vfs.pack_bad_compressed"),
        (WriteError::Changed(p("x")), "vfs.pack_changed"),
        (WriteError::IndexTooLarge, "vfs.pack_index_too_large"),
        (WriteError::from(io::Error::other("boom")), "vfs.pack_io"),
    ];
    for (error, code) in all {
        assert_eq!(error.code().as_str(), code);
        assert!(!error.to_string().is_empty());
        let has_source = std::error::Error::source(&error).is_some();
        assert_eq!(has_source, code == "vfs.pack_io");
    }
}

fn write(paths: &[&str], mut load: impl FnMut() -> io::Result<Content>) -> Result<(), WriteError> {
    let paths = paths.iter().map(|path| p(path)).collect();
    write_package(&mut Vec::new(), &key(), paths, |_| load())
}

#[test]
fn the_writer_refuses_bad_input() {
    let empty = || Ok(raw(b""));
    assert!(matches!(
        write(&["a", "b", "a"], empty),
        Err(WriteError::Duplicate(path)) if path == p("a")
    ));
    assert!(matches!(
        write(&["a/b/c", "a.x", "a/b"], empty),
        Err(WriteError::Nested(file, path)) if file == p("a/b") && path == p("a/b/c")
    ));

    let data = text();
    let good = zstd::bulk::compress(&data, 3).unwrap();
    let trailing = [good.as_slice(), b"\0"].concat();
    for (content, frame) in [
        (&data[1..], good.clone()),
        (b"".as_slice(), good.clone()),
        (&data[..], b"junk".to_vec()),
        (&data[..], trailing),
        (&data[..], zstd::bulk::compress(&data[1..], 3).unwrap()),
    ] {
        let bad = Content {
            data: content.to_vec(),
            zstd: Some(frame),
        };
        assert!(matches!(
            write(&["a"], || Ok(bad.clone())),
            Err(WriteError::BadCompressed(_))
        ));
    }
    let mut other = data.clone();
    other[0] ^= 1;
    let bad = Content {
        data: other,
        zstd: Some(good),
    };
    assert!(matches!(
        write(&["a"], || Ok(bad.clone())),
        Err(WriteError::BadCompressed(_))
    ));
}

#[test]
fn the_writer_notices_changes_between_passes() {
    let data = text();
    let mut relevel = packed(&data);
    relevel.zstd = Some(zstd::bulk::compress(&data, 19).unwrap());
    assert_ne!(relevel.zstd, packed(&data).zstd);
    let mut lying = packed(&data);
    lying.data[0] ^= 1;
    for (first, second) in [
        (raw(b"one"), raw(b"two")),
        (raw(b"one"), raw(b"three")),
        (raw(&packed(&data).zstd.unwrap()), packed(&data)),
        (packed(&data), relevel),
        (packed(&data), lying),
    ] {
        let mut loads = [first, second].into_iter();
        assert!(matches!(
            write(&["a"], || Ok(loads.next().unwrap())),
            Err(WriteError::Changed(_))
        ));
    }
}

#[test]
fn the_writer_reports_io() {
    assert!(matches!(
        write(&["a"], || Err(io::Error::other("load"))),
        Err(WriteError::Io(_))
    ));
    let mut loads = 0;
    let second = write(&["a"], || {
        loads += 1;
        if loads == 1 {
            Ok(raw(b"x"))
        } else {
            Err(io::Error::other("again"))
        }
    });
    assert!(matches!(second, Err(WriteError::Io(_))));
    let mut full = [0u8; 100];
    let out = write_package(&mut &mut full[..], &key(), vec![], |_| Ok(raw(b"")));
    assert!(matches!(out, Err(WriteError::Io(_))));

    struct NoFlush;
    impl Write for NoFlush {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("flush"))
        }
    }
    let out = write_package(&mut NoFlush, &key(), vec![], |_| Ok(raw(b"")));
    assert!(matches!(out, Err(WriteError::Io(_))));
}

#[test]
fn the_index_has_a_limit_on_both_sides() {
    const LIMIT: usize = 64 << 20;
    // Paths of 4096 bytes: 51 more in the index for each.
    let name = |n: usize, len: usize| {
        let head = format!("{n:06}/");
        let mut path = head;
        while path.len() + 201 < len {
            path.push_str(&"d".repeat(200));
            path.push('/');
        }
        path.push_str(&"f".repeat(len - path.len()));
        p(&path)
    };
    let full = (LIMIT - 4) / (4096 + 51);
    let rest = LIMIT - 4 - full * (4096 + 51) - 51;
    let mut paths: Vec<_> = (0..full).map(|n| name(n, 4096)).collect();
    paths.push(name(full, rest));

    let mut out = Vec::new();
    write_package(&mut out, &key(), paths.clone(), |_| Ok(raw(b""))).unwrap();
    assert_eq!(out.len(), HEADER + LIMIT);
    assert_eq!(open(out).unwrap().entries().len(), full + 1);

    paths[full] = name(full, rest + 1);
    let over = write_package(&mut Vec::new(), &key(), paths, |_| Ok(raw(b"")));
    assert!(matches!(over, Err(WriteError::IndexTooLarge)));
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }

    fn damage(&mut self, bytes: &mut Vec<u8>) {
        for _ in 0..=self.below(4) {
            let at = self.below(bytes.len().max(1));
            match self.below(5) {
                0 if at < bytes.len() => bytes[at] = self.next() as u8,
                1 if at < bytes.len() => bytes[at] ^= 1 << self.below(8),
                2 => bytes.truncate(at),
                3 => bytes.insert(at, self.next() as u8),
                _ => {
                    let len = self.below(16);
                    let noise = self.bytes(len);
                    bytes.splice(at..at, noise);
                }
            }
        }
    }
}

#[test]
fn garbage_never_panics() {
    let mut rng = Rng(0x524F_574C);
    let good = pack(&[("a", raw(b"hello")), ("b/c", packed(&text()))]);
    for round in 0..2000 {
        let mut bytes = if round % 2 == 0 {
            let len = rng.below(600);
            let mut bytes = rng.bytes(len);
            if round % 4 == 0 {
                bytes.splice(0..0, *b"ROWLPKG\x02\0\0\0\0");
            }
            bytes
        } else {
            good.clone()
        };
        rng.damage(&mut bytes);
        let _ = read_all(bytes);
    }
}

#[test]
fn signed_garbage_never_panics() {
    let mut rng = Rng(77);
    let sane = index(2, &[line("a", b"x"), line("b/c", b"y")]);
    for _ in 0..200 {
        let mut bytes = sane.clone();
        rng.damage(&mut bytes);
        let _ = read_all(Forge::new(b"xy", bytes).build());
    }
}

/// Bytes that can be changed under an open package.
#[derive(Clone)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl RandomRead for Shared {
    fn len(&self) -> u64 {
        self.0.lock().unwrap().len() as u64
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.0.lock().unwrap().read_at(offset, buf)
    }
}

#[test]
fn a_long_entry_is_read_bit_by_bit() {
    let mut rng = Rng(7);
    let noise: Vec<u8> = (0..200_000).map(|_| rng.below(256) as u8).collect();
    let words = b"the fox ".repeat(1000);
    let next = raw(b"next");
    let bytes = pack(&[
        ("a.ogg", raw(&noise)),
        ("b.txt", packed(&words)),
        ("c.ogg", next),
    ]);
    let reads = Arc::new(AtomicUsize::new(0));
    let source = Flaky {
        bytes,
        reads: Arc::clone(&reads),
        good: usize::MAX,
    };
    let package = Package::open(source, &Trust::AnySigner).unwrap();
    let before = reads.load(Ordering::Relaxed);
    let part = package.stream(&p("a.ogg"), 10).unwrap();
    assert_eq!(reads.load(Ordering::Relaxed), before);
    let mut some = [0; 100];
    part.read_at(150_000, &mut some).unwrap();
    assert_eq!(some, noise[150_000..150_100]);
    assert_eq!(part.len(), 200_000);
    // It never reaches into the next one.
    assert!(part.read_at(199_950, &mut some).is_err());
    assert!(part.read_at(u64::MAX, &mut some).is_err());
    // A compressed one has to be read at once, and then its length counts.
    let whole = package.stream(&p("b.txt"), 8000).unwrap();
    assert_eq!(whole.len(), 8000);
    assert!(package.stream(&p("b.txt"), 7999).is_err());
    assert!(package.stream(&p("d"), 10).is_err());
}

/// Stored bytes are not signed, so a hostile file can put anything in front of the decoder.
#[test]
fn damaged_frames_never_panic() {
    let mut rng = Rng(5);
    let words: Vec<u8> = (0..3000)
        .flat_map(|_| [&b"the "[..], b"fox ", b"dog ", b"jumps "][rng.below(4)])
        .copied()
        .collect();
    for level in [1, 19] {
        let frame = zstd::bulk::compress(&words, level).unwrap();
        let len = words.len() as u64;
        let index = index(1, &[(b"a", 1, frame.len() as u64, len, &words)]);
        let shared = Shared(Arc::new(Mutex::new(Forge::new(&frame, index).build())));
        let package = Package::open(shared.clone(), &Trust::AnySigner).unwrap();
        for _ in 0..3000 {
            let mut damaged = frame.clone();
            for _ in 0..=rng.below(3) {
                let at = rng.below(damaged.len());
                damaged[at] ^= 1 + rng.below(255) as u8;
            }
            shared.0.lock().unwrap()[HEADER..HEADER + frame.len()].copy_from_slice(&damaged);
            if let Ok(read) = package.read(&p("a"), len) {
                assert!(read == words);
            }
        }
    }
}

#[test]
fn many_readers_at_once() {
    let entries: Vec<(String, Content)> = (0..32u8)
        .map(|n| {
            let data = vec![n; 1000 * usize::from(n) + 1];
            let content = if n % 2 == 0 {
                raw(&data)
            } else {
                packed(&data)
            };
            (format!("f/{n:02}"), content)
        })
        .collect();
    let refs: Vec<_> = entries
        .iter()
        .map(|(path, content)| (path.as_str(), content.clone()))
        .collect();
    let bytes = pack(&refs);

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("readers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let storage = DirStorage::open(&dir).unwrap();
    storage.write(&p("game.rowlpkg"), &bytes).unwrap();
    let file = storage.open_random(&p("game.rowlpkg")).unwrap();

    for package in [
        open(bytes).unwrap(),
        Package::open(file, &Trust::AnySigner).unwrap(),
    ] {
        std::thread::scope(|scope| {
            for thread in 0..8 {
                let (package, entries) = (&package, &entries);
                scope.spawn(move || {
                    for step in 0..100 {
                        let (path, content) = &entries[(thread * 5 + step) % entries.len()];
                        assert_eq!(package.read(&p(path), 1 << 20).unwrap(), content.data);
                    }
                });
            }
        });
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_frame_padded_with_empty_blocks_is_refused() {
    // Magic, single segment with a one byte size of 0, empty raw blocks, then an empty last one.
    let frame = |blocks: usize| {
        let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0x20, 0];
        frame.extend([0, 0, 0].repeat(blocks));
        frame.extend([1, 0, 0]);
        frame
    };
    let forge = |frame: &[u8]| {
        let line: Line = (b"a", 1, frame.len() as u64, 0, b"");
        open(Forge::new(frame, index(1, &[line])).build())
    };
    let longest = frame(338);
    assert_eq!(longest.len(), 1023);
    assert_eq!(forge(&longest).unwrap().read(&p("a"), 0).unwrap(), b"");
    assert!(matches!(
        forge(&frame(339)),
        Err(E::Corrupt("zstd frame is padded"))
    ));
    let content = |blocks| Content {
        data: Vec::new(),
        zstd: Some(frame(blocks)),
    };
    let write = |blocks| {
        write_package(&mut Vec::new(), &key(), vec![p("a")], |_| {
            Ok(content(blocks))
        })
    };
    assert!(write(338).is_ok());
    assert!(matches!(write(339), Err(WriteError::BadCompressed(_))));
}

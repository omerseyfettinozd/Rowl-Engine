//! Files of the writer, read by itself and by two readers that have nothing to do with it:
//! `ktx2` for the container, `basisu` (Rust) for the pictures.

use rowl_basis::{Kind, Reader, Target, WriteError, is_ktx2, levels, write};

/// A picture with soft and hard changes and clear parts.
fn picture([width, height]: [u32; 2]) -> Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let hard = if (x / 7 + y / 5) % 2 == 0 { 200 } else { 40 };
            let alpha = if x < width / 4 {
                0
            } else {
                255 - (y * 100 / height) as u8
            };
            rgba.extend([
                (x * 255 / width) as u8,
                hard,
                (y * 255 / height) as u8,
                alpha,
            ]);
        }
    }
    rgba
}

/// How far two pictures are apart, in decibels; more is better.
fn psnr(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let sum: f64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2))
        .sum();
    let mean = sum / a.len() as f64;
    if mean == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / mean).log10()
    }
}

#[test]
fn a_picture_comes_back() {
    let size = [64, 48];
    let rgba = picture(size);
    let file = write(size, &rgba, Kind::default()).unwrap();
    assert!(is_ktx2(&file));
    let mut reader = Reader::open(&file).unwrap();
    assert_eq!((reader.size(), reader.shown()), (size, size));
    assert!(reader.premultiplied());
    let wanted = levels(size, &rgba);
    assert_eq!(reader.levels() as usize, wanted.len());
    for (level, (size, pixels)) in wanted.iter().enumerate() {
        assert_eq!(reader.level_size(level as u32), *size);
        let read = reader.level(level as u32, Target::Rgba).unwrap();
        let near = psnr(&read, pixels);
        // In the smallest ones each pixel is very different from the next.
        let least = if level < 3 { 28.0 } else { 22.0 };
        assert!(near > least, "copy {level}: {near} dB");
    }
    assert!(reader.level(wanted.len() as u32, Target::Rgba).is_err());
}

#[test]
fn a_size_that_is_no_multiple_of_four_is_kept() {
    for size in [[1, 1], [5, 3], [30, 17]] {
        let rgba = picture(size);
        let file = write(size, &rgba, Kind::Uastc { rdo: 0.0 }).unwrap();
        let mut reader = Reader::open(&file).unwrap();
        assert_eq!(reader.shown(), size);
        let full = size.map(|side: u32| side.next_multiple_of(4));
        assert_eq!(reader.size(), full);
        let read = reader.level(0, Target::Rgba).unwrap();
        let first = &levels(size, &rgba)[0].1;
        let mut wanted = Vec::new();
        for y in 0..full[1] {
            for x in 0..full[0] {
                let at = (y.min(size[1] - 1) * size[0] + x.min(size[0] - 1)) as usize * 4;
                wanted.extend(&first[at..at + 4]);
            }
        }
        let near = psnr(&read, &wanted);
        assert!(near > 26.0, "{size:?}: {near} dB");
    }
}

#[test]
fn others_can_read_the_container() {
    let size = [64, 48];
    for (kind, scheme, model) in [
        (
            Kind::default(),
            ktx2::SupercompressionScheme::Zstandard,
            ktx2::ColorModel::UASTC,
        ),
        (
            Kind::Etc1s,
            ktx2::SupercompressionScheme::BasisLZ,
            ktx2::ColorModel::ETC1S,
        ),
    ] {
        let file = write(size, &picture(size), kind).unwrap();
        let reader = ktx2::Reader::new(&file[..]).unwrap();
        let header = reader.header();
        assert_eq!(header.format, None);
        assert_eq!([header.pixel_width, header.pixel_height], size);
        assert_eq!(header.level_count, 7);
        assert_eq!(header.supercompression_scheme, Some(scheme));
        assert_eq!(reader.levels().count(), 7);
        let basic = reader.basic_dfd().unwrap();
        assert_eq!(basic.color_model, Some(model));
        assert_eq!(basic.transfer_function, Some(ktx2::TransferFunction::SRGB));
        assert_eq!(reader.is_alpha_premultiplied(), Some(true));
        let notes: Vec<_> = reader.key_value_data().collect();
        // The standard wants them sorted.
        assert!(notes.is_sorted_by_key(|note| note.0), "{notes:?}");
        let note = |key| notes.iter().find(|note| note.0 == key).map(|note| note.1);
        assert_eq!(note("KTXwriter"), Some(&b"Basis Universal 2.50\0"[..]));
        assert_eq!(note("RowlSize"), Some(&b"64x48\0"[..]));
    }
}

/// The other reader makes the same blocks, byte by byte, for each format.
#[test]
fn others_can_read_the_picture() {
    // Large enough for several threads.
    let size = [640, 480];
    let file = write(size, &picture(size), Kind::default()).unwrap();
    let mut reader = Reader::open(&file).unwrap();
    let other = basisu::Transcoder::new(&file).unwrap();
    for (target, same) in [
        (Target::Rgba, basisu::TargetFormat::Rgba32),
        (Target::Bc7, basisu::TargetFormat::Bc7Rgba),
        (Target::Astc, basisu::TargetFormat::Astc4x4Rgba),
        (Target::Etc2, basisu::TargetFormat::Etc2Rgba),
    ] {
        for level in 0..reader.levels() {
            let mine = reader.level(level, target).unwrap();
            assert_eq!(mine.len(), target.bytes(reader.level_size(level)));
            let theirs = other
                .transcode(level, same, basisu::DecodeFlags::NONE)
                .unwrap();
            assert!(mine == theirs, "{target:?}, copy {level}");
        }
    }
}

#[test]
fn rdo_makes_files_smaller() {
    let size = [256, 256];
    let rgba = picture(size);
    let bytes = |kind| write(size, &rgba, kind).unwrap().len();
    let exact = bytes(Kind::Uastc { rdo: 0.0 });
    let normal = bytes(Kind::default());
    assert!(normal < exact, "{normal} {exact}");
    assert!(bytes(Kind::Etc1s) < normal);
}

#[test]
fn the_same_picture_gives_the_same_file() {
    let size = [128, 128];
    let rgba = picture(size);
    let one = write(size, &rgba, Kind::default()).unwrap();
    assert!(one == write(size, &rgba, Kind::default()).unwrap());
}

#[test]
fn a_bad_size_is_refused() {
    for (size, bytes) in [
        ([0, 4], 0),
        ([4, 0], 0),
        ([2, 2], 15),
        ([2, 2], 17),
        ([16_385, 1], 65_540),
    ] {
        let written = write(size, &vec![0; bytes], Kind::default());
        assert_eq!(written, Err(WriteError::BadSize), "{size:?}");
    }
}

#[test]
fn damaged_files_are_refused_or_read_but_never_crash() {
    let size = [32, 24];
    let mut opened = 0;
    for kind in [Kind::default(), Kind::Etc1s] {
        let file = write(size, &picture(size), kind).unwrap();
        for end in 0..file.len() {
            assert!(
                Reader::open(&file[..end]).is_err() || end > file.len() - 8,
                "{end}"
            );
        }
        for at in 0..file.len() {
            for change in [1, 0x80, 0xff] {
                let mut damaged = file.clone();
                damaged[at] ^= change;
                if let Ok(mut reader) = Reader::open(&damaged) {
                    opened += 1;
                    for level in 0..reader.levels() {
                        let _ = reader.level(level, Target::Bc7);
                    }
                }
            }
        }
    }
    assert!(opened > 0);
    assert!(Reader::open(b"").is_err());
}

/// The size of a picture has to fit to that of the file.
#[test]
fn a_wrong_note_is_not_believed() {
    let mut file = write([30, 17], &picture([30, 17]), Kind::default()).unwrap();
    let at = file.windows(5).position(|part| part == b"30x17").unwrap();
    for wrong in [b"99x17", b"30x99", b"00x17", b"30-17", b"27x17"] {
        file[at..at + 5].copy_from_slice(wrong);
        assert_eq!(Reader::open(&file).unwrap().shown(), [32, 20]);
    }
}

/// What a file claims is checked before memory is taken for it.
#[test]
fn claims_that_cannot_be_true_are_told() {
    let file = write([64, 4], &picture([64, 4]), Kind::default()).unwrap();
    let said = |at: usize, value: u64| {
        let mut file = file.clone();
        file[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
        file[at + 4..at + 8].copy_from_slice(&((value >> 32) as u32).to_le_bytes());
        Reader::open(&file).unwrap_err()
    };
    let (size, scheme) = ((64_u64, 4_u64 << 32), 2_u64 << 32);
    assert!(Reader::open(&file).is_ok());
    assert!(said(20, 16_385 | size.1).contains("16385x4"));
    assert!(said(20, size.1).contains("0x4"));
    assert!(said(20, size.0).contains("64x0"));
    assert!(said(40, 8 | scheme).contains("too many copies (8)"));
    // Bytes of the first copy: 16 blocks.
    for wrong in [0, 255, 257, 256 << 32, 256 | 1 << 32] {
        assert!(said(80 + 16, wrong).contains("copy 0"), "{wrong}");
    }
    assert!(said(80 + 24 + 16, 1).contains("copy 1"));
    assert!(Reader::open(&file[..90]).unwrap_err().contains("too early"));
    assert_eq!(
        WriteError::BadSize.to_string(),
        "the picture has no size that can be written"
    );
}

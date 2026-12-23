//! Contract tests for identifiers and error codes.
#![deny(unsafe_code)]

use std::collections::BTreeSet;
use std::mem::size_of;

use rowl_util::{Coded, ErrorCode, Id, IdError, IdTable, Severity, ShortId};

const DNS: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";

fn id(s: &str) -> Id {
    s.parse().unwrap()
}

#[test]
fn text_form_is_strict() {
    assert_eq!(id(&DNS.to_uppercase()).to_string(), DNS);
    assert_eq!(format!("{:?}", id(DNS)), format!("Id({DNS})"));
    for bad in [
        "",
        "6ba7b8109dad11d180b400c04fd430c8",
        "{6ba7b810-9dad-11d1-80b4-00c04fd430c8}",
        "urn:uuid:6ba7b810-9dad-11d1-80b4-00c04fd430c8",
        " 6ba7b810-9dad-11d1-80b4-00c04fd430c8",
        "6ba7b810-9dad-11d1-80b4-00c04fd430c",
        "6ba7b8109-dad-11d1-80b4-00c04fd430c8",
        "6ba7b810-9dad-11d1-80b4-00c04fd430cg",
        "ş6ba7b810-9dad-11d1-80b4-00c04fd430",
    ] {
        assert_eq!(bad.parse::<Id>(), Err(IdError::Syntax), "{bad:?}");
    }
    let nil = "00000000-0000-0000-0000-000000000000";
    assert_eq!(nil.parse::<Id>(), Err(IdError::Nil));
    assert_eq!(Id::from_bytes([0; 16]), Err(IdError::Nil));
    let b = id(DNS).to_bytes();
    assert_eq!(b[..4], [0x6b, 0xa7, 0xb8, 0x10]);
    assert_eq!(Id::from_bytes(b), Ok(id(DNS)));
}

#[test]
fn v5_matches_published_vectors() {
    // RFC 9562 appendix A.4 and values computed with Python's uuid module.
    assert_eq!(
        Id::v5(id(DNS), "www.example.com").to_string(),
        "2ed6657d-e927-568b-95e1-2665a8aea6a2"
    );
    assert_eq!(
        Id::legacy_node(id(DNS), 101).to_string(),
        "b21084ff-481a-5953-81f4-47d0ab26e6a3"
    );
    assert_eq!(
        Id::legacy_node(id(DNS), -1).to_string(),
        "1e145b15-da85-57a4-ae17-80676e77f90d"
    );
    assert_eq!(
        Id::legacy_object(id(DNS), 1, "bg1").to_string(),
        "e07cfb96-ba57-5011-8145-1bcfad312396"
    );
    assert_eq!(
        Id::legacy_object(id(DNS), 1, "ağaç").to_string(),
        "09e202d9-efdd-5ebb-87b5-04f068a8f552"
    );
}

#[test]
fn v7_is_strictly_increasing_across_threads() {
    let lists: Vec<Vec<Id>> = std::thread::scope(|s| {
        let h: Vec<_> = (0..8)
            .map(|_| s.spawn(|| (0..20_000).map(|_| Id::new_v7()).collect()))
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut all = BTreeSet::new();
    for l in &lists {
        assert!(l.windows(2).all(|w| w[0] < w[1]));
        all.extend(l.iter().copied());
    }
    assert_eq!(all.len(), 160_000);
    let b = lists[0][0].to_bytes();
    assert_eq!((b[6] >> 4, b[8] >> 6), (7, 0b10));
    let ms = b[..6].iter().fold(0_u128, |n, &x| (n << 8) | u128::from(x));
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis();
    assert!(now.abs_diff(ms) < 60_000, "the first 48 bits are the time");
}

#[test]
fn serde_uses_the_text_form() {
    let j = format!("\"{DNS}\"");
    assert_eq!(serde_json::to_string(&id(DNS)).unwrap(), j);
    assert_eq!(serde_json::from_str::<Id>(&j).unwrap(), id(DNS));
    assert_eq!(
        serde_json::from_reader::<_, Id>(j.as_bytes()).unwrap(),
        id(DNS)
    );
    assert_eq!(serde_json::from_value::<Id>(DNS.into()).unwrap(), id(DNS));
    assert!(serde_json::from_str::<Id>("\"x\"").is_err());
    assert!(serde_json::from_str::<Id>("5").is_err());
    assert_eq!(
        serde_json::to_string(&Severity::Recoverable).unwrap(),
        "\"recoverable\""
    );
    assert!(Severity::Warn < Severity::Recoverable && Severity::Recoverable < Severity::Fatal);
}

#[test]
fn short_ids_are_dense_and_stable() {
    assert_eq!((size_of::<ShortId>(), size_of::<Option<ShortId>>()), (4, 4));
    let mut t = IdTable::new();
    assert!(t.is_empty());
    let ids: Vec<Id> = (0..1000).map(|n| Id::legacy_node(id(DNS), n)).collect();
    let short: Vec<ShortId> = ids.iter().map(|&i| t.intern(i).unwrap()).collect();
    for (n, (&i, &s)) in ids.iter().zip(&short).enumerate() {
        assert_eq!(
            (s.index(), t.intern(i).unwrap(), t.get(i), t.resolve(s)),
            (n, s, Some(s), Some(i))
        );
    }
    assert_eq!((t.len(), t.is_empty()), (1000, false));
    assert_eq!(
        t.iter().map(|(s, i)| (s.index(), i)).collect::<Vec<_>>(),
        ids.iter().copied().enumerate().collect::<Vec<_>>()
    );
    assert_eq!(IdTable::new().resolve(short[5]), None);
    assert_eq!(t.get(id(DNS)), None);
    let mut small = IdTable::with_limit(1);
    small.intern(ids[0]).unwrap();
    assert!(small.intern(ids[0]).is_ok());
    let full = small.intern(ids[1]).unwrap_err();
    assert_eq!(
        (full.code().as_str(), full.severity(), small.len()),
        ("util.id_table_full", Severity::Fatal, 1)
    );
    assert_eq!(small.get(ids[1]), None);
    assert!(IdTable::with_limit(0).intern(ids[0]).is_err());
}

#[test]
fn error_codes() {
    const C: ErrorCode = ErrorCode::new("save.bad_file2");
    assert_eq!(
        (C.as_str(), C.to_string().as_str()),
        ("save.bad_file2", "save.bad_file2")
    );
    for bad in [
        "", "a", ".a", "a.", "a.b.c", "A.b", "a.B", "1a.b", "a._b", "a.b-c", "a b.c", "a.ş",
    ] {
        assert!(
            std::panic::catch_unwind(|| ErrorCode::new(bad)).is_err(),
            "{bad:?}"
        );
    }
    let e: Box<dyn Coded> = Box::new(IdError::Nil);
    assert_eq!(
        (e.code().as_str(), e.severity()),
        ("util.id_nil", Severity::Recoverable)
    );
    assert_eq!(IdError::Syntax.code().as_str(), "util.id_syntax");
    assert_ne!(IdError::Syntax.to_string(), IdError::Nil.to_string());
    assert!(!rowl_util::IdTableFull.to_string().is_empty());
}

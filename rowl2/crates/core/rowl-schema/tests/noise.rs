//! Damaged schemas and saves may be refused but never crash, and what is read can be written.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_schema::{ComponentSchema, Document, Profile, Save, Scope, Variables};

const PIECES: [&[u8]; 14] = [
    b"null",
    b"-1",
    b"1e999",
    b"[",
    b"]",
    b"{",
    b"}",
    b"\"",
    b",",
    b"list<struct>",
    b"\"type\":",
    b"18446744073709551616",
    b"\xff",
    b"\"default\":[[[[",
];

/// Deterministic damage: flips, cuts, copies and foreign pieces.
fn damage(bytes: &mut Vec<u8>, seed: &mut u64) {
    let mut next = |below: usize| {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        usize::try_from(*seed >> 33).unwrap() % below.max(1)
    };
    for _ in 0..=next(3) {
        let (at, to) = (next(bytes.len()), next(bytes.len()));
        let (from, until) = (at.min(to), at.max(to).min(at.min(to) + 40));
        match next(4) {
            0 if !bytes.is_empty() => bytes[at] ^= 1 << next(8),
            1 => drop(bytes.drain(from..until)),
            2 => {
                let copy = bytes[from..until].to_vec();
                bytes.splice(at..at, copy);
            }
            _ => drop(bytes.splice(at..at, PIECES[next(PIECES.len())].iter().copied())),
        }
    }
}

fn again<T: Document + PartialEq + std::fmt::Debug>(document: &T) {
    let text = document.to_json();
    // Only infinity, which JSON writes as null, may fail to come back the same.
    if let Ok(back) = T::from_json(&text) {
        assert_eq!(back.to_json(), text);
    } else {
        panic!("cannot read back: {}", String::from_utf8_lossy(&text));
    }
}

#[test]
fn damage_never_crashes() {
    let id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b";
    let schema = include_bytes!("../../../../schemas/rowl.dialogue.json").to_vec();
    let compact = format!(
        r#"{{"format":"rowl.save/1","save_id":"{id}","device_id":"{id}","game_id":"{id}","saved_at":"t","playtime_s":1.5,"position":{{"scene":"{id}","line_index":3}},"variables":{{"{id}":[1,2.5]}},"state":{{"{id}":{{"a":1}}}},"trail":["{id}"]}}"#
    );
    let profile = format!(
        r#"{{"format":"rowl.player-profile/1","profile_id":"{id}","game_id":"{id}","persistent_vars":{{"{id}":1}},"read_lines":["{id}"]}}"#
    );
    let variables = format!(
        r#"{{"format":"rowl.variables/1","variables":[{{"id":"{id}","name":"a","type":"list<float>","default":[1]}}]}}"#
    );
    let variables = Variables::from_json(variables.as_bytes()).unwrap();
    let mut seed = 0x2026_1223;
    let mut read = 0;
    for _ in 0..6000 {
        let mut bytes = schema.clone();
        damage(&mut bytes, &mut seed);
        if let Ok(schema) = ComponentSchema::from_json(&bytes) {
            read += 1;
            again(&schema);
            let mut data = BTreeMap::new();
            schema.fill(&mut data);
            if schema.check().is_empty() {
                assert_eq!(schema.check_data(&data), [""; 0]);
                assert!(jsonschema::validator_for(&schema.to_json_schema()).is_ok());
            }
            schema.saved_part(&data);
        }
        let mut bytes = compact.clone().into_bytes();
        damage(&mut bytes, &mut seed);
        if let Ok(save) = Save::from_json(&bytes) {
            read += 1;
            again(&save);
            variables.restore(Scope::Game, &save.variables);
            save.position.line_in(&[]);
        }
        let mut bytes = profile.clone().into_bytes();
        damage(&mut bytes, &mut seed);
        if let Ok(profile) = Profile::from_json(&bytes) {
            read += 1;
            again(&profile);
        }
    }
    assert!(
        read > 500,
        "the damage is too heavy to test anything: {read}"
    );
}

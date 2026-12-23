//! The tags of the first engine mean the same here. `tests/first_engine.jsonl` holds what a copy
//! of its reader made of 500 random texts and a few special ones.
#![deny(unsafe_code)]

use rowl_text::Markup;
use serde_json::{Value, json};

/// Styles as in the file: runs of letters that look alike.
fn runs(markup: &Markup) -> Vec<Value> {
    let mut runs: Vec<Value> = Vec::new();
    for (end, style) in &markup.styles {
        let mut kinds = String::new();
        for (on, kind) in [
            (style.bold, 'b'),
            (style.italic, 'i'),
            (style.underline, 'u'),
        ] {
            kinds.extend(on.then_some(kind));
        }
        let color = style.color.map(|color| {
            let [r, g, b, _] = color.map(|part| (part * 255.0).round() as u8);
            format!("{r:02x}{g:02x}{b:02x}")
        });
        let looks = json!([
            kinds,
            color,
            style.size,
            style.speed,
            style.shake,
            style.wave
        ]);
        match runs.last_mut() {
            Some(last) if last[1] == looks => last[0] = json!(end),
            _ => runs.push(json!([end, looks])),
        }
    }
    runs
}

#[test]
fn old_texts_are_read_as_before() {
    let mut count = 0;
    for line in include_str!("first_engine.jsonl").lines() {
        let old: Value = serde_json::from_str(line).unwrap();
        let input = old["input"].as_str().unwrap();
        let markup = Markup::new(input);
        assert_eq!(old["text"], markup.text, "{input}");
        assert_eq!(old["runs"], json!(runs(&markup)), "{input}");
        let warnings = markup.warnings.iter().map(|warning| &warning.at);
        let warnings: Vec<_> = warnings.map(|at| [at.start, at.len()]).collect();
        assert_eq!(old["warnings"], json!(warnings), "{input}");
        // The old reader had no pauses of 0 seconds.
        let new = markup.pauses.iter().filter(|(_, seconds)| *seconds > 0.0);
        let new: Vec<_> = new.collect();
        let pauses = old["pauses"].as_array().unwrap();
        assert_eq!(pauses.len(), new.len(), "{input}");
        for (old, (at, seconds)) in pauses.iter().zip(new) {
            assert_eq!(old[0], *at, "{input}");
            let old = old[1].as_f64().unwrap();
            assert!((old - f64::from(*seconds)).abs() < 1e-4, "{input}");
        }
        count += 1;
    }
    assert!(count > 500);
}

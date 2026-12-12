//! Format-preserving line-text replacement tests (a)-(d) from the task:
//! (a) a real `game/` scene file changes on exactly one line,
//! (b) Turkish characters, quotes, backslashes and `\n` round-trip,
//! (c) replacing with the same text keeps the bytes identical,
//! (d) broken JSON errors and leaves the input bytes untouched.

use slice_core::json_edit::{ReplaceLineText, replace_line_text};
use std::path::PathBuf;

const LINE_2: &str = "0192a6c0-0000-7000-8000-000000000058";
const LINE_2_OLD_LITERAL: &str = "\"Günaydın. İyi uyudun mu, yolcu?\"";

fn replaced(source: &[u8], line_id: &str, text: &str) -> Vec<u8> {
    match replace_line_text(source, line_id, text).expect("geçerli JSON") {
        ReplaceLineText::Replaced(bytes) => bytes,
        other => panic!("Replaced bekleniyordu: {other:?}"),
    }
}

/// Returns (differing lines, line count before, line count after), splitting
/// on '\n' so CRLF endings are part of each line's bytes.
fn line_diff(before: &[u8], after: &[u8]) -> (usize, usize, usize) {
    let a: Vec<&[u8]> = before.split(|b| *b == b'\n').collect();
    let b: Vec<&[u8]> = after.split(|b| *b == b'\n').collect();
    let differing =
        a.iter().zip(b.iter()).filter(|(x, y)| x != y).count() + a.len().abs_diff(b.len());
    (differing, a.len(), b.len())
}

#[test]
fn real_game_file_changes_on_one_line_only() {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../game/scenes/baslangic.scene.json");
    let source = std::fs::read(&fixture).expect("gerçek sahne dosyası okunmalı");
    let new_text = "Biçim koruyan yazım: yalnız bu satır değişti ŞşĞğİıÇçÖöÜü";

    let out = replaced(&source, LINE_2, new_text);

    let (differing, before_lines, after_lines) = line_diff(&source, &out);
    assert_eq!(before_lines, after_lines, "satır sayısı değişmemeli");
    assert_eq!(differing, 1, "yalnız değişen satırın satırı farklı olmalı");

    // Everything before the old string literal and after it is unchanged.
    let source_text = std::str::from_utf8(&source).expect("fixture utf8");
    let out_text = std::str::from_utf8(&out).expect("çıktı utf8");
    let start = source_text
        .find(LINE_2_OLD_LITERAL)
        .expect("eski metin dosyada");
    assert!(
        out_text.starts_with(&source_text[..start]),
        "değişen değerden öncesi aynı kalmalı"
    );
    assert!(
        out_text.ends_with(&source_text[start + LINE_2_OLD_LITERAL.len()..]),
        "değişen değerden sonrası aynı kalmalı"
    );

    // Key order (format, id, objects) is preserved, and the single-line
    // dialogue object stays on one line with the new text inside it.
    let pos = |s: &str, needle: &str| s.find(needle).expect(needle);
    assert!(pos(&out_text, "\"format\"") < pos(&out_text, "\"id\""));
    assert!(pos(&out_text, "\"id\"") < pos(&out_text, "\"objects\""));
    let changed_line = out_text
        .lines()
        .find(|l| l.contains(LINE_2))
        .expect("satır dosyada");
    assert!(
        changed_line.contains(new_text),
        "yeni metin aynı satırda: {changed_line}"
    );
    assert!(
        changed_line.trim_start().starts_with('{'),
        "tek satırlık nesne açılmamalı: {changed_line}"
    );
}

#[test]
fn escapes_round_trip_and_layout_survives() {
    let source = "{\r\n    \"z_last\": 1,\r\n\t\"lines\": [{\"text\": \"eski\", \"content_id\": \"satir-1\", \"voice\": null}],\r\n  \"a_first\": {\"n\": [1, 2.5, true, null]}\r\n}\r\n";
    let new_text = "Şafak \"sıcak\" \\ ıslak\nyol\tİçöşüĞü";

    let out = replaced(source.as_bytes(), "satir-1", new_text);
    let out_text = std::str::from_utf8(&out).expect("çıktı utf8");

    // Round-trip: the written JSON decodes back to exactly the new text.
    let parsed: serde_json::Value = serde_json::from_slice(&out).expect("çıktı geçerli JSON");
    assert_eq!(parsed["lines"][0]["text"], serde_json::json!(new_text));

    // Only the lines-array line differs; CRLF endings elsewhere survive.
    assert_eq!(line_diff(source.as_bytes(), &out), (1, 6, 6));
    assert!(out_text.starts_with("{\r\n    \"z_last\": 1,\r\n\t\"lines\": [{\"text\": "));

    // Hand-written expected encoding: quote/backslash escaped, newline and
    // tab as \n and \t, Turkish characters kept as raw UTF-8.
    let expected_literal = r#""Şafak \"sıcak\" \\ ıslak\nyol\tİçöşüĞü""#;
    assert!(
        out_text.contains(expected_literal),
        "kaçış biçimi: {out_text}"
    );

    // Key order is not re-sorted and the single-line object stays one line.
    let pos = |needle: &str| out_text.find(needle).expect(needle);
    assert!(pos("\"z_last\"") < pos("\"lines\""));
    assert!(pos("\"lines\"") < pos("\"a_first\""));
    let lines_line = out_text
        .lines()
        .find(|l| l.contains("satir-1"))
        .expect("satır");
    assert!(
        lines_line.contains("\"voice\": null"),
        "aynı satırda kalmalı: {lines_line}"
    );
}

#[test]
fn same_text_returns_input_bytes_unchanged() {
    // The old text is stored with unicode escapes; decoding it gives the
    // same string the caller passes back, so nothing is rewritten.
    let source = r#"{"lines":[{"content_id":"satir-1","text":"\u015eafak \u0131\u015f\u0131k"}]}"#;
    let out = replaced(source.as_bytes(), "satir-1", "Şafak ışık");
    assert_eq!(
        out,
        source.as_bytes(),
        "değişiklik yoksa bayt bayt aynı olmalı"
    );
}

#[test]
fn not_found_and_ambiguous_are_reported() {
    let source =
        br#"{"lines":[{"content_id":"satir-1","text":"a"},{"content_id":"satir-1","text":"b"}]}"#;
    assert_eq!(
        replace_line_text(source, "yok-boyle-satir", "x").expect("geçerli JSON"),
        ReplaceLineText::NotFound
    );
    assert_eq!(
        replace_line_text(source, "satir-1", "x").expect("geçerli JSON"),
        ReplaceLineText::Ambiguous(2)
    );
}

#[test]
fn broken_json_errors_and_input_is_untouched() {
    let cases: Vec<&[u8]> = vec![
        r#"{"lines":[{"content_id":"satir-1","text":"yarım}]}"#.as_bytes(), // unterminated string
        r#"{"a": 1} çöp"#.as_bytes(),                                       // trailing content
        r#"{"a": "kötü \x kaçış"}"#.as_bytes(),                             // invalid escape
        br#"{"a": [1,]}"#,                                                  // trailing comma
        br#""#,                                                             // empty input
        br#"{"a": 01}"#,                                                    // leading zero
    ];
    for case in cases {
        let before = case.to_vec();
        let err = replace_line_text(case, "satir-1", "yeni").expect_err("bozuk JSON hata vermeli");
        assert!(err.contains("JSON hatası"), "hata metni: {err}");
        assert_eq!(case, before.as_slice(), "girdi baytları değişmemeli");
    }
}

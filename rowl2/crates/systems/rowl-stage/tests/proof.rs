//! Every text is read in every language before a player does.
#![deny(unsafe_code)]

mod common;

use common::{Folder, id, object, project, scene};
use rowl_game::Files;
use rowl_stage::{Mistake, TextProblem, proofread};
use rowl_text::Problem;
use serde_json::{Value as Json, json};

fn content(name: &str) -> String {
    id(name).to_string()
}

/// A scene that says one line and asks one question.
fn game(line: &str, option: &str, prompt: &str) -> Folder {
    let lines = json!([{"content_id": content("line"), "text": line}]);
    let said = object(
        "a",
        "said",
        &[("dialogue", json!({"speaker": "Ann", "lines": lines}))],
    );
    let options = json!([{"id": content("option"), "content_id": content("answer"),
        "text": option, "to": content("a"), "when": "gold > 2", "if_false": "locked",
        "locked_hint": "no <b>gold"}]);
    let asked = json!({"prompt": prompt, "options": options});
    let asked = object("a", "asked", &[("choice", asked)]);
    let folder = project("proof", vec![scene("a", &[said, asked], &[])]);
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [{"id": content("gold"), "name": "gold",
            "type": "int", "default": 0, "scope": "game"}]}),
    );
    folder
}

fn translate(folder: &Folder, language: &str, entries: Json) {
    let file = json!({"format": "rowl.locale/1", "locale": language, "entries": entries});
    folder.write(&format!("locales/{language}.json"), file);
}

fn read(folder: &Folder) -> Vec<TextProblem> {
    proofread(&Files::open(&folder.0).unwrap()).unwrap()
}

fn tag(language: &str, text: &str, problem: Problem, piece: &str) -> TextProblem {
    TextProblem {
        scene: Some(id("a")),
        text: (!text.is_empty()).then(|| id(text)),
        language: language.to_owned(),
        what: Mistake::Tag(problem, piece.to_owned()),
    }
}

#[test]
fn wrong_tags_are_found_wherever_they_are() {
    let folder = game("You have {gold} <sice=3>coins", "{silver}", "<b>Buy?</b>");
    let expected = [
        tag("", "line", Problem::Unknown, "<sice=3>"),
        tag("", "answer", Problem::Variable, "{silver}"),
        tag("", "", Problem::Unclosed, "<b>"),
    ];
    assert_eq!(read(&folder), expected);
    let told = expected[0].to_string();
    assert_eq!(told, "<sice=3>: there is no such tag");
}

#[test]
fn every_language_is_read() {
    let folder = game("Hello", "Yes", "");
    translate(&folder, "en", json!({}));
    let turkish = json!({content("line"): {"text": "<b>Selam</b>", "speaker": "漢"},
        content("answer"): {"text": "<size=x>Evet 字</size>"}});
    translate(&folder, "tr", turkish);
    let found = read(&folder);
    let hint = |language| tag(language, "", Problem::Unclosed, "<b>");
    let letters = TextProblem {
        scene: Some(id("a")),
        text: Some(id("answer")),
        language: "tr".to_owned(),
        what: Mistake::Letters(['字', '漢'].into()),
    };
    let told = letters.to_string();
    assert_eq!(told, "no font has 字 漢; put one in assets/fonts (tr)");
    assert_eq!(found[0], hint("en"));
    assert_eq!(found[1], tag("tr", "answer", Problem::Value, "<size=x>"));
    assert!(found.contains(&hint("tr")));
    assert_eq!(found.last(), Some(&letters));
}

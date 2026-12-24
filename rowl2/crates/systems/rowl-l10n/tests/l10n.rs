//! Languages, what stands in for missing texts, and words that depend on numbers.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_l10n::{Languages, check, say, tag};
use rowl_schema::{Document, Locale, ProjectSet};
use rowl_util::Id;
use serde_json::{Value, json};

fn id(number: u8) -> Id {
    format!("00000000-0000-4000-8000-0000000000{number:02}")
        .parse()
        .unwrap()
}

fn locale(language: &str, entries: &[(u8, Value)], words: Value) -> Value {
    let entries: BTreeMap<String, &Value> = entries
        .iter()
        .map(|(number, entry)| (id(*number).to_string(), entry))
        .collect();
    json!({"format": "rowl.locale/1", "locale": language, "entries": entries, "words": words})
}

fn project(languages: &[&str], locales: &[Value]) -> ProjectSet {
    let info = json!({"format": "rowl.project/1", "id": id(99).to_string(), "name": "x",
        "version": "1", "start_scene": null, "resolution": [1280, 720], "revision": 0,
        "languages": languages});
    let mut files = BTreeMap::from([(
        "project.rowl.json".to_owned(),
        info.to_string().into_bytes(),
    )]);
    for locale in locales {
        let name = locale["locale"].as_str().unwrap();
        files.insert(
            format!("locales/{name}.json"),
            locale.to_string().into_bytes(),
        );
    }
    ProjectSet::load(
        files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    )
}

fn none(_: &str) -> Option<String> {
    None
}

#[test]
fn languages_are_written_in_one_way() {
    for (from, to) in [
        ("tr", Some("tr")),
        ("pt_br.UTF-8", Some("pt-BR")),
        ("sr_RS@latin", Some("sr-RS")),
        ("ZH-hant-tw", Some("zh-Hant-TW")),
        ("C", None),
        ("POSIX", None),
        ("", None),
        ("?", None),
        ("und", None),
    ] {
        assert_eq!(tag(from).as_deref(), to, "{from}");
    }
}

#[test]
fn the_best_language_is_found() {
    let files = ["pt-BR", "de", "zh-Hant", "qq"].map(|name| locale(name, &[], json!({})));
    let set = project(&["tr", "de", "pt-BR", "fr", "zh-Hant", "de", "?"], &files);
    let languages = Languages::new(&set, []);
    // No texts for `fr`, and `qq` is not on the list.
    let all: Vec<_> = languages.all().collect();
    let expected = [
        ("tr", "Türkçe"),
        ("de", "Deutsch"),
        ("pt-BR", "Português (Brasil)"),
        ("zh-Hant", "繁體中文"),
    ];
    assert_eq!(all, expected);
    for (wanted, best) in [
        (&["de-AT"][..], "de"),
        (&["fr", "pt-PT", "de"], "pt-BR"),
        (&["zh-Hant-TW"], "zh-Hant"),
        (&["fr"], "tr"),
        (&[], "tr"),
        (&["", "C", "de_DE.UTF-8"], "de"),
    ] {
        assert_eq!(languages.best(wanted.iter().copied()), best, "{wanted:?}");
    }
    // Who lists none has all.
    let languages = Languages::new(&project(&[], &files), []);
    let all: Vec<_> = languages.all().collect();
    assert_eq!((all.len(), all[2]), (4, ("qq", "qq")));
    assert_eq!(Languages::default().best(["de"]), "");
}

#[test]
fn two_of_one_language_look_different() {
    let mut files = ["en", "en-GB", "en-US"].map(|name| locale(name, &[], json!({})));
    files[1]["name"] = json!("British");
    let languages = Languages::new(&project(&["en", "en-GB", "en-US"], &files), []);
    let names: Vec<_> = languages.all().map(|(_, name)| name).collect();
    assert_eq!(names, ["English", "British", "en-US"]);
}

#[test]
fn missing_texts_come_from_elsewhere() {
    let files = [
        locale(
            "de-AT",
            &[(1, json!({"text": "Servus"}))],
            json!({"start": "Los"}),
        ),
        locale(
            "de",
            &[
                (1, json!({"text": "Hallo"})),
                (
                    2,
                    json!({"text": "Tür", "speaker": "Wirt", "alt_text": "Eine Tür"}),
                ),
                (3, json!({"text": " "})),
            ],
            json!({"start": "Anfang", "quit": "Ende", "no": ""}),
        ),
        locale(
            "tr",
            &[(3, json!({"text": "Üç"}))],
            json!({"mine": "Benim"}),
        ),
    ];
    let own = [
        json!({"start": "New game", "quit": "Quit", "no": "No", "load": "Load"}),
        json!({"start": "Yeni oyun", "no": "Hayır"}),
    ];
    let own = ["en", "tr"].iter().zip(own).map(|(name, words)| {
        Locale::from_json(locale(name, &[], words).to_string().as_bytes()).unwrap()
    });
    let own: Vec<Locale> = own.collect();
    let set = project(&["tr", "de-AT"], &files);
    let languages = Languages::new(&set, &own);
    let catalog = languages.catalog("de-AT");
    let text = |number: u8| catalog.text(Some(id(number)), "own", &none).into_owned();
    assert_eq!([1, 2, 3, 4].map(text), ["Servus", "Tür", "Üç", "own"]);
    assert_eq!(catalog.text(None, "own", &none), "own");
    assert_eq!(catalog.speaker(Some(id(2)), &none).as_deref(), Some("Wirt"));
    assert_eq!(catalog.speaker(Some(id(1)), &none), None);
    assert_eq!(
        catalog.alt_text(Some(id(2)), &none).as_deref(),
        Some("Eine Tür")
    );
    assert!(catalog.known(id(3)) == Some(("tr", "Üç")) && catalog.known(id(4)).is_none());
    assert_eq!(catalog.language(), "de-AT");
    let words = catalog.words();
    let expected = [
        ("load", "Load"),
        ("mine", "Benim"),
        ("no", "Hayır"),
        ("quit", "Ende"),
        ("start", "Los"),
    ];
    assert_eq!(words, BTreeMap::from(expected));
    assert_eq!(languages.catalog("tr").words()["start"], "Yeni oyun");
    // A game without languages has the words of the program.
    let nothing = Languages::new(&project(&[], &[]), &own);
    assert_eq!(
        nothing.catalog(nothing.best(["de"])).words()["start"],
        "New game"
    );
}

#[test]
fn words_depend_on_numbers() {
    let coins = "{ $coins ->\n    [0] nothing\n    [one] a coin\n   *[other] <b>{$coins}</b> of {place}\n}!";
    let with = |language: &str, text: &str, value: &str| {
        say(language, text, &|name| {
            (name == "coins").then(|| value.to_owned())
        })
        .into_owned()
    };
    assert_eq!(with("en", coins, "0"), "nothing!");
    assert_eq!(with("en", coins, "1"), "a coin!");
    assert_eq!(with("en-GB", coins, "1"), "a coin!");
    assert_eq!(with("en", coins, "2"), "<b>{coins}</b> of {place}!");
    assert_eq!(with("en", coins, "rich"), "<b>{coins}</b> of {place}!");
    assert_eq!(say("en", coins, &none), "<b>{coins}</b> of {place}!");
    let polish = "{ $coins -> [one] moneta [few] monety [many] monet *[other] monety }";
    let polish = ["1", "2", "5", "12", "22", "-1", "1.5"].map(|value| with("pl", polish, value));
    assert_eq!(
        polish,
        [
            "moneta", "monety", "monet", "monet", "monety", "moneta", "monety"
        ]
    );
    let who = "{ $coins -> [female] she *[male] he }";
    assert_eq!(
        [with("en", who, "female"), with("en", who, "")],
        ["she", "he"]
    );
    assert_eq!(
        with(
            "en",
            "{ NUMBER($coins) -> [one] a *[other] b } {\"{\"} {$coins}",
            "1"
        ),
        "a { {coins}"
    );
    let within =
        "{ $coins -> [one] x(1) { $who -> [a] A *[b] B } *[other] { $coins -> *[x] y } z}.";
    assert_eq!(with("en", within, "1"), "x(1) B.");
    assert_eq!(with("en", within, "3"), "y z.");
    let vip = "{ $coins -> [one] Win [VIP] *[other] Win {$coins} }";
    assert_eq!(with("en", vip, "1"), "Win [VIP]");
    let last = "{ $coins -> [one] one [1] last *[other] more }";
    assert_eq!(with("en", last, "1"), "last");
    let quoted = "{ $coins -> [one] {\"}\"} \"*[other] ok }";
    assert_eq!(
        [with("en", quoted, "1"), with("en", quoted, "2")],
        ["} \"", "ok"]
    );
    assert_eq!(
        with("en", "{ NUMBER($coins) -> [one] a *[other] b }", "1"),
        "a"
    );
    // A language nobody knows has no rules, but numbers are numbers.
    assert_eq!(with("qq", coins, "0"), "nothing!");
}

#[test]
fn other_texts_are_left_alone() {
    let deep = "{ ".repeat(5000) + "$x";
    for text in [
        "",
        "plain",
        "{name} {",
        "\n  {a b} [x] ",
        "costs $5",
        "{ $x -> }",
        "{ $x",
        &deep,
    ] {
        assert_eq!(say("en", text, &none), text);
    }
    assert_eq!(check("{name} {"), None);
    assert_eq!(check("{ $x }"), None);
    assert!(check("{ $x -> [one] a }").is_some());
    assert!(check(&deep).is_some());
}

#[test]
fn one_slip_does_not_take_the_language_away() {
    let mut file = locale(
        "de",
        &[(1, json!({"text": "Ja"})), (2, json!({"text": 5}))],
        json!({"a": 1, "b": "B"}),
    );
    file["entries"]["no id"] = json!({"text": "x"});
    let set = project(&["tr", "de"], &[file]);
    let codes = set
        .problems()
        .iter()
        .map(|problem| problem.code().to_string());
    assert_eq!(
        codes
            .filter(|code| code == "schema.bad_translation")
            .count(),
        3
    );
    let catalog = Languages::new(&set, []).catalog("de");
    assert_eq!(catalog.text(Some(id(1)), "", &none), "Ja");
    assert_eq!(catalog.text(Some(id(2)), "two", &none), "two");
    assert_eq!(catalog.words(), BTreeMap::from([("b", "B")]));
}

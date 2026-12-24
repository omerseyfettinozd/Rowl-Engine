//! Which mods go together, and what a broken one does.
#![deny(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use rowl_mods::{
    API, Change, Manifest, Mistake, Overlap, Permission, Why, changes, overlaps, resolve,
};
use rowl_schema::SavedMod;
use rowl_util::Id;
use serde_json::{Value, json};

fn game() -> Id {
    "018f0000-0000-7000-8000-000000000001".parse().unwrap()
}

fn read(json: &Value) -> Result<Manifest, Vec<Mistake>> {
    Manifest::from_json(json.to_string().as_bytes())
}

/// A mod with these fields besides the usual ones.
fn one(id: &str, more: Value) -> Manifest {
    let mut all = json!({"id": id, "version": "1.0.0", "rowl_api": "^1.0"});
    let Value::Object(more) = more else {
        panic!("no object")
    };
    all.as_object_mut().unwrap().extend(more);
    read(&all).unwrap()
}

fn ids(all: &[&str]) -> Vec<String> {
    all.iter().map(|id| (*id).to_owned()).collect()
}

fn need(id: &str, version: &str) -> Value {
    json!({"id": id, "version": version})
}

/// The order, and the codes of what is off.
fn solved(there: &[Manifest], wanted: &[&str]) -> (Vec<String>, Vec<(String, Vec<&'static str>)>) {
    let result = resolve(there, &ids(wanted), game());
    let codes = |why: &Vec<Why>| why.iter().map(Why::code).collect();
    let off = result.off.iter().map(|(id, why)| (id.clone(), codes(why)));
    (result.order.clone(), off.collect())
}

fn off(id: &str, codes: &[&'static str]) -> (String, Vec<&'static str>) {
    (id.to_owned(), codes.to_vec())
}

#[test]
fn needs_decide_before_the_player_does() {
    let chain = [
        one("a.core", json!({})),
        one("b.addon", json!({"depends": [need("a.core", "^1")]})),
        one(
            "c.extra",
            json!({"depends": [need("b.addon", ">=1.0, <2")]}),
        ),
        one("d.free", json!({})),
        one("e.first", json!({"load_before": ["d.free"]})),
        one("f.last", json!({"load_after": ["e.first", "x.gone"]})),
    ];
    let (order, closed) = solved(&chain, &["c.extra", "b.addon", "a.core"]);
    assert_eq!(order, ["a.core", "b.addon", "c.extra"]);
    assert!(closed.is_empty());
    let (order, _) = solved(&chain, &["f.last", "d.free", "a.core", "e.first"]);
    assert_eq!(order, ["a.core", "e.first", "f.last", "d.free"]);
    // Twice in the list is once.
    assert_eq!(
        solved(&chain, &["d.free", "a.core", "d.free"]).0,
        ["d.free", "a.core"]
    );

    let (order, closed) = solved(&chain, &["b.addon", "c.extra", "d.free"]);
    assert_eq!(order, ["d.free"]);
    assert_eq!(
        closed,
        [off("b.addon", &["mod.needs"]), off("c.extra", &["mod.off"])]
    );
    let why = resolve(&chain, &ids(&["b.addon"]), game()).off["b.addon"].clone();
    let (id, wants) = ("a.core".to_owned(), "^1".to_owned());
    assert_eq!(why, [Why::Needs { id, wants }]);
    assert_eq!(
        solved(&chain, &["x.gone"]).1,
        [off("x.gone", &["mod.gone"])]
    );
}

#[test]
fn versions_have_to_fit() {
    let mut core = one("a.core", json!({}));
    core.version = "2.1.0".parse().unwrap();
    let theme = json!({"id": "a.core", "version": "^1", "optional": true});
    let there = [
        core,
        one("b.addon", json!({"depends": [need("a.core", "^1")]})),
        one("c.maybe", json!({"depends": [theme]})),
        one("d.new", json!({"rowl_api": "^2.0"})),
        one("e.own", json!({"game": game()})),
        one(
            "f.other",
            json!({"game": "018f0000-0000-7000-8000-000000000002"}),
        ),
    ];
    assert_eq!(solved(&there, &["c.maybe"]).0, ["c.maybe"]);
    let all = ["a.core", "b.addon", "c.maybe", "d.new", "e.own", "f.other"];
    let (order, closed) = solved(&there, &all);
    assert_eq!(order, ["a.core", "e.own"]);
    let wanted = [
        off("b.addon", &["mod.version"]),
        off("c.maybe", &["mod.version"]),
        off("d.new", &["mod.api"]),
        off("f.other", &["mod.other_game"]),
    ];
    assert_eq!(closed, wanted);
    assert!(API.parse::<semver::Version>().is_ok());
}

#[test]
fn two_that_do_not_go_together_are_both_off() {
    let there = [
        one(
            "p.red",
            json!({"conflicts": [need("q.blue", "*"), need("p.red", "*")]}),
        ),
        one("q.blue", json!({})),
        one("r.fan", json!({"depends": [need("q.blue", "*")]})),
        one("s.old", json!({"conflicts": [need("q.blue", "<1")]})),
    ];
    let (order, closed) = solved(&there, &["p.red", "q.blue", "r.fan", "s.old"]);
    assert_eq!(order, ["s.old"]);
    let wanted = [
        off("p.red", &["mod.conflict"]),
        off("q.blue", &["mod.conflict"]),
        off("r.fan", &["mod.off"]),
    ];
    assert_eq!(closed, wanted);
    assert_eq!(solved(&there, &["p.red"]).0, ["p.red"]);

    let twice = [one("a.x", json!({})), one("a.x", json!({}))];
    assert_eq!(
        solved(&twice, &["a.x"]),
        (Vec::new(), vec![off("a.x", &["mod.twice"])])
    );
}

#[test]
fn a_circle_is_off_and_the_others_are_not() {
    let there = [
        one("a.one", json!({"load_after": ["b.two"]})),
        one("b.two", json!({"load_after": ["a.one"]})),
        one("c.free", json!({"load_after": ["c.free"]})),
        one("d.needs", json!({"depends": [need("e.back", "*")]})),
        one("e.back", json!({"depends": [need("d.needs", "*")]})),
        one("f.waits", json!({"load_after": ["b.two"]})),
        one("g.needs", json!({"depends": [need("a.one", "*")]})),
    ];
    // Only those that are in it: one just wants to come later, and one needs what is off now.
    let (order, closed) = solved(&there, &["f.waits", "a.one", "g.needs", "b.two"]);
    assert_eq!(order, ["f.waits"]);
    let circle = ["mod.circle"];
    let wanted = [
        off("a.one", &circle),
        off("b.two", &circle),
        off("g.needs", &["mod.off"]),
    ];
    assert_eq!(closed, wanted);
    let (order, closed) = solved(&there, &["a.one", "b.two", "c.free"]);
    assert_eq!(order, ["c.free"]);
    assert_eq!(closed, [off("a.one", &circle), off("b.two", &circle)]);
    assert_eq!(solved(&there, &["d.needs", "e.back"]).0.len(), 0);
    // It ends although each of them closes the other.
    let gone = one(
        "e.back",
        json!({"depends": [need("d.needs", "*"), need("x.gone", "*")]}),
    );
    let there = [there[3].clone(), gone];
    let (_, closed) = solved(&there, &["d.needs", "e.back"]);
    let wanted = [
        off("d.needs", &["mod.off"]),
        off("e.back", &["mod.needs", "mod.off"]),
    ];
    assert_eq!(closed, wanted);
}

#[test]
fn every_mistake_of_a_manifest_is_told() {
    let full = json!({"id": "ayse.sonlar", "version": "1.2.0", "rowl_api": "^1", "game": game(),
        "name": {"tr": "Yeni Sonlar", "en": "New Endings", "de": " "}, "about": {"en": "Two more."},
        "author": "Ayşe", "permissions": ["persistent_vars"], "script": "scripts/main.luau",
        "from_the_future": {"x": 1}});
    let one = read(&full).unwrap();
    assert_eq!(
        one.permissions,
        BTreeSet::from([Permission::PersistentVars])
    );
    assert_eq!(one.script.as_deref(), Some("scripts/main.luau"));
    let title = |languages: &[&str]| one.title(&ids(languages)).to_owned();
    assert_eq!(title(&["tr-TR"]), "Yeni Sonlar");
    assert_eq!(title(&["de", "tr"]), "Yeni Sonlar");
    assert_eq!(title(&["fr"]), "New Endings");
    assert_eq!(one.text(&ids(&["tr"])), "Two more.");
    assert_eq!(self::one("a.b", json!({})).title(&[]), "a.b");

    let wrong = json!({"id": "rowl.fake", "version": 1, "depends": [{"id": "a.b", "version": "new"}],
        "load_after": ["No Id"], "permissions": ["network"], "script": "../main.luau"});
    let fields = [
        "id",
        "version",
        "rowl_api",
        "depends",
        "load_after",
        "script",
    ]
    .map(Mistake::Field);
    let mut wanted = fields.to_vec();
    wanted.push(Mistake::Permission("network".to_owned()));
    assert_eq!(read(&wrong).unwrap_err(), wanted);
    for id in [
        "game.x",
        "solo",
        "",
        "a..b",
        &format!("a.{}", "b".repeat(99)),
    ] {
        let all = json!({"id": id, "version": "1.0.0", "rowl_api": "1"});
        assert_eq!(read(&all).unwrap_err(), [Mistake::Field("id")], "{id}");
    }
    for path in ["a\\b.luau", "c:/x", "/x", "a//b", "a/./b"] {
        let all = json!({"id": "a.b", "version": "1.0.0", "rowl_api": "1", "script": path});
        assert_eq!(
            read(&all).unwrap_err(),
            [Mistake::Field("script")],
            "{path}"
        );
    }
    for text in ["", "[]", "{", "null"] {
        let wrong = Manifest::from_json(text.as_bytes()).unwrap_err();
        assert!(matches!(wrong[..], [Mistake::Json(_)]), "{text}");
    }
    let mistakes = [
        (Mistake::Json("end".to_owned()), "mod.json", "end"),
        (Mistake::Field("id"), "mod.field", "`id`"),
        (
            Mistake::Permission("root".to_owned()),
            "mod.permission",
            "`root`",
        ),
    ];
    for (mistake, code, says) in mistakes {
        assert_eq!(mistake.code(), code);
        assert!(mistake.to_string().contains(says), "{mistake}");
    }
    assert_eq!(
        self::one("a.c", json!({"load_after": vec!["a.b"; 1000]}))
            .load_after
            .len(),
        1000
    );
    let many = vec!["a.b"; 1001];
    let all = json!({"id": "a.c", "version": "1.0.0", "rowl_api": "1", "load_after": many});
    assert_eq!(read(&all).unwrap_err(), [Mistake::Field("load_after")]);
    assert!(
        Manifest::from_json(
            b"\xEF\xBB\xBF{\"id\":\"a.b\",\"version\":\"1.0.0\",\"rowl_api\":\"1\"}"
        )
        .is_ok()
    );
}

#[test]
fn the_last_one_wins_and_should_know_it() {
    let art = one("a.art", json!({}));
    let more = one("b.art", json!({}));
    let fix = one("c.fix", json!({"load_after": ["a.art"]}));
    let brings = |all: &[&str]| -> BTreeSet<String> { ids(all).into_iter().collect() };
    let order = [
        (&art, brings(&["scene", "picture", "own"])),
        (&more, brings(&["scene"])),
        (&fix, brings(&["picture"])),
    ];
    let overlap = |what: &str, winner: &str, hidden: &str, meant| Overlap {
        what: what.to_owned(),
        winner: winner.to_owned(),
        hidden: ids(&[hidden]),
        meant,
    };
    let wanted = [
        overlap("picture", "c.fix", "a.art", true),
        overlap("scene", "b.art", "a.art", false),
    ];
    assert_eq!(overlaps(&order), wanted);
    // It is meant when either of the two says so.
    let needs = one("d.art", json!({"depends": [need("a.art", "*")]}));
    let below = one("e.art", json!({"load_before": ["b.art"]}));
    let other = one("f.art", json!({"depends": [need("b.art", "*")]}));
    for (lower, upper, meant) in [
        (&art, &needs, true),
        (&below, &more, true),
        (&art, &other, false),
    ] {
        let both = [(lower, brings(&["scene"])), (upper, brings(&["scene"]))];
        assert_eq!(overlaps(&both)[0].meant, meant, "{}", upper.id);
    }
}

#[test]
fn a_save_knows_its_mods() {
    let used = |id: &str, version: &str| SavedMod {
        id: id.to_owned(),
        version: version.to_owned(),
        extra: BTreeMap::new(),
    };
    let saved = [
        used("a.core", "1.3.0"),
        used("b.gone", "1.0.0"),
        used("c.same", "1.0.0"),
        used("d.odd", "?"),
        used("e.odd", "?"),
    ];
    let now = [
        used("f.new", "1.0.0"),
        used("a.core", "2.0.0"),
        used("c.same", "1.9.0"),
        used("d.odd", "?"),
        used("e.odd", "!"),
    ];
    let other = |was: &SavedMod, now: &str| Change::Other {
        was: was.clone(),
        now: now.to_owned(),
    };
    let wanted = [
        other(&saved[0], "2.0.0"),
        Change::Gone(saved[1].clone()),
        other(&saved[4], "!"),
        Change::New(now[0].clone()),
    ];
    assert_eq!(changes(&saved, &now), wanted);
    assert!(changes(&now, &now).is_empty());
}

#[test]
fn a_thousand_mods_are_no_trouble() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut dice = |sides: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % sides as u64).unwrap()
    };
    let mut all = Vec::new();
    for at in 0..1000 {
        let count = if at > 0 { dice(4) } else { 0 };
        let needs = (0..count).map(|_| need(&format!("m.m{}", dice(at)), "^1"));
        let needs: Vec<_> = needs.collect();
        all.push(one(&format!("m.m{at}"), json!({"depends": needs})));
    }
    let wanted: Vec<String> = all.iter().rev().map(|one| one.id.clone()).collect();
    let result = resolve(&all, &wanted, game());
    assert!(result.off.is_empty());
    assert_eq!(result.order.len(), 1000);
    let place = |id: &str| result.order.iter().position(|one| one == id).unwrap();
    for one in &all {
        let after = place(&one.id);
        assert!(one.depends.iter().all(|need| place(&need.id) < after));
    }
    assert_eq!(resolve(&all, &wanted, game()), result);
}

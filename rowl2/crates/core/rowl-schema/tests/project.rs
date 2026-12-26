//! Contract tests for the project file formats.
#![deny(unsafe_code)]

use std::fs;
use std::path::Path;

use rowl_schema::{
    Chapter, ComponentType, DocError, Document, Kind, Locale, Project, ProjectFile, ProjectSet,
    Redirects, Scene, Theme, Value, VarType, Variables, kind_of_path,
};
use rowl_util::{Coded, Id};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/projects/minimal")
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(&p, base, out);
        } else {
            let rel = p
                .strip_prefix(base)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            out.push((rel, fs::read(&p).unwrap()));
        }
    }
}

fn files() -> Vec<(String, Vec<u8>)> {
    let mut v = Vec::new();
    walk(&root(), &root(), &mut v);
    v.sort();
    v
}

fn load(files: &[(String, Vec<u8>)]) -> ProjectSet {
    ProjectSet::load(files.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
}

/// Loads the sample with one text replacement and returns `(path, code)` of every problem.
#[track_caller]
fn broken(path: &str, from: &str, to: &str) -> Vec<(String, String)> {
    let mut f = files();
    let file = f.iter_mut().find(|(p, _)| p == path).unwrap();
    let text = String::from_utf8(file.1.clone()).unwrap();
    assert!(text.contains(from), "{from:?} is not in {path}");
    file.1 = text.replacen(from, to, 1).into_bytes();
    problems(&load(&f))
}

fn problems(set: &ProjectSet) -> Vec<(String, String)> {
    set.problems()
        .iter()
        .map(|p| (p.path().to_owned(), p.code().to_string()))
        .collect()
}

fn one(path: &str, code: &str) -> Vec<(String, String)> {
    vec![(path.to_owned(), code.to_owned())]
}

const SCENE: &str = "chapters/01-sabah/yol-ayrimi.scene.json";
const MEADOW: &str = "chapters/01-sabah/cayir.scene.json";

#[test]
fn sample_opens_without_problems_and_is_canonical() {
    let f = files();
    let set = load(&f);
    assert_eq!(problems(&set), []);
    assert_eq!(set.files().count(), f.len());
    let mut kinds: Vec<Kind> = Vec::new();
    for (path, bytes) in &f {
        let kind = kind_of_path(path).unwrap();
        let text = std::str::from_utf8(bytes).unwrap();
        assert!(
            text.contains(&format!("\"format\": \"rowl.{}/1\"", kind.name())),
            "{path}"
        );
        let doc = ProjectFile::from_json(kind, bytes).unwrap();
        assert_eq!(String::from_utf8(doc.to_json()).unwrap(), text, "{path}");
        assert_eq!(set.file(path), Some(&doc));
        kinds.push(kind);
    }
    for k in Kind::ALL {
        // The player's game writes these two; they are never part of a project.
        let of_player = matches!(k, Kind::Save | Kind::Profile);
        assert_ne!(kinds.contains(k), of_player, "{k:?}");
        assert_eq!(k.version(), 1);
    }
    let p = set.project().unwrap();
    assert_eq!(
        (p.name.as_str(), p.resolution, p.revision),
        ("Minimal", [1920, 1080], 1)
    );
    let s = set.scene(p.start_scene.unwrap()).unwrap();
    assert_eq!(s.title, "Yol Ayrımı");
    assert_eq!(s.objects[1].parent, Some(s.objects[0].id));
    assert_eq!(s.objects[0].components[1].type_name.as_str(), "rowl.sprite");
    assert_eq!(s.flow.next[0].when.as_deref(), Some("gold >= 10"));
    assert_eq!(set.path_of(s.id), Some(SCENE));
    assert_eq!(set.chapter(s.chapter).unwrap().title, "Sabah");
}

#[test]
fn paths_decide_the_kind() {
    for (p, k) in [
        ("project.rowl.json", Kind::Project),
        ("chapters/a/chapter.json", Kind::Chapter),
        ("chapters/a/b.scene.json", Kind::Scene),
        ("locales/pt-BR.json", Kind::Locale),
        ("extras/music-room.json", Kind::MusicRoom),
        ("extras/endings.json", Kind::Endings),
        (".rowl-editor/layout.json", Kind::EditorLayout),
    ] {
        assert_eq!(kind_of_path(p), Some(k), "{p}");
    }
    for p in [
        "",
        "x.json",
        "a/project.rowl.json",
        "chapters//chapter.json",
        "chapters/../a.scene.json",
        "chapters/chapter.json",
        "chapters/a/b/c.scene.json",
        "chapters/a/.scene.json",
        "characters/a.style.json",
        "scripts/a.luau",
        "assets/a.scene.json",
        "locales/a/b.json",
        "locales/.json",
        "ui/x.json",
    ] {
        assert_eq!(kind_of_path(p), None, "{p}");
    }
}

#[test]
fn unknown_fields_survive() {
    let text = String::from_utf8(fs::read(root().join(SCENE)).unwrap()).unwrap();
    let text = text
        .replacen(
            "\"title\"",
            "\"x_new\": {\"b\": [1, 2.0, null], \"a\": 18446744073709551615},\n\"title\"",
            1,
        )
        .replacen(
            "\"name\": \"Arka plan\"",
            "\"name\": \"Arka plan\", \"x_obj\": true",
            1,
        )
        .replacen("\"when\": null", "\"when\": null, \"x_edge\": \"é\"", 1);
    let s = Scene::from_json(text.as_bytes()).unwrap();
    assert_eq!(s.objects[0].extra.get("x_obj"), Some(&Value::Bool(true)));
    let out = s.to_json();
    let again = Scene::from_json(&out).unwrap();
    assert_eq!(again, s);
    assert_eq!(again.to_json(), out);
    let out = String::from_utf8(out).unwrap();
    for part in ["\"x_edge\": \"é\"", "2.0", "18446744073709551615"] {
        assert!(out.contains(part), "{part} is lost in {out}");
    }
}

#[test]
fn bad_documents_have_exact_errors() {
    let ok = r#"{"format":"rowl.chapter/1","id":"3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b","title":"a","start_scene":null,"order":0}"#;
    assert_eq!(Chapter::from_json(ok.as_bytes()).unwrap().title, "a");
    let bom = format!("\u{feff}{ok}");
    assert!(
        Chapter::from_json(bom.as_bytes()).is_ok(),
        "a UTF-8 BOM is accepted"
    );
    let case = |from: &str, to: &str, code: &str| {
        assert!(ok.contains(from));
        let e = Chapter::from_json(ok.replacen(from, to, 1).as_bytes()).unwrap_err();
        assert_eq!(e.code().as_str(), code, "{to}: {e}");
        e
    };
    case("{", "", "schema.syntax");
    case("}", "", "schema.syntax");
    case("}", "} x", "schema.syntax");
    case("rowl.chapter/1", "rowl.scene/1", "schema.wrong_kind");
    case("rowl.chapter/1", "rowl.chapter/0", "schema.bad_format");
    case("rowl.chapter/1", "rowl.chapter/01", "schema.bad_format");
    case("rowl.chapter/1", "chapter/1", "schema.bad_format");
    case(
        "rowl.chapter/1",
        "rowl.chapter/99999999999",
        "schema.bad_format",
    );
    case("\"format\":\"rowl.chapter/1\",", "", "schema.bad_format");
    let e = case("rowl.chapter/1", "rowl.chapter/2", "schema.newer_version");
    assert!(matches!(
        e,
        DocError::NewerVersion {
            found: 2,
            supported: 1
        }
    ));
    case("3f9c2e8a", "zzzz", "schema.invalid");
    case("\"order\":0", "\"order\":\"0\"", "schema.invalid");
    case("\"order\":0", "\"order\":0,\"order\":1", "schema.invalid");
    case(
        "\"order\":0",
        "\"order\":0,\"x\":{\"a\":1,\"a\":2}",
        "schema.invalid",
    );
    case("\"title\":\"a\",", "", "schema.invalid");
    // Newer files may change any field, so the version is reported before other problems.
    let e = Chapter::from_json(br#"{"title":5,"format":"rowl.chapter/7"}"#).unwrap_err();
    assert_eq!(e.code().as_str(), "schema.newer_version");
    let e =
        Chapter::from_json(b"{\n  \"format\": \"rowl.chapter/1\",\n  \"id\": 5\n}").unwrap_err();
    assert!(e.to_string().contains("line 3"), "{e}");
    let deep = "[".repeat(100_000);
    for bad in [b"" as &[u8], b"\xff\xfe", b"[]", b"null", deep.as_bytes()] {
        assert!(Chapter::from_json(bad).is_err());
    }
}

#[test]
fn numbers_and_types() {
    let v = |s: &str| serde_json::from_str::<Value>(s);
    assert_eq!(v("1").unwrap(), Value::Int(1));
    assert_eq!(v("1.0").unwrap(), Value::Float(1.0));
    assert!(v("1e999").is_err());
    assert_eq!(
        serde_json::to_string(&v("-9223372036854775808").unwrap()).unwrap(),
        "-9223372036854775808"
    );
    assert_eq!(
        serde_json::to_string(&Value::Float(f64::NAN)).unwrap(),
        "null"
    );
    for t in [
        "bool",
        "int",
        "float",
        "string",
        "list<int>",
        "map<string,list<bool>>",
        "list<map<string,string>>",
    ] {
        assert_eq!(t.parse::<VarType>().unwrap().to_string(), t);
    }
    let deep = "list<".repeat(50_000);
    for t in [
        "",
        "Int",
        "list",
        "list<>",
        "list<int",
        "list<int>>",
        "map<int,int>",
        "map<string, int>",
        "list<x>",
        &deep,
    ] {
        assert!(t.parse::<VarType>().is_err(), "{t:.40}");
    }
    let t: VarType = "map<string,list<float>>".parse().unwrap();
    assert!(
        t.accepts(&v(r#"{"a":[1.5,2]}"#).unwrap()),
        "an int is a valid float"
    );
    assert!(!t.accepts(&v(r#"{"a":["1"]}"#).unwrap()));
    assert!(
        !"int"
            .parse::<VarType>()
            .unwrap()
            .accepts(&Value::Float(1.0))
    );
    let loc = Locale::from_json(&fs::read(root().join("locales/tr.json")).unwrap()).unwrap();
    assert_eq!(loc.entries.values().next().unwrap().text, "Günaydın");
}

#[test]
fn links_and_ids_are_checked_across_files() {
    let id =
        |n| Id::legacy_node("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap(), n).to_string();
    let (s1, s2) = (id(1), id(2));
    let gone = id(77);
    let set = load(&files());
    let s = set.scene(s1.parse().unwrap()).unwrap();
    let (o1, o2, ch) = (
        s.objects[0].id.to_string(),
        s.objects[1].id.to_string(),
        s.chapter.to_string(),
    );

    assert_eq!(
        broken("project.rowl.json", &s1, &gone),
        one("project.rowl.json", "schema.missing_target")
    );
    assert_eq!(
        broken("chapters/01-sabah/chapter.json", &s1, &gone),
        one("chapters/01-sabah/chapter.json", "schema.missing_target")
    );
    assert_eq!(
        broken(MEADOW, &ch, &gone),
        one(MEADOW, "schema.missing_target")
    );
    assert_eq!(
        broken(
            SCENE,
            &format!("\"to\": \"{s2}\""),
            &format!("\"to\": \"{gone}\"")
        ),
        one(SCENE, "schema.missing_target")
    );
    assert_eq!(
        broken(
            SCENE,
            &format!("\"parent\": \"{o1}\""),
            &format!("\"parent\": \"{gone}\"")
        ),
        one(SCENE, "schema.missing_target")
    );
    assert_eq!(
        broken(SCENE, "\"parent\": null", &format!("\"parent\": \"{o2}\"")),
        one(SCENE, "schema.parent_cycle")
    );
    assert_eq!(
        broken(SCENE, "\"parent\": null", &format!("\"parent\": \"{o1}\"")),
        one(SCENE, "schema.parent_cycle")
    );
    assert_eq!(
        broken(
            SCENE,
            &format!("\"id\": \"{o2}\""),
            &format!("\"id\": \"{s2}\"")
        ),
        one(SCENE, "schema.duplicate_id")
    );
    assert_eq!(
        broken(
            "redirects.json",
            &format!(": \"{s2}\""),
            &format!(": \"{gone}\"")
        ),
        one("redirects.json", "schema.missing_target")
    );
    assert_eq!(
        broken("redirects.json", &id(9), &s1),
        one("redirects.json", "schema.redirect_shadows_scene")
    );
    let loop_ = format!(
        "{}\": \"{}\",\n    \"{}\": \"{}",
        id(9),
        id(8),
        id(8),
        id(9)
    );
    assert_eq!(
        broken("redirects.json", &format!("{}\": \"{s2}", id(9)), &loop_),
        one("redirects.json", "schema.redirect_cycle")
    );
    assert_eq!(
        broken("variables.json", "\"inventory\"", "\"gold\""),
        one("variables.json", "schema.duplicate_name")
    );
    assert_eq!(
        broken("variables.json", "\"default\": 0", "\"default\": \"0\""),
        one("variables.json", "schema.wrong_type")
    );
    assert_eq!(
        broken("variables.json", "\"gold\"", "\"2 gold\""),
        one("variables.json", "schema.bad_name")
    );
    assert_eq!(
        broken("locales/tr.json", "\"tr\"", "\"en\""),
        one("locales/tr.json", "schema.locale_mismatch")
    );
    assert_eq!(
        broken(SCENE, "rowl.sprite", "Sprite"),
        one(SCENE, "schema.invalid")
    );
    let twice = r#"rowl.sprite","data":{}},{"id":"00000000-0000-5000-8000-000000000001","type":"rowl.sprite"#;
    assert_eq!(
        broken(SCENE, "rowl.sprite", twice),
        one(SCENE, "schema.duplicate_component")
    );

    // A broken scene is one problem in its own file, not a missing target everywhere else.
    assert_eq!(broken(MEADOW, "{", ""), one(MEADOW, "schema.syntax"));
    let mut f = files();
    f.retain(|(p, _)| p != "project.rowl.json");
    f.push(("notes.txt".into(), b"free text".to_vec()));
    assert_eq!(
        problems(&load(&f)),
        one("project.rowl.json", "schema.missing_file")
    );
}

#[test]
fn redirects_resolve_to_a_live_scene() {
    let id = |n| Id::legacy_node("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap(), n);
    let set = load(&files());
    assert_eq!(set.resolve_scene(id(9)), Some(id(2)));
    assert_eq!(set.resolve_scene(id(1)), Some(id(1)));
    assert_eq!(set.resolve_scene(id(50)), None);
}

#[test]
fn random_damage_never_panics() {
    const NOISE: &[u8] = b"{}[]\",:0-9.eE\\u\x00\xff";
    let clean = files();
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % n as u64).unwrap()
    };
    for _ in 0..4000 {
        let mut f = clean.clone();
        let i = next(f.len());
        let b = &mut f[i].1;
        for _ in 0..=next(3) {
            let at = next(b.len());
            match next(4) {
                0 => b[at] = NOISE[next(NOISE.len())],
                1 => b.truncate(at.max(1)),
                2 => drop(b.remove(at)),
                _ => b.extend_from_within(at..),
            }
            if b.is_empty() {
                b.push(b'{');
            }
        }
        let set = load(&f);
        for (_, file) in set.files() {
            let out = file.to_json();
            assert_eq!(
                ProjectFile::from_json(file.kind(), &out).as_ref(),
                Ok(file),
                "{}",
                String::from_utf8_lossy(&out)
            );
        }
    }
}

#[test]
fn documents_can_be_built_in_code() {
    let p = Project::new("Yeni oyun");
    assert_eq!(
        (p.revision, p.start_scene, p.resolution),
        (0, None, [1920, 1080])
    );
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    assert_eq!(
        Variables::default().to_json(),
        b"{\n  \"format\": \"rowl.variables/1\",\n  \"variables\": []\n}\n"
    );
}

#[test]
fn numbers_survive_exactly() {
    let read = |x: &str| {
        let text = format!(r#"{{"format":"rowl.theme/1","x":{x}}}"#);
        Theme::from_json(text.as_bytes()).unwrap()
    };
    assert_eq!(read("-0.0"), read("0.0"));
    assert_eq!(read("-0.0").to_json(), read("0.0").to_json());
    for x in [
        "0.1",
        "123456789.12345679",
        "5e-324",
        "1.7976931348623157e308",
        "0.30000000000000004",
    ] {
        let theme = read(x);
        assert_eq!(theme.extra["x"], Value::Float(x.parse().unwrap()), "{x}");
        assert_eq!(Theme::from_json(&theme.to_json()).unwrap(), theme, "{x}");
    }
}

#[test]
fn a_repeated_key_is_reported_where_it_stands() {
    let head = "{\n\"format\": \"rowl.redirects/1\",\n";
    for body in [
        "\"a\": 1,\n\"a\": {\n\"b\": 2\n}}",
        "\"a\": {\"k\": 1,\n\"k\": {\n\"b\": 2\n}}}",
    ] {
        let error = Redirects::from_json(format!("{head}{body}").as_bytes()).unwrap_err();
        assert!(
            matches!(&error, DocError::Invalid { line: 4, message, .. } if message.contains("duplicate")),
            "{error}"
        );
    }
    let id = Id::new_v7();
    let twice = format!("{head}\"redirects\": {{\"{id}\": \"{id}\",\n\"{id}\": \"{id}\"}}}}");
    let error = Redirects::from_json(twice.as_bytes()).unwrap_err();
    assert!(
        matches!(error, DocError::Invalid { line: 4, .. }),
        "{error}"
    );
}

#[test]
fn known_fields_win_over_extra_ones() {
    let mut p = Project::new("doğru");
    p.extra.insert("name".into(), Value::Text("yanlış".into()));
    p.extra.insert("format".into(), Value::Null);
    p.extra.insert("x".into(), Value::Float(f64::INFINITY));
    let back = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(back.name, "doğru");
    assert_eq!(
        back.extra.into_iter().collect::<Vec<_>>(),
        [("x".to_owned(), Value::Null)]
    );
}

#[test]
fn optional_fields_are_written_only_when_set() {
    let text = |path: &str| String::from_utf8(fs::read(root().join(path)).unwrap()).unwrap();
    let variables = text("variables.json");
    assert_eq!(variables.matches("\"scope\"").count(), 1);
    let explicit = variables.replacen("\"default\": 0", "\"default\": 0, \"scope\": \"game\"", 1);
    assert_ne!(explicit, variables);
    let read = Variables::from_json(explicit.as_bytes()).unwrap();
    assert_eq!(String::from_utf8(read.to_json()).unwrap(), variables);
    let described =
        text("locales/tr.json").replacen("\"speaker\"", "\"alt_text\": \"a\", \"speaker\"", 1);
    let read = Locale::from_json(described.as_bytes()).unwrap();
    assert_eq!(Locale::from_json(&read.to_json()).unwrap(), read);
    assert_eq!(
        read.entries.values().next().unwrap().alt_text.as_deref(),
        Some("a")
    );
}

#[test]
fn type_names_have_exact_limits() {
    let c = |s: &str| s.parse::<ComponentType>().is_ok();
    assert!(c("a.b") && c("a.b.c.d.e.f.g.h") && c("yazar-1.mod_2.x9"));
    assert!(c(&format!("a.{}", "b".repeat(126))) && !c(&format!("a.{}", "b".repeat(127))));
    for bad in [
        "",
        "a",
        "a.",
        ".a",
        "a..b",
        "a.b.c.d.e.f.g.h.i",
        "a.1b",
        "A.b",
        "a.bC",
        "a.b c",
        "a.ş",
    ] {
        assert!(!c(bad), "{bad}");
    }
    assert_eq!("a.b".parse::<ComponentType>().unwrap().to_string(), "a.b");
    let nested =
        |n: usize| format!("{}int{}", "map<string,".repeat(n), ">".repeat(n)).parse::<VarType>();
    assert!(nested(8).is_ok());
    assert!(nested(9).unwrap_err().to_string().contains("deep"));
    let lists = |n: usize| format!("{}int{}", "list<".repeat(n), ">".repeat(n)).parse::<VarType>();
    assert!(lists(8).is_ok() && lists(9).is_err());
    let accepts = |t: &str, v: Value| t.parse::<VarType>().unwrap().accepts(&v);
    assert!(accepts("float", Value::UInt(u64::MAX)) && !accepts("int", Value::UInt(u64::MAX)));
    assert!(!accepts("float", Value::Float(f64::NAN)));
}

#[test]
fn variable_names_work_in_scripts() {
    for good in ["_gold", "Gold2", "g"] {
        assert_eq!(
            broken("variables.json", "\"gold\"", &format!("\"{good}\"")),
            []
        );
    }
    for bad in ["", "2gold", "go-ld", "altın", "end", "nil"] {
        assert_eq!(
            broken("variables.json", "\"gold\"", &format!("\"{bad}\"")),
            one("variables.json", "schema.bad_name"),
            "{bad}"
        );
    }
}

#[test]
fn redirect_chains_and_broken_chapters() {
    let id = |n| Id::legacy_node("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap(), n);
    let redirects = |pairs: &[(i64, i64)]| {
        let mut f = files();
        let r = Redirects {
            redirects: pairs.iter().map(|&(a, b)| (id(a), id(b))).collect(),
            ..Default::default()
        };
        f.iter_mut().find(|(p, _)| p == "redirects.json").unwrap().1 = r.to_json();
        load(&f)
    };
    let set = redirects(&[(10, 11), (11, 12), (12, 2), (20, 21), (21, 20), (30, 31)]);
    assert_eq!(
        [10, 12, 20, 30].map(|n| set.resolve_scene(id(n))),
        [Some(id(2)), Some(id(2)), None, None]
    );

    // An unreadable chapter does not make its scenes look lost.
    let chapter = "chapters/01-sabah/chapter.json";
    let mut f = files();
    f.iter_mut().find(|(p, _)| p == chapter).unwrap().1 =
        b"{\"format\": \"rowl.chapter/2\"}".to_vec();
    let set = load(&f);
    assert_eq!(problems(&set), one(chapter, "schema.newer_version"));
    let problem = &set.problems()[0];
    assert_eq!(problem.severity(), rowl_util::Severity::Fatal);
    assert!(problem.message().contains("newer"));
    let broken = Chapter::from_json(br#"{"format":"rowl.chapter/1","id":true}"#).unwrap_err();
    assert!(broken.to_string().contains("expected a string"), "{broken}");
}

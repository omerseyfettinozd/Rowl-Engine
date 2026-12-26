//! Brings the work of two people together, value by value.

use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{ProjectFile, kind_of_path};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};

use crate::ShareError;
use crate::error::Git;

/// What a value is known by in its list, so that both sides can add to it.
const NAMES: [&str; 2] = ["id", "content_id"];
/// How the editor looks is no reason to ask somebody.
const LOOK: &str = ".rowl-editor/layout.json";

/// What two people did to the same thing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Conflict {
    /// How an answer names it.
    pub key: String,
    /// The file in the project, as it is called here.
    pub file: String,
    /// The value in the file (`/objects/<id>/name`); empty if it is all of the file.
    pub path: String,
    /// The same way for people: names of fields, and of things in lists `=name`, `@type` or `#number`.
    pub trail: Vec<String>,
    /// What the thing in the file is called.
    pub title: String,
    /// What it was before; null if it was not there.
    pub base: Json,
    /// What it is here; null if it was taken away here.
    pub mine: Json,
    /// What it is there; null if it was taken away there.
    pub theirs: Json,
    /// Whether the content is no text, so that only its size is told.
    pub is_data: bool,
}

/// What somebody decided about a [`Conflict`].
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// As it is here.
    Mine,
    /// As it is there.
    Theirs,
    /// Something of both.
    Value(Json),
}

/// By [`Conflict::key`].
pub type Answers = BTreeMap<String, Answer>;

struct Work<'a> {
    file: String,
    title: String,
    answers: &'a Answers,
    conflicts: Vec<Conflict>,
    trail: Vec<String>,
}

fn name_of(value: &Json) -> Option<&str> {
    NAMES.iter().find_map(|name| value.get(name)?.as_str())
}

/// The things of a list by their names, if all of them have one.
fn named(list: &[Json]) -> Option<BTreeMap<&str, &Json>> {
    let mut all = BTreeMap::new();
    for value in list {
        if all.insert(name_of(value)?, value).is_some() {
            return None;
        }
    }
    Some(all)
}

/// What does not follow the others any more: everything but the longest part that is still in the
/// order it had.
fn moved<'a>(base: &BTreeMap<&str, usize>, list: &[&'a str]) -> BTreeSet<&'a str> {
    // For each length the last name of the part that ends earliest, and who is before whom.
    let (mut ends, mut before) = (Vec::<usize>::new(), Vec::new());
    for name in list {
        let place = ends.partition_point(|end| base.get(list[*end]) < base.get(name));
        before.push(place.checked_sub(1).map(|one| ends[one]));
        ends.truncate(place.max(ends.len()));
        match ends.get_mut(place) {
            Some(end) => *end = before.len() - 1,
            None => ends.push(before.len() - 1),
        }
    }
    let mut all: BTreeSet<&str> = list.iter().copied().collect();
    let mut next = ends.last().copied();
    while let Some(at) = next {
        all.remove(list[at]);
        next = before[at];
    }
    all
}

/// The names in the order of `mine`; what is only in `theirs` comes after what is before it there.
/// If only the other side moved something, its order counts. If both did, each move counts, and
/// mine for what both moved.
fn order<'a>(base: &BTreeMap<&str, usize>, mine: &[&'a str], theirs: &[&'a str]) -> Vec<&'a str> {
    let common = |list: &[&'a str], other: &[&'a str]| -> Vec<&'a str> {
        let other: BTreeSet<&str> = other.iter().copied().collect();
        let both = |name: &&str| base.contains_key(name) && other.contains(name);
        list.iter().copied().filter(both).collect()
    };
    let as_before = |list: &[&str]| list.is_sorted_by_key(|name| base.get(name));
    let (first, second) = match as_before(&common(mine, theirs)) {
        true => (theirs, mine),
        false => (mine, theirs),
    };
    let mut all = first.to_vec();
    let (here, there) = (common(mine, theirs), common(theirs, mine));
    if !as_before(&here) && !as_before(&there) {
        let (own, other) = (moved(base, &here), moved(base, &there));
        // It goes behind what it is behind there, unless that is somewhere else here.
        let mut last = None;
        for name in &there {
            if own.contains(name) {
                continue;
            }
            if other.contains(name) {
                all.retain(|one| one != name);
                let place = last.and_then(|last| all.iter().position(|one| *one == last));
                all.insert(place.map_or(0, |place| place + 1), name);
            }
            last = Some(*name);
        }
    }
    let mut known: BTreeSet<&str> = first.iter().copied().collect();
    let mut at = 0;
    for name in second {
        if known.insert(name) {
            all.insert(at, name);
            at += 1;
        } else if let Some(place) = all.iter().position(|one| one == name) {
            at = place + 1;
        }
    }
    all
}

fn or_null(value: Option<&Json>) -> Json {
    value.cloned().unwrap_or(Json::Null)
}

fn below(path: &str, name: &str) -> String {
    format!("{path}/{}", name.replace('~', "~0").replace('/', "~1"))
}

impl Work<'_> {
    fn decide(
        &mut self,
        path: &str,
        base: Option<&Json>,
        mine: Option<&Json>,
        theirs: Option<&Json>,
    ) -> Option<Json> {
        let key = format!("{}#{path}", self.file);
        match self.answers.get(&key) {
            Some(Answer::Mine) => return mine.cloned(),
            Some(Answer::Theirs) => return theirs.cloned(),
            Some(Answer::Value(value)) => return Some(value.clone()),
            None => {}
        }
        self.conflicts.push(Conflict {
            key,
            file: self.file.clone(),
            path: path.to_owned(),
            trail: self.trail.clone(),
            title: self.title.clone(),
            base: or_null(base),
            mine: or_null(mine),
            theirs: or_null(theirs),
            is_data: false,
        });
        mine.cloned()
    }

    fn bring(
        &mut self,
        path: &str,
        base: Option<&Json>,
        mine: Option<&Json>,
        theirs: Option<&Json>,
    ) -> Option<Json> {
        if mine == theirs || base == theirs {
            return mine.cloned();
        }
        if base == mine {
            return theirs.cloned();
        }
        match (mine, theirs) {
            (Some(Json::Object(mine_all)), Some(Json::Object(theirs_all))) => {
                let none = Map::new();
                let base_all = base.and_then(Json::as_object).unwrap_or(&none);
                // Something else of the same place: their parts do not belong together.
                let is_other = |name: &&str| {
                    let [mine, theirs] = [mine_all.get(*name), theirs_all.get(*name)];
                    mine != theirs
                };
                if ["type", "kind", "id", "content_id"].iter().any(is_other) {
                    return self.decide(path, base, mine, theirs);
                }
                let mut all = Map::new();
                let names = mine_all.keys().chain(theirs_all.keys());
                for name in names {
                    if all.contains_key(name) {
                        continue;
                    }
                    let [base, mine, theirs] =
                        [base_all, mine_all, theirs_all].map(|side| side.get(name));
                    self.trail.push(name.clone());
                    let value = self.bring(&below(path, name), base, mine, theirs);
                    self.trail.pop();
                    if let Some(value) = value {
                        all.insert(name.clone(), value);
                    }
                }
                Some(Json::Object(all))
            }
            (Some(Json::Array(mine_all)), Some(Json::Array(theirs_all))) => {
                let none = Vec::new();
                let base_all = base.and_then(Json::as_array).unwrap_or(&none);
                let sides = [base_all, mine_all, theirs_all];
                let [Some(old), Some(here), Some(there)] = sides.map(|side| named(side)) else {
                    return self.decide(path, base, mine, theirs);
                };
                let places = base_all.iter().enumerate();
                let places = places.filter_map(|(at, value)| Some((name_of(value)?, at)));
                let [mine, theirs] = [mine_all, theirs_all]
                    .map(|side| side.iter().filter_map(name_of).collect::<Vec<_>>());
                let mut all = Vec::new();
                for (at, name) in order(&places.collect(), &mine, &theirs).iter().enumerate() {
                    let [base, mine, theirs] = [&old, &here, &there].map(|side| side.get(name));
                    self.trail.push(called(at, mine.or(theirs)));
                    let value = self.bring(
                        &below(path, name),
                        base.copied(),
                        mine.copied(),
                        theirs.copied(),
                    );
                    self.trail.pop();
                    all.extend(value);
                }
                Some(Json::Array(all))
            }
            _ => self.decide(path, base, mine, theirs),
        }
    }
}

/// What came of one file.
#[derive(Debug, PartialEq)]
pub(crate) struct Brought {
    pub bytes: Option<Vec<u8>>,
    pub conflicts: Vec<Conflict>,
}

fn is_text(bytes: Option<&[u8]>) -> bool {
    bytes.is_none_or(|bytes| bytes.len() < 1 << 20 && std::str::from_utf8(bytes).is_ok())
}

fn title_of(json: Option<&Json>) -> String {
    let name = |json: &Json| {
        let names = ["title", "name"].iter();
        names
            .filter_map(|name| json.get(name)?.as_str())
            .find(|name| !name.is_empty())
            .map(str::to_owned)
    };
    json.and_then(name).unwrap_or_default()
}

/// How people know a thing in a list.
fn called(at: usize, thing: Option<&&Json>) -> String {
    let title = title_of(thing.copied());
    let kind = thing.and_then(|thing| thing.get("type")?.as_str());
    match kind {
        _ if !title.is_empty() => format!("={title}"),
        Some(kind) => format!("@{kind}"),
        None => format!("#{}", at + 1),
    }
}

/// All of a file is one thing.
fn whole(file: &str, sides: [Option<&[u8]>; 3], answers: &Answers) -> Brought {
    let [_, mine, theirs] = sides;
    let key = format!("{file}#");
    let done = |bytes: Option<&[u8]>| Brought {
        bytes: bytes.map(<[u8]>::to_vec),
        conflicts: Vec::new(),
    };
    match answers.get(&key) {
        Some(Answer::Mine) => return done(mine),
        Some(Answer::Theirs) => return done(theirs),
        Some(Answer::Value(Json::String(text))) => return done(Some(text.as_bytes())),
        _ => {}
    }
    let is_data = !sides.iter().all(|side| is_text(*side));
    let [base, mine_told, theirs_told] = sides.map(|side| match side {
        None => Json::Null,
        Some(bytes) if is_data => json!(bytes.len()),
        Some(bytes) => json!(String::from_utf8_lossy(bytes)),
    });
    let titles = [mine, theirs].into_iter().flatten();
    let title = titles
        .filter(|_| kind_of_path(file).is_some())
        .filter_map(|bytes| serde_json::from_slice(bytes).ok())
        .map(|json: Json| title_of(Some(&json)))
        .find(|title| !title.is_empty());
    Brought {
        bytes: mine.map(<[u8]>::to_vec),
        conflicts: vec![Conflict {
            key,
            file: file.to_owned(),
            path: String::new(),
            trail: Vec::new(),
            title: title.unwrap_or_default(),
            base,
            mine: mine_told,
            theirs: theirs_told,
            is_data,
        }],
    }
}

/// The three states of a file: before, here and there.
pub(crate) fn bring(
    file: &str,
    sides: [Option<&[u8]>; 3],
    answers: &Answers,
) -> Result<Brought, ShareError> {
    let [base, mine, theirs] = sides;
    let done = |bytes: Option<&[u8]>| {
        Ok(Brought {
            bytes: bytes.map(<[u8]>::to_vec),
            conflicts: Vec::new(),
        })
    };
    if mine == theirs || base == theirs {
        return done(mine);
    }
    if base == mine {
        return done(theirs);
    }
    if file == LOOK && mine.is_some() && theirs.is_none() {
        return done(mine);
    }
    let (Some(kind), Some(_), Some(_)) = (kind_of_path(file), mine, theirs) else {
        return match sides {
            [base, Some(mine), Some(theirs)] if sides.iter().all(|side| is_text(*side)) => {
                match lines(base.unwrap_or_default(), mine, theirs)? {
                    Some(bytes) if kind_of_path(file).is_none() => done(Some(&bytes)),
                    _ => Ok(whole(file, sides, answers)),
                }
            }
            _ => Ok(whole(file, sides, answers)),
        };
    };
    let read = sides.map(|side| side.and_then(|bytes| serde_json::from_slice::<Json>(bytes).ok()));
    let [old, Some(here), Some(there)] = &read else {
        return Ok(whole(file, sides, answers));
    };
    // Nobody knows what was taken away from something that cannot be read.
    if old.is_none() && base.is_some() {
        return Ok(whole(file, sides, answers));
    }
    if answers.contains_key(&format!("{file}#")) {
        return Ok(whole(file, sides, answers));
    }
    let mut work = Work {
        file: file.to_owned(),
        title: title_of(Some(here)),
        answers,
        conflicts: Vec::new(),
        trail: Vec::new(),
    };
    let json = work.bring("", old.as_ref(), Some(here), Some(there));
    let bytes = serde_json::to_vec(&json.unwrap_or_default());
    let bytes = bytes.map_err(|error| ShareError::Git(error.to_string()))?;
    match ProjectFile::from_json(kind, &bytes) {
        // Two parts that are right can be wrong together.
        Err(_) => Ok(whole(file, sides, answers)),
        Ok(document) => Ok(Brought {
            bytes: Some(document.to_json()),
            conflicts: match file {
                LOOK => Vec::new(),
                _ => work.conflicts,
            },
        }),
    }
}

/// Code, line by line; `None` if both changed the same lines.
fn lines(base: &[u8], mine: &[u8], theirs: &[u8]) -> Result<Option<Vec<u8>>, ShareError> {
    let [mut old, mut here, mut there] = [(); 3].map(|()| git2::MergeFileInput::new());
    let done = git2::merge_file(
        old.content(base),
        here.content(mine),
        there.content(theirs),
        None,
    )
    .git()?;
    Ok(done.is_automergeable().then(|| done.content().to_vec()))
}

/// The id of the thing that a file is about, by which it is known also if it is called otherwise.
pub(crate) fn own_id(file: &str, bytes: &[u8]) -> Option<String> {
    kind_of_path(file)?;
    let json: Json = serde_json::from_slice(bytes).ok()?;
    json.get("id")?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_move_something() {
        let ordered = |mine: &str, theirs: &str| {
            let base = ["a", "b", "c", "d", "e"].into_iter().enumerate();
            let base = base.map(|(at, name)| (name, at)).collect();
            let split = |list: &'static str| list.split(' ').collect::<Vec<_>>();
            let [mine, theirs] = [mine, theirs].map(|list| split(list.to_owned().leak()));
            order(&base, &mine, &theirs).join(" ")
        };
        assert_eq!(ordered("b a c d e", "a b c e d"), "b a c e d");
        assert_eq!(ordered("b a c d e", "e a b c d"), "e b a c d");
        assert_eq!(ordered("b a x c d e", "a b d y c e"), "b a d y x c e");
        // Both moved the same: mine counts, and nothing is there twice.
        assert_eq!(ordered("e a b c d", "a e b c d"), "e a b c d");
        assert_eq!(ordered("a b c d e", "e a b c d"), "e a b c d");
    }

    fn three(base: &Json, mine: &Json, theirs: &Json) -> (Json, Vec<Conflict>) {
        decided(base, mine, theirs, &Answers::new())
    }

    fn decided(
        base: &Json,
        mine: &Json,
        theirs: &Json,
        answers: &Answers,
    ) -> (Json, Vec<Conflict>) {
        let mut work = Work {
            file: "a".to_owned(),
            title: String::new(),
            answers,
            conflicts: Vec::new(),
            trail: Vec::new(),
        };
        let json = work.bring("", Some(base), Some(mine), Some(theirs));
        (json.unwrap(), work.conflicts)
    }

    #[test]
    fn different_values_come_together() {
        let base = json!({"a": 1, "b": {"c": 1, "d": 2}, "gone": 1, "old": [1]});
        let mine = json!({"a": 2, "b": {"c": 1, "d": 2, "e": 5}, "old": [1]});
        let theirs = json!({"a": 1, "b": {"c": 3, "d": 2}, "gone": 1, "old": [1, 2], "new": 1});
        let (json, conflicts) = three(&base, &mine, &theirs);
        assert_eq!(
            json,
            json!({"a": 2, "b": {"c": 3, "d": 2, "e": 5}, "old": [1, 2], "new": 1})
        );
        assert!(conflicts.is_empty());
        assert_eq!(three(&base, &mine, &mine), (mine.clone(), vec![]));
    }

    #[test]
    fn people_know_where_it_is() {
        let side = |text: &str| {
            json!({"objects": [{"id": "1", "name": "Guard", "components": [
                {"id": "2", "type": "rowl.dialogue", "data": {"text": text}}]}]})
        };
        let conflicts = three(&side("a"), &side("b"), &side("c")).1;
        let trail = [
            "objects",
            "=Guard",
            "components",
            "@rowl.dialogue",
            "data",
            "text",
        ];
        assert_eq!(conflicts[0].trail, trail);
        assert_eq!(conflicts.len(), 1);
    }

    #[test]
    fn the_same_value_is_asked_about() {
        let base = json!({"l": [{"id": "x", "t": "one"}, {"id": "y", "t": "two"}]});
        let mine = json!({"l": [{"id": "x", "t": "mine"}]});
        let theirs = json!({"l": [{"id": "x", "t": "theirs"}, {"id": "y", "t": "new"}]});
        let (json, conflicts) = three(&base, &mine, &theirs);
        assert_eq!(json, mine);
        let told: Vec<_> = conflicts
            .iter()
            .map(|one| (&*one.key, &one.base, &one.mine, &one.theirs))
            .collect();
        assert_eq!(
            told[0],
            ("a#/l/x/t", &json!("one"), &json!("mine"), &json!("theirs"))
        );
        assert_eq!(conflicts[0].trail, ["l", "#1", "t"]);
        assert_eq!(
            told[1],
            (
                "a#/l/y",
                &json!({"id": "y", "t": "two"}),
                &Json::Null,
                &json!({"id": "y", "t": "new"})
            )
        );

        let answers = Answers::from([
            ("a#/l/x/t".to_owned(), Answer::Value(json!("both"))),
            ("a#/l/y".to_owned(), Answer::Theirs),
        ]);
        let (json, conflicts) = decided(&base, &mine, &theirs, &answers);
        assert_eq!(
            json,
            json!({"l": [{"id": "x", "t": "both"}, {"id": "y", "t": "new"}]})
        );
        assert!(conflicts.is_empty());
        let answers = Answers::from([
            ("a#/l/x/t".to_owned(), Answer::Mine),
            ("a#/l/y".to_owned(), Answer::Mine),
        ]);
        assert_eq!(decided(&base, &mine, &theirs, &answers), (mine, vec![]));
    }

    #[test]
    fn both_add_to_a_list() {
        let list = |names: &str| {
            let names = names
                .chars()
                .map(|name| json!({"content_id": name.to_string()}));
            Json::Array(names.collect())
        };
        for (base, mine, theirs, all) in [
            ("abc", "axbc", "abyc", "axbyc"),
            ("abc", "abcx", "abcy", "abcxy"),
            ("abc", "cab", "abyc", "caby"),
            ("abc", "abxc", "cba", "cbxa"),
            ("abc", "ac", "abc", "ac"),
            ("abc", "bc", "abz", "bz"),
            ("", "ab", "cd", "abcd"),
            ("abc", "", "xabc", "x"),
        ] {
            let (json, conflicts) = three(&list(base), &list(mine), &list(theirs));
            assert_eq!(json, list(all), "{base} {mine} {theirs}");
            assert!(conflicts.is_empty());
        }
    }

    #[test]
    fn what_does_not_belong_together_is_not_mixed() {
        let base = json!({"x": {"type": "a", "v": 1}, "l": [1, 2]});
        let mine = json!({"x": {"type": "b", "w": 1}, "l": [1, 3]});
        let theirs = json!({"x": {"type": "a", "v": 2}, "l": [2]});
        let (json, conflicts) = three(&base, &mine, &theirs);
        assert_eq!(json, mine);
        let paths: Vec<_> = conflicts.iter().map(|one| &*one.path).collect();
        assert_eq!(paths, ["/l", "/x"]);
        // Things without names, or with the same one twice.
        let twice = json!([{"id": "a"}, {"id": "a"}]);
        assert_eq!(three(&json!([]), &twice, &json!([{"id": "b"}])).1.len(), 1);
        assert_eq!(below("/a", "b/c~d"), "/a/b~1c~0d");
    }

    fn some(text: &str) -> Option<&[u8]> {
        Some(text.as_bytes())
    }

    #[test]
    fn code_comes_together_line_by_line() {
        let file = "assets/scripts/a.luau";
        let bring = |base, mine, theirs, answers: &Answers| {
            super::bring(file, [base, mine, theirs], answers).unwrap()
        };
        let none = Answers::new();
        let base = "a\nb\nc\nd\ne\n";
        let done = bring(
            some(base),
            some("A\nb\nc\nd\ne\n"),
            some("a\nb\nc\nd\nE\n"),
            &none,
        );
        assert_eq!(
            done,
            Brought {
                bytes: Some(b"A\nb\nc\nd\nE\n".to_vec()),
                conflicts: vec![]
            }
        );
        let done = bring(some(base), some("x\n"), some("y\n"), &none);
        assert_eq!(done.bytes.unwrap(), b"x\n");
        let asked = &done.conflicts[0];
        assert_eq!(
            (&*asked.key, &asked.mine, &asked.theirs, asked.is_data),
            (
                "assets/scripts/a.luau#",
                &json!("x\n"),
                &json!("y\n"),
                false
            )
        );
        for (answer, text) in [
            (Answer::Mine, "x\n"),
            (Answer::Theirs, "y\n"),
            (Answer::Value(json!("z")), "z"),
        ] {
            let answers = Answers::from([(asked.key.clone(), answer)]);
            let done = bring(some(base), some("x\n"), some("y\n"), &answers);
            assert_eq!(
                done,
                Brought {
                    bytes: Some(text.as_bytes().to_vec()),
                    conflicts: vec![]
                }
            );
        }
        // Gone there, changed here.
        let done = bring(some(base), some("x\n"), None, &none);
        assert_eq!(done.conflicts[0].theirs, Json::Null);
        let answers = Answers::from([(asked.key.clone(), Answer::Theirs)]);
        assert_eq!(bring(some(base), some("x\n"), None, &answers).bytes, None);
        assert_eq!(bring(some(base), None, some(base), &none).bytes, None);
        assert_eq!(bring(some(base), some(base), None, &none).bytes, None);
        assert_eq!(bring(None, None, some("n"), &none).bytes.unwrap(), b"n");
    }

    #[test]
    fn of_pictures_one_is_chosen() {
        let [a, b] = [&[0xff, 1][..], &[0xff, 2, 3][..]];
        let done = bring("assets/a.png", [None, Some(a), Some(b)], &Answers::new()).unwrap();
        let asked = &done.conflicts[0];
        assert_eq!(
            (&asked.mine, &asked.theirs, asked.is_data),
            (&json!(2), &json!(3), true)
        );
    }

    #[test]
    fn a_document_stays_right() {
        let file = "variables.json";
        let doc = |all: Json| {
            let bytes = json!({"format": "rowl.variables/1", "variables": all}).to_string();
            let read = ProjectFile::from_json(kind_of_path(file).unwrap(), bytes.as_bytes());
            read.unwrap().to_json()
        };
        let one = |id: u8, name: &str| json!({"id": format!("0190b1c2-0000-7000-8000-0000000000{id:02}"), "name": name, "type": "int", "default": 0});
        let base = doc(json!([one(1, "a")]));
        let mine = doc(json!([one(1, "a"), one(2, "b")]));
        let theirs = doc(json!([one(1, "z")]));
        let bring = |mine: &[u8], theirs: &[u8], answers: &Answers| {
            super::bring(file, [Some(&base), Some(mine), Some(theirs)], answers).unwrap()
        };
        let done = bring(&mine, &theirs, &Answers::new());
        assert_eq!(done.bytes.unwrap(), doc(json!([one(1, "z"), one(2, "b")])));
        assert!(done.conflicts.is_empty());

        // What cannot be read is one thing.
        let done = bring(b"{", &theirs, &Answers::new());
        assert_eq!(
            (&*done.conflicts[0].path, done.bytes.unwrap()),
            ("", b"{".to_vec())
        );
        let answers = Answers::from([(format!("{file}#"), Answer::Theirs)]);
        assert_eq!(bring(b"{", &theirs, &answers).bytes.unwrap(), theirs);
        assert_eq!(bring(&mine, &theirs, &answers).bytes.unwrap(), theirs);
    }
}

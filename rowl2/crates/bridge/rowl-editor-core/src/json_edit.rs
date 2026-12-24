use std::ops::Range;

use serde_json::Value as Json;

/// One step into a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// A member of an object.
    Key(String),
    /// An item of a list, counted from 0.
    Item(usize),
}

/// Why a document cannot be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// It is not JSON.
    NotJson,
    /// The path does not lead anywhere, and nothing can be made there.
    NoPlace,
}

/// A value and where it is written.
struct Node {
    span: Range<usize>,
    kind: Kind,
}

enum Kind {
    Object(Vec<Member>),
    List(Vec<Node>),
    Simple,
}

struct Member {
    /// Where the key begins, with its quotes.
    start: usize,
    key: String,
    value: Node,
}

/// Finds where the values of a text are. It has been read as JSON before, so all marks are where
/// they belong.
struct Scan<'a> {
    text: &'a str,
    at: usize,
}

impl Scan<'_> {
    fn peek(&self) -> u8 {
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }

    /// On to the next mark or value.
    fn skip(&mut self, marks: &[u8]) {
        while self.at < self.text.len()
            && (self.peek().is_ascii_whitespace() || marks.contains(&self.peek()))
        {
            self.at += 1;
        }
    }

    fn string(&mut self) -> Range<usize> {
        let start = self.at;
        self.at += 1;
        while !matches!(self.peek(), b'"' | 0) {
            self.at += if self.peek() == b'\\' { 2 } else { 1 };
        }
        self.at += 1;
        start..self.at
    }

    fn node(&mut self) -> Node {
        self.skip(b"");
        let start = self.at;
        let kind = match self.peek() {
            b'{' => {
                self.at += 1;
                let mut members = Vec::new();
                loop {
                    self.skip(b",");
                    if self.peek() != b'"' {
                        break;
                    }
                    let key = self.string();
                    let start = key.start;
                    let key = serde_json::from_str(&self.text[key]).unwrap_or_default();
                    self.skip(b":");
                    let value = self.node();
                    members.push(Member { start, key, value });
                }
                self.at += 1;
                Kind::Object(members)
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.skip(b",");
                    if matches!(self.peek(), b']' | 0) {
                        break;
                    }
                    items.push(self.node());
                }
                self.at += 1;
                Kind::List(items)
            }
            b'"' => {
                self.string();
                Kind::Simple
            }
            _ => {
                while !matches!(self.peek(), b',' | b']' | b'}' | 0)
                    && !self.peek().is_ascii_whitespace()
                {
                    self.at += 1;
                }
                Kind::Simple
            }
        };
        Node {
            span: start..self.at,
            kind,
        }
    }
}

/// The names that come first in what is written anew, as in the files of the engine.
const FIRST: [&str; 14] = [
    "format",
    "id",
    "content_id",
    "name",
    "title",
    "type",
    "chapter",
    "active",
    "enabled",
    "parent",
    "to",
    "when",
    "components",
    "data",
];

/// How a text is laid out.
struct Layout<'a> {
    text: &'a str,
    line_end: &'static str,
    /// What each level is moved in by.
    indent: &'a str,
}

impl<'a> Layout<'a> {
    fn of(text: &'a str) -> Self {
        let line_end = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let lines = text.lines().skip(1);
        let first = lines.map(|line| &line[..line.len() - line.trim_start().len()]);
        let indent = first.into_iter().find(|space| !space.is_empty());
        Self {
            text,
            line_end,
            indent: indent.unwrap_or("  "),
        }
    }

    /// The space at the beginning of the line of a place.
    fn space_at(&self, at: usize) -> &'a str {
        let start = self.text[..at].rfind('\n').map_or(0, |end| end + 1);
        let line = &self.text[start..];
        &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
    }

    /// Whether each part of this has a line of its own.
    fn is_tall(&self, node: &Node) -> bool {
        self.text[node.span.clone()].contains('\n')
    }

    /// A value as it is written in this text, for a line that begins with `space`.
    fn write(&self, value: &Json, tall: bool, space: &str, out: &mut String) {
        let (open, close, count) = match value {
            Json::Object(members) => ('{', '}', members.len()),
            Json::Array(items) => ('[', ']', items.len()),
            simple => {
                out.push_str(&simple.to_string());
                return;
            }
        };
        out.push(open);
        let inner = format!("{space}{}", self.indent);
        let members = value.as_object().into_iter().flatten();
        let mut members: Vec<(&String, &Json)> = members.collect();
        let rank = |key: &str| FIRST.iter().position(|first| *first == key);
        members.sort_by_key(|(key, _)| rank(key).unwrap_or(FIRST.len()));
        for at in 0..count {
            if at > 0 {
                out.push(',');
            }
            if tall {
                out.push_str(self.line_end);
                out.push_str(&inner);
            } else if at > 0 {
                out.push(' ');
            }
            match value {
                Json::Object(_) => {
                    let (key, value) = members[at];
                    out.push_str(&Json::from(key.as_str()).to_string());
                    out.push_str(": ");
                    self.write(value, tall, &inner, out);
                }
                Json::Array(items) => self.write(&items[at], tall, &inner, out),
                _ => {}
            }
        }
        if tall && count > 0 {
            out.push_str(self.line_end);
            out.push_str(space);
        }
        out.push(close);
    }
}

type Changes = Vec<(Range<usize>, String)>;

fn read(text: &str) -> Result<(Node, Json), Refused> {
    let value = serde_json::from_str(text).map_err(|_| Refused::NotJson)?;
    Ok((Scan { text, at: 0 }.node(), value))
}

fn apply(text: &str, mut changes: Changes) -> String {
    changes.sort_by_key(|(place, _)| place.start);
    let mut out = String::with_capacity(text.len() + 64);
    let mut at = 0;
    for (place, new) in changes {
        out.push_str(&text[at..place.start]);
        out.push_str(&new);
        at = place.end;
    }
    out.push_str(&text[at..]);
    out
}

/// Sets a value and leaves everything else as it is written, to the byte. The last member of
/// the path is made if it is missing, and so are objects on the way there; an item can be put
/// right after the end of a list. What has the value already stays as it is written.
impl Step {
    /// A number is a place in a list, but in an object it is a name like any other.
    fn inside(&self, kind: &Kind) -> Self {
        match (self, kind) {
            (Self::Item(item), Kind::Object(_)) => Self::Key(item.to_string()),
            _ => self.clone(),
        }
    }
}

pub(crate) fn set(text: &str, path: &[Step], value: &Json) -> Result<String, Refused> {
    let (mut node, old) = read(text)?;
    let mut old = &old;
    let layout = Layout::of(text);
    for (at, step) in path.iter().enumerate() {
        let next = match (&step.inside(&node.kind), node.kind) {
            (Step::Key(key), Kind::Object(mut members)) => {
                // As when it is read: the last one counts.
                match members.iter().rposition(|member| member.key == *key) {
                    Some(found) => (members.swap_remove(found).value, &old[key.as_str()]),
                    None => {
                        let mut value = value.clone();
                        for step in path[at + 1..].iter().rev() {
                            let Step::Key(key) = step else {
                                return Err(Refused::NoPlace);
                            };
                            value = Json::Object([(key.clone(), value)].into_iter().collect());
                        }
                        let change = add_member(&layout, &node.span, &members, key, &value);
                        return Ok(apply(text, vec![change]));
                    }
                }
            }
            (Step::Item(item), Kind::List(mut items)) if *item < items.len() => {
                (items.swap_remove(*item), &old[*item])
            }
            (Step::Item(item), Kind::List(items))
                if *item == items.len() && at + 1 == path.len() =>
            {
                let change = add_item(&layout, &node.span, &items, *item, value);
                return Ok(apply(text, vec![change]));
            }
            _ => return Err(Refused::NoPlace),
        };
        (node, old) = next;
    }
    let mut changes = Vec::new();
    replace(&layout, &node, old, value, &mut changes);
    Ok(apply(text, changes))
}

/// The list that a path leads to, with its items.
fn list(text: &str, path: &[Step]) -> Result<(Range<usize>, Vec<Node>), Refused> {
    let (mut node, _) = read(text)?;
    for step in path {
        node = match (&step.inside(&node.kind), node.kind) {
            (Step::Key(key), Kind::Object(mut members)) => {
                let found = members.iter().rposition(|member| member.key == *key);
                members.swap_remove(found.ok_or(Refused::NoPlace)?).value
            }
            (Step::Item(item), Kind::List(mut items)) if *item < items.len() => {
                items.swap_remove(*item)
            }
            _ => return Err(Refused::NoPlace),
        };
    }
    match node.kind {
        Kind::List(items) => Ok((node.span, items)),
        _ => Err(Refused::NoPlace),
    }
}

/// Puts a value before the `place`th item of a list, or behind the last one. The list is made
/// if it is missing.
pub(crate) fn insert(
    text: &str,
    path: &[Step],
    place: usize,
    value: &Json,
) -> Result<String, Refused> {
    let (whole, items) = match list(text, path) {
        Err(Refused::NoPlace) if place == 0 => {
            // Only where nothing is.
            let (_, root) = read(text)?;
            let there = path.iter().try_fold(&root, |value, step| match step {
                Step::Key(key) => value.get(key),
                Step::Item(item) => value.get(item).or_else(|| value.get(item.to_string())),
            });
            return match there {
                Some(value) if !value.is_null() => Err(Refused::NoPlace),
                _ => set(text, path, &Json::from(vec![value.clone()])),
            };
        }
        found => found?,
    };
    if place > items.len() {
        return Err(Refused::NoPlace);
    }
    let change = add_item(&Layout::of(text), &whole, &items, place, value);
    Ok(apply(text, vec![change]))
}

/// Moves an item of a list, so that it is the `to`th afterwards.
pub(crate) fn reorder(
    text: &str,
    path: &[Step],
    from: usize,
    to: usize,
) -> Result<String, Refused> {
    let (_, items) = list(text, path)?;
    if from.max(to) >= items.len() {
        return Err(Refused::NoPlace);
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    let moved = order.remove(from);
    order.insert(to, moved);
    let old = |at: usize| items[at].span.clone();
    let changes = order.iter().enumerate();
    let changes = changes.map(|(at, from)| (old(at), text[old(*from)].to_owned()));
    Ok(apply(text, changes.collect()))
}

/// Takes away a member or an item, together with its comma. What is not there is no error.
pub(crate) fn remove(text: &str, path: &[Step]) -> Result<String, Refused> {
    let (mut node, _) = read(text)?;
    let (last, way) = path.split_last().ok_or(Refused::NoPlace)?;
    for step in way {
        node = match (&step.inside(&node.kind), node.kind) {
            (Step::Key(key), Kind::Object(mut members)) => {
                match members.iter().rposition(|member| member.key == *key) {
                    Some(found) => members.swap_remove(found).value,
                    None => return Ok(text.to_owned()),
                }
            }
            (Step::Item(item), Kind::List(mut items)) if *item < items.len() => {
                items.swap_remove(*item)
            }
            _ => return Err(Refused::NoPlace),
        };
    }
    let (parts, gone): (Vec<Range<usize>>, Vec<bool>) = match (&last.inside(&node.kind), &node.kind)
    {
        (Step::Key(key), Kind::Object(members)) => members
            .iter()
            .map(|member| (member.start..member.value.span.end, member.key == *key))
            .unzip(),
        (Step::Item(item), Kind::List(items)) => items
            .iter()
            .enumerate()
            .map(|(at, node)| (node.span.clone(), at == *item))
            .unzip(),
        _ => return Err(Refused::NoPlace),
    };
    if gone.iter().all(|gone| *gone) {
        let inside = node.span.start + 1..node.span.end - 1;
        return Ok(apply(text, vec![(inside, String::new())]));
    }
    let mut changes = Vec::new();
    let mut kept = false;
    for (at, part) in parts.iter().enumerate() {
        match (gone[at], parts.get(at + 1)) {
            (false, _) => kept = true,
            // From the end of the one before, so that its comma goes when this is the last.
            (true, _) if kept => changes.push((parts[at - 1].end..part.end, String::new())),
            (true, Some(next)) => changes.push((part.start..next.start, String::new())),
            (true, None) => {}
        }
    }
    Ok(apply(text, changes))
}

fn replace(layout: &Layout<'_>, node: &Node, old: &Json, new: &Json, changes: &mut Changes) {
    match (&node.kind, old, new) {
        _ if old == new => {}
        (Kind::List(nodes), Json::Array(old), Json::Array(new)) if old.len() == new.len() => {
            for (node, (old, new)) in nodes.iter().zip(old.iter().zip(new)) {
                replace(layout, node, old, new, changes);
            }
        }
        (Kind::Object(members), Json::Object(old), Json::Object(new))
            if members.len() == new.len() && new.keys().all(|key| old.contains_key(key)) =>
        {
            for member in members {
                let key = &member.key;
                replace(layout, &member.value, &old[key], &new[key], changes);
            }
        }
        _ => {
            let mut out = String::new();
            let tall = match node.kind {
                // Nothing tells how it should look; short lists such as places stay in a line.
                Kind::Simple => new.is_object(),
                _ => layout.is_tall(node),
            };
            let space = layout.space_at(node.span.start);
            layout.write(new, tall, space, &mut out);
            changes.push((node.span.clone(), out));
        }
    }
}

fn add_member(
    layout: &Layout<'_>,
    object: &Range<usize>,
    members: &[Member],
    key: &str,
    value: &Json,
) -> (Range<usize>, String) {
    // Where the keys are in order, the new one is put where it belongs.
    let sorted = members.is_sorted_by(|one, other| one.key <= other.key);
    let place = if sorted {
        members.partition_point(|member| member.key.as_str() < key)
    } else {
        members.len()
    };
    let parts: Vec<Range<usize>> = members
        .iter()
        .map(|member| member.start..member.value.span.end)
        .collect();
    let head = format!("{}: ", Json::from(key));
    add(layout, object, &parts, place, &head, value)
}

fn add_item(
    layout: &Layout<'_>,
    list: &Range<usize>,
    items: &[Node],
    place: usize,
    value: &Json,
) -> (Range<usize>, String) {
    let parts: Vec<Range<usize>> = items.iter().map(|item| item.span.clone()).collect();
    add(layout, list, &parts, place, "", value)
}

/// Puts a part before the `place`th of an object or a list.
fn add(
    layout: &Layout<'_>,
    whole: &Range<usize>,
    parts: &[Range<usize>],
    place: usize,
    head: &str,
    value: &Json,
) -> (Range<usize>, String) {
    let mut out = String::new();
    let Some(last) = parts.last() else {
        let space = layout.space_at(whole.start);
        let inner = format!("{space}{}", layout.indent);
        // An empty one is written in one line even in a tall text.
        let tall = layout.text.trim_end().contains('\n');
        let line = |space: &str| match tall {
            true => format!("{}{space}", layout.line_end),
            false => String::new(),
        };
        out.push_str(&line(&inner));
        out.push_str(head);
        layout.write(value, tall && value.is_object(), &inner, &mut out);
        out.push_str(&line(space));
        return (whole.start + 1..whole.end - 1, out);
    };
    let tall = layout.text[whole.start..parts[0].start].contains('\n');
    let space = layout.space_at(parts[0].start);
    let gap = match tall {
        true => format!("{}{space}", layout.line_end),
        false => " ".to_owned(),
    };
    match parts.get(place) {
        Some(next) => {
            out.push_str(head);
            layout.write(value, tall && value.is_object(), space, &mut out);
            out.push(',');
            out.push_str(&gap);
            (next.start..next.start, out)
        }
        None => {
            out.push(',');
            out.push_str(&gap);
            out.push_str(head);
            layout.write(value, tall && value.is_object(), space, &mut out);
            (last.end..last.end, out)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn steps(path: &str) -> Vec<Step> {
        let parts = path.split('/').filter(|part| !part.is_empty());
        let step = |part: &str| match part.parse() {
            Ok(item) => Step::Item(item),
            Err(_) => Step::Key(part.to_owned()),
        };
        parts.map(step).collect()
    }

    fn after(text: &str, path: &str, value: Json) -> String {
        set(text, &steps(path), &value).unwrap()
    }

    const TALL: &str = "{\n  \"b\": {\n    \"x\": 1,\n    \"z\": [1, 2]\n  },\n  \"c\": [\n    {\"t\": \"a\\u0131\\\"]\", \"u\": 1.50}\n  ]\n}\n";

    #[test]
    fn only_the_value_is_written_anew() {
        assert_eq!(
            after(TALL, "c/0/t", json!("ı\n")),
            TALL.replace("a\\u0131\\\"]", "ı\\n")
        );
        assert_eq!(after(TALL, "b/z/1", json!(3.5)), TALL.replace("2]", "3.5]"));
        // A whole list, of which one item is another.
        assert_eq!(after(TALL, "b/z", json!([1, 7])), TALL.replace("2]", "7]"));
        assert_eq!(
            after(TALL, "b", json!({"x": 9, "z": [1, 2]})),
            TALL.replace("1,\n", "9,\n")
        );
        // What is the same already stays as it is written.
        assert_eq!(after(TALL, "c/0", json!({"t": "aı\"]", "u": 1.5})), TALL);
    }

    #[test]
    fn a_number_can_be_the_name_of_a_member() {
        let text = r#"{"0": {"1": 5}, "2": 6}"#;
        assert_eq!(after(text, "0/1", json!(7)), text.replace('5', "7"));
        assert_eq!(
            after(text, "3", json!(7)),
            text.replace("6}", "6, \"3\": 7}")
        );
        let without = remove(text, &steps("0/1")).unwrap();
        assert_eq!(without, text.replace("\"1\": 5", ""));
        assert_eq!(remove(text, &steps("2")).unwrap(), r#"{"0": {"1": 5}}"#);
    }

    #[test]
    fn the_end_of_the_file_makes_no_text_tall() {
        assert_eq!(
            after("{\"a\": {}}\n", "a/b", json!(1)),
            "{\"a\": {\"b\": 1}}\n"
        );
    }

    #[test]
    fn another_shape_looks_like_its_surroundings() {
        assert_eq!(
            after(TALL, "b/z", json!([1])),
            TALL.replace("[1, 2]", "[1]")
        );
        assert_eq!(
            after(TALL, "b/x", json!([3, {}])),
            TALL.replace("1,\n", "[3, {}],\n")
        );
        let list = "[\n    {\"t\": \"a\\u0131\\\"]\", \"u\": 1.50}\n  ]";
        assert_eq!(
            after(TALL, "c", json!([4, [5]])),
            TALL.replace(list, "[\n    4,\n    [\n      5\n    ]\n  ]")
        );
        assert_eq!(
            after("{\r\n\t\"a\": 1\r\n}", "a", json!({"k": 2})),
            "{\r\n\t\"a\": {\r\n\t\t\"k\": 2\r\n\t}\r\n}"
        );
        assert_eq!(after("7", "", json!([])), "[]");
    }

    #[test]
    fn what_is_missing_is_made() {
        assert_eq!(
            after(TALL, "b/y", json!(true)),
            TALL.replace("    \"z\"", "    \"y\": true,\n    \"z\"")
        );
        assert_eq!(
            after(TALL, "d", json!(null)),
            TALL.replace("  ]\n}", "  ],\n  \"d\": null\n}")
        );
        assert_eq!(
            after(TALL, "c/0/v/w", json!(2)),
            TALL.replace("1.50}", "1.50, \"v\": {\"w\": 2}}")
        );
        assert_eq!(
            after(TALL, "c/1", json!(8)),
            TALL.replace("1.50}\n", "1.50},\n    8\n")
        );
        assert_eq!(after(TALL, "b/z/2", json!(3)), TALL.replace("2]", "2, 3]"));
        // Keys that are not in order stay so.
        assert_eq!(
            after("{\"b\":1,\"a\":2}", "aa", json!(3)),
            "{\"b\":1,\"a\":2, \"aa\": 3}"
        );
        assert_eq!(after("{}", "a/b", json!(1)), "{\"a\": {\"b\": 1}}");
        assert_eq!(
            after("{\n  \"a\": {}\n}", "a/b", json!(1)),
            "{\n  \"a\": {\n    \"b\": 1\n  }\n}"
        );
        assert_eq!(
            after("{\n  \"a\": []\n}", "a/0", json!(1)),
            "{\n  \"a\": [\n    1\n  ]\n}"
        );
    }

    #[test]
    fn an_item_can_be_put_anywhere_in_a_list() {
        let put = |path: &str, place, value| insert(TALL, &steps(path), place, &value);
        assert_eq!(
            put("b/z", 0, json!(0)).unwrap(),
            TALL.replace("[1", "[0, 1")
        );
        assert_eq!(
            put("b/z", 1, json!(0)).unwrap(),
            TALL.replace("[1", "[1, 0")
        );
        assert_eq!(
            put("b/z", 2, json!(3)).unwrap(),
            TALL.replace("2]", "2, 3]")
        );
        let item = "    {\"t\": \"a";
        let new = "    {\n      \"name\": 1,\n      \"a\": 2\n    },\n";
        let tall = put("c", 0, json!({"a": 2, "name": 1})).unwrap();
        assert_eq!(tall, TALL.replace(item, &format!("{new}{item}")));
        assert_eq!(
            insert("{}", &steps("a"), 0, &json!(1)).unwrap(),
            "{\"a\": [1]}"
        );
        assert_eq!(
            insert("{\"a\": null}", &steps("a"), 0, &json!(1)).unwrap(),
            "{\"a\": [1]}"
        );
        for (path, place) in [("b/z", 3), ("b/x", 0), ("b", 0), ("q", 1), ("b/z/0", 0)] {
            let refused = put(path, place, json!(0));
            assert_eq!(refused, Err(Refused::NoPlace), "{path} {place}");
        }
    }

    #[test]
    fn items_change_places_and_keep_how_they_are_written() {
        let text = "{\"a\": [1.50,  {\"b\":2},\n \"c\"]}";
        let moved = |from, to| reorder(text, &steps("a"), from, to);
        let last = "{\"a\": [{\"b\":2},  \"c\",\n 1.50]}";
        assert_eq!(moved(0, 2).unwrap(), last);
        let first = "{\"a\": [\"c\",  1.50,\n {\"b\":2}]}";
        assert_eq!(moved(2, 0).unwrap(), first);
        assert_eq!(moved(1, 1).unwrap(), text);
        assert_eq!(moved(3, 0), Err(Refused::NoPlace));
        assert_eq!(moved(0, 3), Err(Refused::NoPlace));
        assert_eq!(reorder(text, &[], 0, 0), Err(Refused::NoPlace));
    }

    #[test]
    fn what_is_taken_away_leaves_no_gap() {
        let without = |path: &str| remove(TALL, &steps(path)).unwrap();
        assert_eq!(without("b/x"), TALL.replace("\"x\": 1,\n    ", ""));
        assert_eq!(without("b/z"), TALL.replace(",\n    \"z\": [1, 2]", ""));
        assert_eq!(without("b/z/1"), TALL.replace(", 2", ""));
        assert_eq!(
            without("c/0/t"),
            TALL.replace("\"t\": \"a\\u0131\\\"]\", ", "")
        );
        assert_eq!(
            without("c/0"),
            TALL.replace("\n    {\"t\": \"a\\u0131\\\"]\", \"u\": 1.50}\n  ", "")
        );
        assert_eq!(without("b/q"), TALL);
        assert_eq!(without("q/q"), TALL);
        // The same key twice.
        assert_eq!(
            remove("{\"a\":1,\"b\":2,\"a\":3}", &steps("a")).unwrap(),
            "{\"b\":2}"
        );
        assert_eq!(remove("{\"a\":1,\"a\":3}", &steps("a")).unwrap(), "{}");
    }

    #[test]
    fn the_last_of_two_equal_keys_counts() {
        assert_eq!(
            after("{\"a\":1,\"a\":2}", "a", json!(3)),
            "{\"a\":1,\"a\":3}"
        );
        let twice = "{\"o\":{\"a\":1,\"a\":2}}";
        assert_eq!(after(twice, "o", json!({"a": 5})), "{\"o\":{\"a\": 5}}");
    }

    #[test]
    fn what_leads_nowhere_is_refused() {
        for path in ["b/z/3", "c/x", "b/x/y", "b/q/0", "c/1/x"] {
            assert_eq!(
                set(TALL, &steps(path), &json!(1)),
                Err(Refused::NoPlace),
                "{path}"
            );
        }
        for path in ["", "b/x/y", "c/4/x"] {
            assert_eq!(remove(TALL, &steps(path)), Err(Refused::NoPlace), "{path}");
        }
        assert_eq!(
            set("{\"a\":1", &steps("a"), &json!(1)),
            Err(Refused::NotJson)
        );
        assert_eq!(remove("", &steps("a")), Err(Refused::NotJson));
    }

    fn at<'a>(value: &'a mut Json, way: &[Step]) -> &'a mut Json {
        way.iter().fold(value, |value, step| match step {
            Step::Key(key) => &mut value[key.as_str()],
            Step::Item(item) => &mut value[*item],
        })
    }

    /// Whatever is set, what is read afterwards is what the same change makes of the value.
    #[test]
    fn it_does_what_a_change_of_the_value_does() {
        let mut seed = 7_u64;
        let mut next = move |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % below
        };
        fn value(depth: usize, next: &mut impl FnMut(usize) -> usize) -> Json {
            match next(if depth == 0 { 4 } else { 6 }) {
                0 => json!(null),
                1 => json!(next(100)),
                2 => json!(next(100) as f64 / 8.0),
                3 => json!(["", "a\"b", "{,}", "ş\\", "\n]"][next(5)]),
                4 => (0..next(4)).map(|_| value(depth - 1, next)).collect(),
                _ => {
                    let mut members = serde_json::Map::new();
                    for _ in 0..next(4) {
                        let key = ["a", "b", "ç", "d\"", "e"][next(5)];
                        members.insert(key.to_owned(), value(depth - 1, next));
                    }
                    Json::Object(members)
                }
            }
        }
        for _ in 0..20_000 {
            let whole = value(4, &mut next);
            let text = match next(3) {
                0 => whole.to_string(),
                1 => serde_json::to_string_pretty(&whole).unwrap(),
                _ => serde_json::to_string_pretty(&whole)
                    .unwrap()
                    .replace('\n', "\r\n"),
            };
            let (mut path, mut expected) = (Vec::new(), whole.clone());
            let new = value(2, &mut next);
            let mut seen = &whole;
            while next(4) > 0 {
                let step = match seen {
                    Json::Object(members) if !members.is_empty() => {
                        Step::Key(members.keys().nth(next(members.len())).unwrap().clone())
                    }
                    Json::Array(items) if !items.is_empty() => Step::Item(next(items.len())),
                    _ => break,
                };
                seen = match &step {
                    Step::Key(key) => &seen[key.as_str()],
                    Step::Item(item) => &seen[*item],
                };
                path.push(step);
            }
            *at(&mut expected, &path) = new.clone();
            let done = set(&text, &path, &new).unwrap();
            assert_eq!(
                serde_json::from_str::<Json>(&done).unwrap(),
                expected,
                "{text}\n{path:?}"
            );
            // Setting it again changes nothing any more.
            assert_eq!(set(&done, &path, &new).unwrap(), done);
            if let Some((last, way)) = path.split_last() {
                match (last, at(&mut expected, way)) {
                    (Step::Key(key), Json::Object(members)) => drop(members.remove(key)),
                    (Step::Item(item), Json::Array(items)) => drop(items.remove(*item)),
                    _ => unreachable!(),
                }
                let gone = remove(&done, &path).unwrap();
                assert_eq!(
                    serde_json::from_str::<Json>(&gone).unwrap(),
                    expected,
                    "{done}\n{path:?}"
                );
            }
        }
    }
}

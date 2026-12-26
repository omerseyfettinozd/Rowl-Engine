use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{Scope, VarOp};
use rowl_story::{SceneScript, StoryBook, StoryScene, When};
use rowl_util::Id;

/// For every scene, the variables that something may still read once the story is in it. The
/// others can be reset without changing where the story goes, which makes many states one.
/// `files` has the scripts that are files of their own.
pub(crate) fn live_variables(
    book: &StoryBook,
    files: &BTreeMap<String, Vec<u8>>,
) -> BTreeMap<Id, Vec<bool>> {
    let count = book.variables().len();
    let index = |name: &str| book.variable(name);
    let scenes: Vec<&StoryScene> = book.scenes().collect();
    let place = |id: Id| scenes.iter().position(|scene| scene.id == id);
    let places: BTreeMap<Id, usize> = scenes.iter().map(|s| s.id).zip(0..).collect();

    // Read by the conditions of a scene, and set on entering whatever the value was before.
    let mut live = vec![vec![false; count]; scenes.len()];
    let mut replaced = live.clone();
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); scenes.len()];
    for (at, scene) in scenes.iter().enumerate() {
        // Scripts read whatever the changes on entering did. Those of the game run in every scene.
        for script in book.scripts().iter().chain(&scene.scripts) {
            match code(script, files).and_then(read_by) {
                Some(read) => {
                    for variable in read.into_iter().filter_map(index) {
                        live[at][variable] = true;
                    }
                }
                None => live[at].fill(true),
            }
        }
        let options = scene.choice.iter().flat_map(|choice| &choice.options);
        let mut packs = options.clone();
        if packs.any(|option| option.needs.is_some() || option.gives.is_some())
            && let Some(bag) = index(book.bag())
        {
            live[at][bag] = true;
        }
        let ways = options.map(|option| (&option.when, option.to));
        let ways = ways.chain(scene.exits.iter().map(|exit| (&exit.when, Some(exit.to))));
        for (when, to) in ways {
            match when {
                When::Condition(condition) => {
                    let read = condition.variables().into_iter().filter_map(index);
                    read.for_each(|variable| live[at][variable] = true);
                }
                When::Script(_) => live[at].fill(true),
                When::Always | When::Never => {}
            }
            if let Some(to) = to.and_then(|to| places.get(&to)) {
                before[*to].push(at);
            }
        }
        let mut changed = vec![false; count];
        for change in &scene.changes {
            let first = !std::mem::replace(&mut changed[change.variable], true);
            // A value that does not fit is refused, and the old one stays.
            let kind = &book.variables()[change.variable].type_name;
            replaced[at][change.variable] |=
                first && change.op == VarOp::Set && kind.accepts(&change.value);
        }
    }

    // Whatever is read in a scene must be kept in all scenes that lead there. Persistent
    // variables also lead from any end to the start.
    let start = book.start().and_then(place);
    let lasting = |variable: usize| book.variables()[variable].scope == Scope::Persistent;
    for variable in 0..count {
        let mut open: Vec<usize> = (0..scenes.len()).filter(|at| live[*at][variable]).collect();
        while let Some(at) = open.pop() {
            if replaced[at][variable] {
                continue;
            }
            let to_all = Some(at) == start && lasting(variable);
            let everywhere = 0..if to_all { scenes.len() } else { 0 };
            for from in before[at].iter().copied().chain(everywhere) {
                if !live[from][variable] {
                    live[from][variable] = true;
                    open.push(from);
                }
            }
        }
    }
    scenes.iter().map(|scene| scene.id).zip(live).collect()
}

/// What a script says, if that is known here. Those of mods lie elsewhere.
fn code<'a>(script: &'a SceneScript, files: &'a BTreeMap<String, Vec<u8>>) -> Option<&'a str> {
    if !script.code.trim().is_empty() {
        return Some(&script.code);
    }
    let file = script.file.as_ref().filter(|_| script.owner.is_none())?;
    std::str::from_utf8(files.get(&format!("assets/{file}"))?).ok()
}

/// The variables that a script can read. `None` if it does not name each of them in plain sight, or
/// does anything else that leaves a doubt: then it could be any.
fn read_by(code: &str) -> Option<BTreeSet<&str>> {
    let part_of_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if ["_G", "fenv", "require", "loadstring"]
        .iter()
        .any(|way| code.contains(way))
    {
        return None;
    }
    let mut read = BTreeSet::new();
    let mut rest = code;
    while let Some(at) = rest.find("rowl") {
        let own = !rest[..at].ends_with(part_of_name);
        rest = &rest[at + "rowl".len()..];
        if !own || rest.starts_with(part_of_name) {
            continue;
        }
        rest = rest.strip_prefix('.')?;
        let end = rest.find(|c| !part_of_name(c)).unwrap_or(rest.len());
        let (what, after) = rest.split_at(end);
        rest = after;
        match what {
            "var_get" | "var_change" => {
                let name = after.trim_start().strip_prefix('(')?.trim_start();
                let quote = name.chars().next().filter(|c| matches!(c, '"' | '\''))?;
                let (name, after) = name[1..].split_once(quote)?;
                let plain = name.chars().all(part_of_name);
                if !plain || !after.trim_start().starts_with([',', ')']) {
                    return None;
                }
                read.insert(name);
            }
            "get" | "on" | "play" | "scene" | "set" | "stop" | "var_set" => {}
            _ => return None,
        }
    }
    Some(read)
}

#[cfg(test)]
mod tests {
    use super::read_by;

    #[test]
    fn scripts_tell_what_they_read() {
        let read =
            |code: &'static str| read_by(code).map(|all| all.into_iter().collect::<Vec<_>>());
        let plain = "local a = rowl.var_get('b') + rowl.var_get( \"a\" )\nrowl.var_set('c', a)
            rowl.var_change(\"d\", 'add', 1) rowl.play('x') growl = 1 rowls = 2";
        assert_eq!(read(plain).unwrap(), ["a", "b", "d"]);
        assert_eq!(read("local x = 1").unwrap(), [""; 0]);
        for doubt in [
            "local r = rowl",
            "local get = rowl.var_get",
            "rowl.var_get(name)",
            "rowl.var_get('a' .. b)",
            "rowl.var_get('a\\98')",
            "rowl.var_get 'a'",
            "rowl['var_get']('a')",
            "rowl.call('f')",
            "rowl .var_get('a')",
            "_G.x = 1",
        ] {
            assert_eq!(read(doubt), None, "{doubt}");
        }
    }
}

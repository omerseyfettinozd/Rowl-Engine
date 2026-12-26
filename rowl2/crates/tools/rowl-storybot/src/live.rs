use std::collections::BTreeMap;

use rowl_schema::{Scope, VarOp};
use rowl_story::{StoryBook, StoryScene, When};
use rowl_util::Id;

/// For every scene, the variables that something may still read once the story is in it. The
/// others can be reset without changing where the story goes, which makes many states one.
pub(crate) fn live_variables(book: &StoryBook) -> BTreeMap<Id, Vec<bool>> {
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
        // A script may read any variable by its name, whatever the changes on entering did.
        if !scene.scripts.is_empty() {
            live[at].fill(true);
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

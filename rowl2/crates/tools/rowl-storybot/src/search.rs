use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use rowl_schema::{Scope, Value};
use rowl_story::{Shown, Story, StoryEvent, StoryProblem};
use rowl_util::{Coded, Id};

use crate::live::live_variables;
use crate::project::{Assume, Game};

/// How far the bot goes. Beyond this it says that it has not seen everything.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Different states of the variables per scene.
    pub per_scene: usize,
    /// States in all; every scene gets an equal share, so that the last ones have their turn.
    pub states: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_scene: 10_000,
            states: 1_000_000,
        }
    }
}

/// What the player does to get from one scene to the next.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Move {
    /// Starts a new game; after the first time with what the last game left behind.
    Start,
    /// Clicks some times, then chooses an option if there is one.
    Go {
        /// Number of clicks.
        clicks: u32,
        /// The option.
        choose: Option<Id>,
    },
}

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) parent: Option<usize>,
    pub(crate) step: Move,
    /// The scene the step led to.
    pub(crate) scene: Id,
    /// Whether the story ended there.
    pub(crate) over: bool,
}

/// Everything the bot found. Places are found first on one of the shortest ways.
#[derive(Debug, Default)]
pub struct Walk {
    pub(crate) nodes: Vec<Node>,
    /// The first way to each scene.
    pub(crate) scenes: BTreeMap<Id, usize>,
    /// The first use of each option and edge.
    pub(crate) taken: BTreeMap<Id, usize>,
    /// By scene, the first way to an end there.
    pub(crate) ends: BTreeMap<Id, usize>,
    pub(crate) problems: Vec<(StoryProblem, usize)>,
    /// States visited.
    pub states: usize,
    /// Whether every reachable state was visited.
    pub complete: bool,
}

impl Walk {
    /// The moves from the first start to a node.
    pub(crate) fn way(&self, node: usize) -> Vec<usize> {
        let mut way = vec![node];
        while let Some(parent) = way.last().and_then(|node| self.nodes[*node].parent) {
            way.push(parent);
        }
        way.reverse();
        way
    }
}

fn encode(value: &Value, out: &mut Vec<u8>) {
    let mut part = |tag: u8, bytes: &[u8]| {
        out.push(tag);
        out.extend_from_slice(bytes);
    };
    match value {
        Value::Null => part(0, &[]),
        Value::Bool(value) => part(1, &[u8::from(*value)]),
        Value::Int(value) => part(2, &value.to_le_bytes()),
        Value::UInt(value) => part(3, &value.to_le_bytes()),
        Value::Float(value) => part(4, &value.to_bits().to_le_bytes()),
        Value::Text(value) => {
            part(5, &value.len().to_le_bytes());
            out.extend_from_slice(value.as_bytes());
        }
        Value::List(items) => {
            part(6, &items.len().to_le_bytes());
            items.iter().for_each(|item| encode(item, out));
        }
        Value::Map(items) => {
            part(7, &items.len().to_le_bytes());
            for (key, item) in items {
                encode(&Value::Text(key.clone()), out);
                encode(item, out);
            }
        }
    }
}

struct Search<'a> {
    game: &'a Game,
    per_scene_limit: usize,
    live: BTreeMap<Id, Vec<bool>>,
    walk: Walk,
    seen: HashSet<Vec<u8>>,
    per_scene: HashMap<Id, usize>,
    told: BTreeSet<(Id, Id, &'static str)>,
    queue: VecDeque<(Story, usize)>,
}

/// Visits every state a player can reach, the nearest first, by playing the story itself.
///
/// After an end it starts again with the persistent variables, so what only opens in a second
/// game is found as well.
pub fn explore(game: &Game, limits: Limits) -> Walk {
    let share = limits.states / game.book.scenes().len().max(1);
    let per_scene = limits.per_scene.min(share).max(1);
    let mut search = Search {
        game,
        per_scene_limit: per_scene,
        live: live_variables(&game.book),
        walk: Walk {
            complete: true,
            ..Walk::default()
        },
        seen: HashSet::new(),
        per_scene: HashMap::new(),
        told: BTreeSet::new(),
        queue: VecDeque::new(),
    };
    let mut story = Story::new(Arc::clone(&game.book), Some(Arc::new(Assume)));
    if story.start() {
        let events = story.take_events();
        search.arrive(story, &events, None, Move::Start);
    }
    while let Some((story, node)) = search.queue.pop_front() {
        search.walk.states += 1;
        search.leave(story, node);
    }
    search.walk
}

impl Search<'_> {
    /// Notes what the way to a new place showed, and goes on from there if it is new.
    fn arrive(&mut self, mut story: Story, events: &[StoryEvent], from: Option<usize>, step: Move) {
        let Some(scene) = story.scene().map(|scene| scene.id) else {
            return;
        };
        let node = self.walk.nodes.len();
        self.note(events, node);
        if story.is_over() {
            self.walk.ends.entry(scene).or_insert(node);
        }
        story.clear_past();
        self.forget(&mut story, scene);
        let mut key = scene.to_bytes().to_vec();
        key.push(u8::from(story.is_over()));
        for scope in [Scope::Game, Scope::Persistent] {
            for value in story.values(scope).values() {
                encode(value, &mut key);
            }
        }
        let new = !self.seen.contains(&key);
        let count = self.per_scene.entry(scene).or_default();
        let room = *count < self.per_scene_limit;
        self.walk.complete &= room || !new;
        // A place seen for the first time on the way needs its node, even if the state is old.
        self.walk.nodes.push(Node {
            parent: from,
            step,
            scene,
            over: story.is_over(),
        });
        if new && room {
            *count += 1;
            self.seen.insert(key);
            self.queue.push_back((story, node));
        }
    }

    fn note(&mut self, events: &[StoryEvent], node: usize) {
        for event in events {
            match event {
                StoryEvent::Enter(scene) => {
                    self.walk.scenes.entry(*scene).or_insert(node);
                }
                StoryEvent::Exit { by: Some(by), .. } => {
                    self.walk.taken.entry(*by).or_insert(node);
                }
                StoryEvent::Chosen { option, .. } => {
                    self.walk.taken.entry(*option).or_insert(node);
                }
                StoryEvent::Problem(problem) => {
                    let code = problem.error.code().as_str();
                    if self.told.insert((problem.scene, problem.place, code)) {
                        self.walk.problems.push((problem.clone(), node));
                    }
                }
                _ => {}
            }
        }
    }

    /// Resets the variables that nothing will read any more.
    fn forget(&self, story: &mut Story, scene: Id) {
        let Some(live) = self.live.get(&scene) else {
            return;
        };
        for (variable, live) in self.game.book.variables().iter().zip(live) {
            if !live {
                story.set_variable(&variable.name, &variable.default);
            }
        }
    }

    /// Follows every way out of a place.
    fn leave(&mut self, mut story: Story, node: usize) {
        let from = Some(node);
        if story.is_over() {
            story.start();
            let events = story.take_events();
            self.arrive(story, &events, from, Move::Start);
            return;
        }
        let mut clicks = 0;
        loop {
            let options = story.menu().map(|menu| {
                let open = menu.filter(|(_, shown)| *shown == Shown::Open);
                open.map(|(option, _)| option.id).collect::<Vec<_>>()
            });
            if let Some(options) = options {
                for option in options {
                    let mut next = story.clone();
                    next.choose(option);
                    let events = next.take_events();
                    let choose = Some(option);
                    self.arrive(next, &events, from, Move::Go { clicks, choose });
                }
                return;
            }
            story.advance();
            clicks += 1;
            let events = story.take_events();
            let moved = |event: &StoryEvent| matches!(event, StoryEvent::Exit { .. });
            if story.is_over() || events.iter().any(moved) {
                let choose = None;
                self.arrive(story, &events, from, Move::Go { clicks, choose });
                return;
            }
            self.note(&events, node);
        }
    }
}

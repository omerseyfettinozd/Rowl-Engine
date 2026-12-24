use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use rowl_module::EventTypeId;
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_runtime::Runtime;
use rowl_schema::{Position, Scope, Value};
use rowl_story::Story;
use rowl_util::Id;

use crate::project::{Game, GameError};
use crate::search::{Move, Node, Walk};

/// Deleted scenes that are tried; each one means reading the project again.
const MAX_DELETED: usize = 20;
const SLOT: &str = "bot";
const FILE: &str = "save-bot.json";

/// Something the engine did that it should not have done.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineProblem {
    /// What went wrong.
    pub what: String,
    pub(crate) node: usize,
}

/// What playing in the engine showed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineResult {
    /// Ways played from the start.
    pub ways: usize,
    /// Frames that ran.
    pub frames: u64,
    /// Times the game was saved and loaded.
    pub loads: usize,
    /// Scenes that were deleted to see where a save made there goes on.
    pub deleted: usize,
    /// What went wrong.
    pub problems: Vec<EngineProblem>,
}

/// The part of a story that has to be the same after loading and in both players.
#[derive(Debug, PartialEq)]
struct Now {
    position: Option<Position>,
    game: BTreeMap<Id, Value>,
    persistent: BTreeMap<Id, Value>,
    menu: bool,
    over: bool,
}

fn now(story: &Story) -> Now {
    Now {
        position: story.position(),
        game: story.values(Scope::Game),
        persistent: story.values(Scope::Persistent),
        menu: story.menu().is_some(),
        over: story.is_over(),
    }
}

struct Player {
    runtime: Runtime,
    saves: Arc<MemoryStorage>,
    failed: Arc<Mutex<Vec<String>>>,
}

/// Collects what the engine reports as an error.
struct Failures(Arc<Mutex<Vec<String>>>);

impl rowl_module::EventSink for Failures {
    fn accept(&mut self, desc: &rowl_module::EventTypeDesc, event: &rowl_module::EventRecord) {
        if matches!(&*desc.name, "rowl.engine.error" | "rowl.save.failed")
            && let (Some(Value::Text(text)), Ok(mut all)) =
                (event.data.get("message"), self.0.lock())
        {
            all.push(text.clone());
        }
    }
}

impl Player {
    fn new(game: &Game) -> Result<Self, GameError> {
        let saves = Arc::new(MemoryStorage::default());
        let failed = Arc::default();
        let sink = Failures(Arc::clone(&failed));
        Ok(Self {
            runtime: game.start(saves.clone(), sink)?,
            saves,
            failed,
        })
    }

    /// Sends an event and runs the frame that handles it. The error is a sentence.
    fn send(&mut self, name: &str, data: Option<(&str, Value)>) -> Result<(), String> {
        self.send_with(name, data, None)
    }

    /// The same for something that needs its own random numbers.
    fn send_with(
        &mut self,
        name: &str,
        data: Option<(&str, Value)>,
        seed: Option<u64>,
    ) -> Result<(), String> {
        let kind: Option<EventTypeId> = self.runtime.assembly().event(name);
        let kind = kind.ok_or_else(|| format!("the engine does not know `{name}`"))?;
        let seed = seed.map(|seed| ("seed", Value::Int(seed.cast_signed())));
        let data = data.into_iter().chain(seed);
        let data = data.map(|(field, value)| (field.to_owned(), value));
        let sent = self.runtime.emit(kind, data.collect());
        sent.map_err(|problems| problems.join("; "))?;
        // A step is recorded in the frame after it, and saving comes before the story moves.
        for _ in 0..2 {
            let done = self.runtime.frame(1.0 / 60.0);
            done.map_err(|error| error.message)?;
        }
        let failed = self.failed.lock().map(|mut all| std::mem::take(&mut *all));
        match failed.unwrap_or_default().join("; ") {
            none if none.is_empty() => Ok(()),
            some => Err(some),
        }
    }

    fn story(&self) -> Result<&Story, String> {
        let story = self.runtime.assembly().resources.get();
        story.ok_or_else(|| "the engine has no story".to_owned())
    }

    fn slot(&mut self, name: &str) -> Result<(), String> {
        self.send(name, Some(("slot", Value::Text(SLOT.to_owned()))))
    }

    /// Saves, loads and compares. Returns the save.
    fn reload(&mut self) -> Result<Vec<u8>, String> {
        let before = (now(self.story()?), self.runtime.scene().state());
        self.slot("rowl.save.write")?;
        let path = RelPath::new(FILE).map_err(|error| error.to_string())?;
        let bytes = self.saves.read(&path, u64::MAX);
        let bytes = bytes.map_err(|error| error.to_string())?;
        self.slot("rowl.save.load")?;
        let mut after = (now(self.story()?), self.runtime.scene().state());
        // The menu and the end come one click after the last line, which is what is saved.
        if (before.0.menu && !after.0.menu) || (before.0.over && !after.0.over) {
            self.send("rowl.story.advance", None)?;
            after.0 = now(self.story()?);
        }
        // An option that leads nowhere ends the story after its question; that is asked again then.
        if before.0.over && after.0.menu {
            (after.0.over, after.0.menu) = (true, false);
        }
        if before == after {
            Ok(bytes)
        } else {
            Err(format!(
                "loading a save gave {after:?} instead of {before:?}"
            ))
        }
    }
}

/// Plays the shortest ways to everything the bot found in the real engine, next to a story of
/// its own that has to stay the same. In every scene it saves and loads. Then it deletes scenes
/// and loads the saves that were made there. Stops after about `max_frames`.
pub fn play(game: &Game, walk: &Walk, max_frames: u64) -> Result<EngineResult, GameError> {
    play_while(game, walk, max_frames, &|| true)
}

/// Like [`play`], but only as long as somebody wants to know.
pub fn play_while(
    game: &Game,
    walk: &Walk,
    max_frames: u64,
    goes_on: &dyn Fn() -> bool,
) -> Result<EngineResult, GameError> {
    let mut result = EngineResult::default();
    let mut saves = BTreeMap::new();
    let mut checked = BTreeSet::new();
    for way in longest_ways(walk) {
        if result.frames >= max_frames {
            break;
        }
        let mut player = Player::new(game)?;
        let mut story = Story::new(Arc::clone(&game.book), Some(game.scripts()));
        result.ways += 1;
        for node in way {
            if !goes_on() {
                return Ok(result);
            }
            let done = step(&mut player, &mut story, &walk.nodes[node]);
            // Ways share their beginning; loading is tried once per place.
            let done = done.and_then(|()| {
                if checked.insert(node) {
                    result.loads += 1;
                    let save = player.reload()?;
                    saves.entry(walk.nodes[node].scene).or_insert((node, save));
                }
                Ok(())
            });
            if let Err(what) = done {
                let problem = EngineProblem { what, node };
                // Ways with the same beginning fail at the same place.
                if !result.problems.contains(&problem) {
                    result.problems.push(problem);
                }
                break;
            }
        }
        result.frames += player.runtime.time().frame;
    }
    // Spread over the story when there are too many.
    let every = saves.len().div_ceil(MAX_DELETED).max(1);
    for (scene, (node, save)) in saves.into_iter().step_by(every) {
        if !goes_on() {
            break;
        }
        // Without a start scene there is no game.
        let Ok(changed) = game.without(scene) else {
            continue;
        };
        result.deleted += 1;
        if let Err(what) = go_on_without(&changed, &save)? {
            let what = format!("after deleting the scene: {what}");
            result.problems.push(EngineProblem { what, node });
        }
    }
    Ok(result)
}

/// The ways to all finds, without those that are the beginning of another one.
fn longest_ways(walk: &Walk) -> Vec<Vec<usize>> {
    let finds = walk.scenes.values().chain(walk.taken.values());
    let finds: BTreeSet<usize> = finds.chain(walk.ends.values()).copied().collect();
    let mut passed = BTreeSet::new();
    let mut ways = Vec::new();
    // Later nodes are never on the way to earlier ones.
    for find in finds.into_iter().rev() {
        if !passed.contains(&find) {
            let way = walk.way(find);
            passed.extend(way.iter().copied());
            ways.push(way);
        }
    }
    ways.reverse();
    ways
}

/// Makes a move on both sides and compares.
fn step(player: &mut Player, story: &mut Story, node: &Node) -> Result<(), String> {
    let mut seeds = node.seeds.iter().copied();
    let mut seed = |story: &mut Story| {
        let seed = seeds.next().flatten();
        if let Some(seed) = seed {
            story.shake(seed);
        }
        seed
    };
    match node.step {
        Move::Start => {
            seed(story);
            // The engine would take other ones each time.
            let dice = match story.dice() {
                Some((_, Value::Int(dice))) => Some(dice.cast_unsigned()),
                _ => None,
            };
            player.send_with("rowl.story.start", None, dice)?;
            story.start();
        }
        Move::Go { clicks, choose } => {
            for _ in 0..clicks {
                let seed = seed(story);
                player.send_with("rowl.story.advance", None, seed)?;
                story.advance();
            }
            if let Some(option) = choose {
                let data = Some(("option", Value::Text(option.to_string())));
                let seed = seed(story);
                player.send_with("rowl.story.choose", data, seed)?;
                story.choose(option);
            }
        }
    }
    let (engine, bot) = (now(player.story()?), now(story));
    if engine != bot {
        return Err(format!("the engine is at {engine:?}, the bot at {bot:?}"));
    }
    let objects = story.scene().map_or(0, |scene| scene.doc().objects.len());
    let live = player.runtime.scene().len();
    if live != objects {
        return Err(format!("{live} objects are live instead of {objects}"));
    }
    Ok(())
}

/// Loads a save made in a scene that is gone, and plays on for a moment.
fn go_on_without(game: &Game, save: &[u8]) -> Result<Result<(), String>, GameError> {
    let mut player = Player::new(game)?;
    let mut try_it = || {
        let path = RelPath::new(FILE).map_err(|error| error.to_string())?;
        let written = player.saves.write(&path, save);
        written.map_err(|error| error.to_string())?;
        player.slot("rowl.save.load")?;
        if player.story()?.scene().is_none() {
            return Err("the game does not go on".to_owned());
        }
        player.send("rowl.story.advance", None)
    };
    Ok(try_it())
}

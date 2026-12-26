use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use rowl_mods::{Change, changes};
use rowl_module::{
    Access, EventPolicy, EventRecord, EventTypeDesc, EventTypeId, Module, ModuleKind,
    ModuleManifest, RegisterErrorKind, Registrar, Stage, System, SystemCtx, SystemDesc,
    SystemError,
};
use rowl_platform::{AchievementSink, Storage};
use rowl_schema::{
    FieldSchema, FieldType, Playing, Position, Profile, ProjectSet, ResumeVia, Save, SaveLabel,
    SavedMod, Scope, Unlock, Value,
};
use rowl_story::{ExtraKind, Extras, FLOW, Goals, Past, Story, start_scene};
use rowl_util::{Coded, Id};

use crate::files::{SaveError, SaveFiles};
use crate::rollback::{Moment, Rollback};
use crate::signature::SaveKey;
use crate::time::utc_text;

/// What plays right now, by channel. The audio system keeps it up to date; after
/// `rowl.scene.resume` it plays what stands here instead.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NowPlaying(pub BTreeMap<String, Playing>);

/// What saving needs from outside the engine.
pub struct SaveSetup {
    /// The folder of this game's saves.
    pub storage: Arc<dyn Storage>,
    /// A random id of this device. It must not lie in a folder that is copied between devices.
    pub device: Id,
    /// What the export wrote into the game for signing.
    pub secret: Vec<u8>,
    /// The time since 1970.
    pub clock: Box<dyn Fn() -> Duration + Send>,
    /// The store the game came from, if it keeps achievements.
    pub store: Option<Arc<dyn AchievementSink>>,
}

impl fmt::Debug for SaveSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SaveSetup(..)")
    }
}

/// The lines the player has read in any save, by content id. A line is among them from the frame
/// after the one that shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadLines(pub BTreeSet<Id>);

/// What the player has set, by name, for all saves. It is there from the first frame on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerSettings(pub BTreeMap<String, Value>);

/// What the player has achieved in any save, by the id of the achievement or of another extra, with
/// the UTC time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unlocked(pub BTreeMap<Id, String>);

/// The images that the player has seen of those entries of the gallery that open image by image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeenImages(pub BTreeMap<Id, Vec<String>>);

/// Whether the player sees a part of the story again, begun by `rowl.story.start` with `replay`.
/// Nothing of it is noted, neither in a save nor in the profile, until `rowl.save.leave`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Replay {
    /// It is so.
    pub on: bool,
    /// A game waits and goes on after that.
    pub waits: bool,
}

/// Seconds until a store that could not be reached is asked again.
const AGAIN: f64 = 30.0;

/// Saves, loads and goes back, and keeps the player's profile.
///
/// It obeys `rowl.save.write` and `rowl.save.load` with a `slot`, `rowl.save.back`, and
/// `rowl.save.leave` for the end of a [`Replay`], `rowl.save.flush`, to be sent before the app may be stopped. `rowl.save.setting` with a `name`
/// changes one of the [`PlayerSettings`] to its `value`, or forgets it without one. [`SaveFiles`]
/// is a service, for showing the slots, and [`ReadLines`] a resource.
///
/// Achievements are noted here as well, and what opens in the gallery and the music room:
/// `rowl.extra.unlocked` tells of each once, [`Unlocked`] has them all. `rowl.extra.met` tells that
/// the player sees or hears an `asset`. A save that somebody changed gives none.
#[derive(Debug)]
pub struct SaveModule {
    manifest: ModuleManifest,
    project: Arc<ProjectSet>,
    setup: Option<SaveSetup>,
    mods: Vec<SavedMod>,
}

impl SaveModule {
    /// Saving for the game `project`, which must have a project file.
    pub fn new(project: Arc<ProjectSet>, setup: SaveSetup) -> Result<Self, RegisterErrorKind> {
        let id = |name: &str| {
            let bad = |_| RegisterErrorKind::Namespace(name.to_owned());
            name.parse().map_err(bad)
        };
        let manifest = ModuleManifest {
            id: id("rowl.save")?,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            depends: vec![id("rowl.story")?],
            kind: ModuleKind::Builtin,
        };
        Ok(Self {
            manifest,
            project,
            setup: Some(setup),
            mods: Vec::new(),
        })
    }

    /// Saves remember that the game is played with these mods, in load order.
    #[must_use]
    pub fn with_mods(mut self, mods: Vec<SavedMod>) -> Self {
        self.mods = mods;
        self
    }
}

fn event(
    registrar: &mut Registrar<'_>,
    name: &str,
    fields: &[(&str, FieldType)],
    scripts: bool,
) -> Result<EventTypeId, RegisterErrorKind> {
    let fields = fields.iter();
    registrar.event(EventTypeDesc {
        name: name.to_owned(),
        fields: fields
            .map(|(name, kind)| FieldSchema::new(*name, kind.clone()))
            .collect(),
        private: Vec::new(),
        policy: EventPolicy {
            scripts,
            editor: true,
            telemetry: true,
        },
    })
}

impl Module for SaveModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let info = self.project.project().zip(self.setup.take());
        let Some((info, setup)) = info else {
            return Err(RegisterErrorKind::UnknownKind("project".to_owned()));
        };
        let key = info
            .save_signing
            .then(|| SaveKey::new(info.id, &setup.secret));
        let files = Arc::new(SaveFiles::new(setup.storage, info.id, key));
        registrar.service(Arc::clone(&files))?;
        registrar.resource(NowPlaying::default())?;
        registrar.resource(ReadLines::default())?;
        registrar.resource(PlayerSettings::default())?;
        registrar.resource(Unlocked::default())?;
        registrar.resource(SeenImages::default())?;
        registrar.resource(Replay::default())?;

        let slot = [("slot", FieldType::Text)];
        let setting = [("name", FieldType::Text), ("value", FieldType::Any)];
        let loaded = [
            ("slot", FieldType::Text),
            ("scene", FieldType::Id),
            ("via", FieldType::Text),
            ("modified", FieldType::Bool),
            ("gone_mods", FieldType::Text),
            ("changed_mods", FieldType::Text),
        ];
        let failed = [
            ("slot", FieldType::Text),
            ("code", FieldType::Text),
            ("message", FieldType::Text),
        ];
        let unlocked = [
            ("kind", FieldType::Text),
            ("id", FieldType::Id),
            ("name", FieldType::Text),
        ];
        let met = [("asset", FieldType::Text)];
        let keeper = Keeper {
            goals: None,
            extras: Extras::default(),
            store: setup.store,
            asked: 0.0,
            files,
            project: Arc::clone(&self.project),
            mods: self.mods.clone(),
            device: setup.device,
            clock: setup.clock,
            rollback: Rollback::new(info.rollback_steps, Vec::new()),
            last: None,
            playtime_s: 0.0,
            modified: false,
            beneath: None,
            profile: None,
            later: Vec::new(),
            events: Events {
                write: event(registrar, "rowl.save.write", &slot, false)?,
                load: event(registrar, "rowl.save.load", &slot, false)?,
                back: event(registrar, "rowl.save.back", &[], false)?,
                leave: event(registrar, "rowl.save.leave", &[], false)?,
                flush: event(registrar, "rowl.save.flush", &[], false)?,
                setting: event(registrar, "rowl.save.setting", &setting, false)?,
                written: event(registrar, "rowl.save.written", &slot, true)?,
                loaded: event(registrar, "rowl.save.loaded", &loaded, true)?,
                failed: event(registrar, "rowl.save.failed", &failed, false)?,
                unlocked: event(registrar, "rowl.extra.unlocked", &unlocked, true)?,
                met: event(registrar, "rowl.extra.met", &met, false)?,
                start: registrar.lookup_event("rowl.story.start")?,
                enter: registrar.lookup_event("rowl.scene.enter")?,
                line: registrar.lookup_event("rowl.story.line_shown")?,
                end: registrar.lookup_event("rowl.story.end")?,
            },
        };
        let e = &keeper.events;
        let mut access = Access::new()
            .writes_res::<Story>()
            .writes_res::<NowPlaying>()
            .writes_res::<ReadLines>()
            .writes_res::<PlayerSettings>()
            .writes_res::<Unlocked>()
            .writes_res::<SeenImages>()
            .writes_res::<Replay>();
        for kind in [
            e.write, e.load, e.back, e.leave, e.flush, e.setting, e.start, e.enter, e.line, e.end,
            e.met,
        ] {
            access = access.listens(kind);
        }
        for kind in [e.written, e.loaded, e.failed, e.unlocked] {
            access = access.emits(kind);
        }
        let mut desc = SystemDesc::new("rowl.save.keeper", Stage::Story, access);
        // What it reads is settled then: the story has not moved yet in this frame.
        desc.before.push(FLOW.to_owned());
        registrar.system(desc, keeper)
    }
}

struct Events {
    write: EventTypeId,
    load: EventTypeId,
    back: EventTypeId,
    leave: EventTypeId,
    flush: EventTypeId,
    setting: EventTypeId,
    written: EventTypeId,
    loaded: EventTypeId,
    failed: EventTypeId,
    unlocked: EventTypeId,
    met: EventTypeId,
    start: EventTypeId,
    enter: EventTypeId,
    line: EventTypeId,
    end: EventTypeId,
}

/// The profile while the game runs.
struct Player {
    profile: Profile,
    /// Something is not in the file yet.
    dirty: bool,
    /// The file is of a newer version or of another game and has to stay as it is.
    keep_file: bool,
}

/// What waits while the player sees a part of the story again.
struct Beneath {
    /// Without one no game was running.
    game: Option<Game>,
    persistent: BTreeMap<Id, Value>,
}

/// A game as it stands.
#[derive(Clone)]
struct Game {
    now: Moment,
    /// The way back.
    steps: Vec<rowl_schema::RollbackStep>,
    playtime_s: f64,
    modified: bool,
    label: SaveLabel,
}

struct Keeper {
    files: Arc<SaveFiles>,
    project: Arc<ProjectSet>,
    mods: Vec<SavedMod>,
    device: Id,
    clock: Box<dyn Fn() -> Duration + Send>,
    rollback: Rollback,
    /// The moment the last recorded step led to.
    last: Option<Moment>,
    playtime_s: f64,
    modified: bool,
    /// While a part of the story is seen again. Nothing of that is ever written.
    beneath: Option<Beneath>,
    /// `None` until the first frame.
    profile: Option<Player>,
    /// Asked for after a new game in the same frame, which the story starts only after us.
    later: Vec<EventRecord>,
    /// `None` until the first frame.
    goals: Option<Goals>,
    extras: Extras,
    store: Option<Arc<dyn AchievementSink>>,
    /// Seconds since the store was asked the last time.
    asked: f64,
    events: Events,
}

type Data = BTreeMap<String, Value>;

fn data<const N: usize>(fields: [(&str, Value); N]) -> Data {
    let fields = fields.into_iter();
    fields
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// The game as it stands. `state` is that of the live scene.
fn moment(story: &Story, playing: &NowPlaying, state: State) -> Option<Moment> {
    Some(Moment {
        position: story.position()?,
        variables: {
            let mut variables = story.values(Scope::Game);
            variables.extend(story.dice());
            variables
        },
        state,
        audio: playing.0.clone(),
        trail: story.trail().to_vec(),
        history: story.history().to_vec(),
    })
}

/// By component id, the changed fields.
type State = BTreeMap<Id, Data>;

impl System for Keeper {
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let mut out = Vec::new();
        if self.profile.is_none() {
            let player = self.read_profile(&mut out);
            let story = cx.res.get_mut::<Story>()?;
            story.set_persistent(&player.profile.persistent_vars);
            cx.res.get_mut::<ReadLines>()?.0 = player.profile.read_lines.iter().copied().collect();
            cx.res.get_mut::<PlayerSettings>()?.0 = player.profile.settings.clone();
            let unlocked = player.profile.unlocked_extras.iter();
            cx.res.get_mut::<Unlocked>()?.0 = unlocked
                .map(|(id, unlock)| (*id, unlock.unlocked_at.clone()))
                .collect();
            let seen = player.profile.unlocked_extras.iter();
            let seen = seen.filter(|(_, unlock)| !unlock.images.is_empty());
            cx.res.get_mut::<SeenImages>()?.0 = seen
                .map(|(id, unlock)| (*id, unlock.images.clone()))
                .collect();
            let book = cx.res.get::<Story>()?.book();
            self.goals = Some(Goals::new(&self.project, book));
            self.extras = Extras::new(&self.project, book);
            self.profile = Some(player);
            self.tell_store();
        }
        let story = cx.res.get::<Story>()?;
        if story.scene().is_some() && !story.is_over() {
            self.playtime_s += cx.time.delta;
        }
        let mut events = std::mem::take(&mut self.later);
        events.extend(cx.events.read());
        let met = events.iter().filter(|event| event.kind == self.events.met);
        let met = met.filter_map(|event| match event.data.get("asset") {
            Some(Value::Text(asset)) => Some(asset.clone()),
            _ => None,
        });
        let met: Vec<String> = met.collect();
        if !events.is_empty() {
            self.handle(cx, events, &mut out)?;
        }
        self.unlock(cx, &met, &mut out)?;
        self.asked += cx.time.delta;
        if self.asked >= AGAIN {
            self.tell_store();
        }
        for (kind, data) in out {
            cx.events.emit(kind, data)?;
        }
        Ok(())
    }
}

type Out = Vec<(EventTypeId, Data)>;

impl Keeper {
    fn handle(
        &mut self,
        cx: &mut SystemCtx<'_>,
        events: Vec<EventRecord>,
        out: &mut Out,
    ) -> Result<(), SystemError> {
        // The story's own events are from the last frame and come first. Together they are one
        // step, however many lines it showed.
        let mut state = cx.scene.objects().state();
        let mut stepped = false;
        let mut ended = false;
        for event in &events {
            if event.kind == self.events.enter {
                stepped = true;
            } else if event.kind == self.events.end {
                ended = true;
            } else if event.kind == self.events.line
                && event.data.get("again") != Some(&Value::Bool(true))
            {
                stepped = true;
                if let Some(Value::Text(line)) = event.data.get("line") {
                    self.saw(cx.res.get_mut::<ReadLines>()?, line.parse().ok());
                }
            }
        }
        if stepped {
            let now = moment(
                cx.res.get::<Story>()?,
                cx.res.get::<NowPlaying>()?,
                state.clone(),
            );
            if let (Some(last), Some(now)) = (&self.last, &now) {
                self.rollback.record(last, now);
            }
            self.last = now;
        }
        self.note_persistent(cx.res.get::<Story>()?);
        if ended {
            self.flush("", out);
        }
        let mut events = events.into_iter();
        while let Some(event) = events.next() {
            let slot = match event.data.get("slot") {
                Some(Value::Text(slot)) => slot.as_str(),
                _ => "",
            };
            let done = if event.kind == self.events.start {
                if start_scene(cx.res.get::<Story>()?.book(), &event.data).is_none() {
                    continue;
                }
                match event.data.get("replay") {
                    Some(Value::Bool(true)) => self.put_aside(cx, &state)?,
                    _ => {
                        self.forget(cx)?;
                    }
                }
                self.rollback = Rollback::new(self.limit(), Vec::new());
                self.last = None;
                self.playtime_s = 0.0;
                self.modified = false;
                let requests = events.filter(|event| event.kind != self.events.start);
                self.later = requests.collect();
                return Ok(());
            } else if event.kind == self.events.write {
                let story = cx.res.get::<Story>()?;
                let now = moment(story, cx.res.get::<NowPlaying>()?, state.clone());
                self.write(slot, story, now, out)
            } else if event.kind == self.events.load {
                match self.load(slot, cx, out)? {
                    Ok(loaded) => {
                        state = loaded;
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            } else if event.kind == self.events.back {
                if let Some(old) = self.back(cx)? {
                    state = old;
                }
                Ok(())
            } else if event.kind == self.events.leave {
                if let Some(old) = self.come_back(cx)? {
                    state = old;
                }
                Ok(())
            } else if event.kind == self.events.setting {
                self.set(&event.data, cx.res.get_mut::<PlayerSettings>()?);
                Ok(())
            } else if event.kind == self.events.flush {
                self.tell_store();
                self.flush(slot, out);
                Ok(())
            } else {
                Ok(())
            };
            if let Err(error) = done {
                self.failed(slot, &error, out);
            }
        }
        Ok(())
    }

    /// Notes what the player has achieved since the last frame, and what opened. `met` was seen or
    /// heard.
    fn unlock(
        &mut self,
        cx: &mut SystemCtx<'_>,
        met: &[String],
        out: &mut Out,
    ) -> Result<(), SystemError> {
        // Before the story begins every variable has its first value, which says nothing.
        let story = cx.res.get::<Story>()?;
        let (Some(goals), Some(player)) = (&self.goals, &mut self.profile) else {
            return Ok(());
        };
        if self.modified || self.beneath.is_some() || story.scene().is_none() {
            return Ok(());
        }
        let there = &mut player.profile.unlocked_extras;
        let new = goals
            .reached(story)
            .filter(|goal| !there.contains_key(&goal.id));
        let mut new: Vec<_> = new
            .map(|goal| ("achievement", goal.id, goal.name.clone()))
            .collect();
        let goals = new.len();
        // What opened some other way before stays as open as it was.
        let reached = self.extras.reached(story);
        let reached = reached.filter(|own| !there.contains_key(&own.id));
        new.extend(reached.map(|own| (own.kind.name(), own.id, own.name.clone())));
        let mut seen: Vec<(Id, &String)> = Vec::new();
        for asset in met {
            for own in self.extras.met(asset) {
                let before = there.get(&own.id);
                if before.is_none() && new.iter().all(|(_, id, _)| *id != own.id) {
                    new.push((own.kind.name(), own.id, own.name.clone()));
                }
                // An entry without any was opened as a whole, by an older version of the game.
                let whole = before.is_some_and(|before| before.images.is_empty());
                let known = before.is_some_and(|before| before.images.contains(asset));
                if own.kind == ExtraKind::Picture && !whole && !known {
                    seen.push((own.id, asset));
                }
            }
        }
        if new.is_empty() && seen.is_empty() {
            return Ok(());
        }
        let now = utc_text((self.clock)());
        let unlocked = cx.res.get_mut::<Unlocked>()?;
        for (at, (kind, id, name)) in new.into_iter().enumerate() {
            let unlock = Unlock {
                unlocked_at: now.clone(),
                images: Vec::new(),
                extra: BTreeMap::new(),
            };
            there.insert(id, unlock);
            if at < goals {
                player.profile.pending_platform_sync.push(id);
            }
            unlocked.0.insert(id, now.clone());
            let fields = [
                ("kind", Value::Text(kind.to_owned())),
                ("id", Value::Text(id.to_string())),
                ("name", Value::Text(name)),
            ];
            out.push((self.events.unlocked, data(fields)));
        }
        let images = &mut cx.res.get_mut::<SeenImages>()?.0;
        for (id, image) in seen {
            if let Some(unlock) = there.get_mut(&id)
                && !unlock.images.contains(image)
            {
                unlock.images.push(image.clone());
                images.insert(id, unlock.images.clone());
            }
        }
        player.dirty = true;
        if goals > 0 {
            self.tell_store();
        }
        self.flush("", out);
        Ok(())
    }

    /// Tells the store what it does not have for certain. Achievements that it has no name for
    /// stay: another version of the game may know one.
    fn tell_store(&mut self) {
        self.asked = 0.0;
        let (Some(store), Some(goals), Some(player)) =
            (&self.store, &self.goals, &mut self.profile)
        else {
            return;
        };
        let pending = &mut player.profile.pending_platform_sync;
        let before = pending.len();
        pending.retain(|id| {
            let goal = goals.all().find(|goal| goal.id == *id);
            let name = goal.and_then(|goal| goal.platform_ids.get(store.platform()));
            !name.is_some_and(|name| !name.is_empty() && store.unlock(name))
        });
        player.dirty |= pending.len() != before;
    }

    /// A part of the story is seen again. What runs now goes on after that.
    fn put_aside(&mut self, cx: &mut SystemCtx<'_>, state: &State) -> Result<(), SystemError> {
        if self.beneath.is_some() {
            return Ok(());
        }
        let story = cx.res.get::<Story>()?;
        let playing = cx.res.get::<NowPlaying>()?;
        let runs = story.scene().is_some() && !story.is_over();
        let now = runs.then(|| moment(story, playing, state.clone()));
        let game = now.flatten().map(|now| self.game(story, now));
        let persistent = story.values(Scope::Persistent);
        *cx.res.get_mut::<Replay>()? = Replay {
            on: true,
            waits: game.is_some(),
        };
        self.beneath = Some(Beneath { game, persistent });
        Ok(())
    }

    /// Another game takes the place of what was seen again, and of what waited.
    fn forget(&mut self, cx: &mut SystemCtx<'_>) -> Result<Option<Game>, SystemError> {
        let Some(beneath) = self.beneath.take() else {
            return Ok(None);
        };
        *cx.res.get_mut::<Replay>()? = Replay::default();
        let story = cx.res.get_mut::<Story>()?;
        story.set_persistent(&beneath.persistent);
        Ok(beneath.game)
    }

    /// The game that waited goes on. Returns the state of the scene, as `load` does. Without one
    /// the story stays where it is, still not to be noted, until another begins.
    fn come_back(&mut self, cx: &mut SystemCtx<'_>) -> Result<Option<State>, SystemError> {
        if !matches!(&self.beneath, Some(Beneath { game: Some(_), .. })) {
            return Ok(None);
        }
        let Some(game) = self.forget(cx)? else {
            return Ok(None);
        };
        let state = game.now.state.clone();
        if !resume(cx, game.now)? {
            return Ok(None);
        }
        self.last = moment(
            cx.res.get::<Story>()?,
            cx.res.get::<NowPlaying>()?,
            state.clone(),
        );
        self.rollback = Rollback::new(self.limit(), game.steps);
        self.playtime_s = game.playtime_s;
        self.modified = game.modified;
        Ok(Some(state))
    }

    fn limit(&self) -> u32 {
        self.project.project().map_or(0, |info| info.rollback_steps)
    }

    fn failed(&self, slot: &str, error: &SaveError, out: &mut Out) {
        let fields = [
            ("slot", Value::Text(slot.to_owned())),
            ("code", Value::Text(error.code().to_string())),
            ("message", Value::Text(error.to_string())),
        ];
        out.push((self.events.failed, data(fields)));
    }

    fn write(
        &mut self,
        slot: &str,
        story: &Story,
        now: Option<Moment>,
        out: &mut Out,
    ) -> Result<(), SaveError> {
        // What is seen again is no game; the one that waits is.
        let game = match &self.beneath {
            Some(beneath) => beneath.game.clone(),
            None => now.map(|now| self.game(story, now)),
        };
        let game = game.ok_or(SaveError::NoScene)?;
        let info = self.project.project().ok_or(SaveError::NoScene)?;
        let mut save = Save {
            save_id: Id::new_v7(),
            device_id: self.device,
            game_id: info.id,
            game_version: info.version.clone(),
            saved_at: utc_text((self.clock)()),
            playtime_s: game.playtime_s,
            label: game.label,
            mods: self.mods.clone(),
            position: game.now.position.clone(),
            variables: BTreeMap::new(),
            state: BTreeMap::new(),
            audio: BTreeMap::new(),
            trail: Vec::new(),
            history: Vec::new(),
            rollback: game.steps,
            modified: game.modified,
            signature: None,
            extra: BTreeMap::new(),
        };
        game.now.store(&mut save);
        self.files.write(slot, save)?;
        let slot_value = Value::Text(slot.to_owned());
        out.push((self.events.written, data([("slot", slot_value)])));
        self.flush(slot, out);
        Ok(())
    }

    fn game(&self, story: &Story, now: Moment) -> Game {
        Game {
            steps: self.steps_to(&now),
            playtime_s: self.playtime_s,
            modified: self.modified,
            label: self.label(story),
            now,
        }
    }

    /// The recorded steps, the last one changed so that it starts from `now`: scripts may have
    /// changed something since it was recorded.
    fn steps_to(&self, now: &Moment) -> Vec<rowl_schema::RollbackStep> {
        let mut steps = self.rollback.clone();
        if let Some(mut before) = self.last.clone()
            && steps.back(&mut before, |_| true)
        {
            steps.record(&before, now);
        }
        steps.to_steps()
    }

    /// Titles and text in the project's own language.
    fn label(&self, story: &Story) -> SaveLabel {
        let scene = story.scene();
        let chapter = scene.and_then(|scene| self.project.chapter(scene.chapter));
        let line = scene.zip(story.line()).and_then(|(scene, line)| {
            let components = scene.doc().objects.iter().flat_map(|o| &o.components);
            let mut components = components.filter(|c| c.id == line.component);
            let lines = components.next()?.data.get("lines");
            let Some(Value::List(lines)) = lines else {
                return None;
            };
            match lines.get(line.index)? {
                Value::Map(line) => line.get("text").cloned(),
                _ => None,
            }
        });
        SaveLabel {
            chapter: chapter.map_or_else(String::new, |chapter| chapter.title.clone()),
            scene: scene.map_or_else(String::new, |scene| scene.doc().title.clone()),
            line: match line {
                Some(Value::Text(text)) => text,
                _ => String::new(),
            },
            extra: BTreeMap::new(),
        }
    }

    /// Loads a slot. Nothing changes unless the whole save is good. Returns the state of the
    /// scene, which is live from the next stage on.
    fn load(
        &mut self,
        slot: &str,
        cx: &mut SystemCtx<'_>,
        out: &mut Out,
    ) -> Result<Result<State, SaveError>, SystemError> {
        let save = match self.files.read(slot) {
            Ok(save) => save,
            Err(error) => return Ok(Err(error)),
        };
        let Some(place) = self.project.resume(&save) else {
            return Ok(Err(SaveError::NoScene));
        };
        let mut to = Moment::of(&save);
        if place.via != ResumeVia::Exact {
            to.position.scene = place.scene;
            to.position.line = None;
            to.position.line_index = 0;
            // They belong to components of the scene that is gone.
            to.state.clear();
            // The way after the scene we go back to never happened; anything else is a new step.
            match to.trail.iter().rposition(|scene| *scene == place.scene) {
                Some(at) => to.trail.truncate(at + 1),
                _ => to.trail.push(place.scene),
            }
        }
        let state = to.state.clone();
        if !resume(cx, to)? {
            return Ok(Err(SaveError::NoScene));
        }
        // The game that waited is not wanted any more.
        self.forget(cx)?;
        self.modified = self.files.is_modified(&save);
        self.playtime_s = save.playtime_s.max(0.0);
        self.rollback = Rollback::new(self.limit(), save.rollback);
        self.last = moment(
            cx.res.get::<Story>()?,
            cx.res.get::<NowPlaying>()?,
            state.clone(),
        );
        let (mut gone, mut other) = (Vec::new(), Vec::new());
        for change in changes(&save.mods, &self.mods) {
            match change {
                Change::Gone(was) => gone.push(was.id),
                Change::Other { was, .. } => other.push(was.id),
                Change::New(_) => {}
            }
        }
        let via = match place.via {
            ResumeVia::Exact => "exact",
            ResumeVia::Redirect => "redirect",
            ResumeVia::Trail => "trail",
            ResumeVia::ChapterStart => "chapter_start",
            ResumeVia::GameStart => "game_start",
        };
        let fields = [
            ("slot", Value::Text(slot.to_owned())),
            ("scene", Value::Text(place.scene.to_string())),
            ("via", Value::Text(via.to_owned())),
            ("modified", Value::Bool(self.modified)),
            ("gone_mods", Value::Text(gone.join(", "))),
            ("changed_mods", Value::Text(other.join(", "))),
        ];
        out.push((self.events.loaded, data(fields)));
        Ok(Ok(state))
    }

    /// Goes one step back, if there is one. Returns the state of the scene, as `load` does.
    fn back(&mut self, cx: &mut SystemCtx<'_>) -> Result<Option<State>, SystemError> {
        // From where the step led, not from now: what scripts did since is undone as well.
        let Some(mut to) = self.last.clone() else {
            return Ok(None);
        };
        let project = &self.project;
        let exists = |position: &Position| project.scene(position.scene).is_some();
        if !self.rollback.back(&mut to, exists) {
            return Ok(None);
        }
        let state = to.state.clone();
        if !resume(cx, to)? {
            return Ok(None);
        }
        let (story, playing) = (cx.res.get::<Story>()?, cx.res.get::<NowPlaying>()?);
        self.last = moment(story, playing, state.clone());
        Ok(Some(state))
    }

    fn read_profile(&self, out: &mut Out) -> Player {
        let read = self.files.read_profile();
        let mut keep_file = false;
        if let Err(error) = &read
            && !matches!(error, SaveError::Empty)
        {
            keep_file = !matches!(error, SaveError::Broken(..));
            self.failed("", error, out);
        }
        let game_id = self.project.project().map_or(self.device, |info| info.id);
        let profile = read.unwrap_or_else(|_| Profile {
            profile_id: Id::new_v7(),
            game_id,
            settings: BTreeMap::new(),
            read_lines: Vec::new(),
            persistent_vars: BTreeMap::new(),
            unlocked_extras: BTreeMap::new(),
            pending_platform_sync: Vec::new(),
            extra: BTreeMap::new(),
        });
        Player {
            profile,
            dirty: false,
            keep_file,
        }
    }

    fn saw(&mut self, read: &mut ReadLines, line: Option<Id>) {
        if self.beneath.is_some() {
            return;
        }
        if let (Some(player), Some(line)) = (&mut self.profile, line)
            && read.0.insert(line)
        {
            player.profile.read_lines.push(line);
            player.dirty = true;
        }
    }

    fn note_persistent(&mut self, story: &Story) {
        if self.beneath.is_some() {
            return;
        }
        let Some(player) = &mut self.profile else {
            return;
        };
        for (id, value) in story.values(Scope::Persistent) {
            // Values of variables that the story no longer has stay in the file.
            if player.profile.persistent_vars.get(&id) != Some(&value) {
                player.profile.persistent_vars.insert(id, value);
                player.dirty = true;
            }
        }
    }

    /// Changes a setting. It comes into the file with everything else.
    fn set(&mut self, data: &Data, settings: &mut PlayerSettings) {
        let (Some(player), Some(Value::Text(name))) = (&mut self.profile, data.get("name")) else {
            return;
        };
        let new = data.get("value").filter(|value| **value != Value::Null);
        let odd = matches!(new, Some(Value::Float(number)) if !number.is_finite());
        if odd || name.is_empty() || settings.0.get(name) == new {
            return;
        }
        match new {
            Some(value) => settings.0.insert(name.clone(), value.clone()),
            None => settings.0.remove(name),
        };
        player.profile.settings.clone_from(&settings.0);
        player.dirty = true;
    }

    /// Writes the profile if something is new.
    fn flush(&mut self, slot: &str, out: &mut Out) {
        let Some(player) = &mut self.profile else {
            return;
        };
        if !player.dirty || player.keep_file {
            return;
        }
        match self.files.write_profile(&player.profile) {
            Ok(()) => player.dirty = false,
            Err(error) => self.failed(slot, &error, out),
        }
    }
}

/// Puts the story and the music to a moment. `false`, and no change, when its scene is gone.
fn resume(cx: &mut SystemCtx<'_>, to: Moment) -> Result<bool, SystemError> {
    let story = cx.res.get_mut::<Story>()?;
    let book = Arc::clone(story.book());
    let Some(scene) = book.scene(to.position.scene) else {
        return Ok(false);
    };
    // Lines without an id must not be found by one; that of the scene is never a line's.
    let lines = scene.lines.iter().map(|line| line.id.unwrap_or(scene.id));
    let line = to.position.line_in(&lines.collect::<Vec<_>>());
    let past = Past {
        variables: to.variables,
        trail: to.trail,
        history: to.history,
        state: to.state,
    };
    let done = story.resume(scene.id, line, past);
    if done {
        cx.res.get_mut::<NowPlaying>()?.0 = to.audio;
    }
    Ok(done)
}

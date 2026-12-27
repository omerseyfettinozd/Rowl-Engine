use std::collections::{BTreeMap, BTreeSet};

use rowl_module::{
    Access, EventPolicy, EventRecord, EventTypeDesc, EventTypeId, Module, ModuleKind,
    ModuleManifest, RegisterErrorKind, Registrar, SetupCtx, Stage, System, SystemCtx, SystemDesc,
    SystemError,
};
use rowl_save::NowPlaying;
use rowl_scene::{PreparedQuery, QuerySpec};
use rowl_schema::{Component, ComponentTypeId, Field, FieldSchema, FieldType, Playing, Value};
use rowl_story::{Story, start_scene};
use rowl_util::Id;

use crate::audio::Speaker;
use crate::desk::Playhead;
use crate::order::{Bed, Change, Channel, Duck, Filter, Music, Order, Sound};

/// The channel of the music in saves.
const MUSIC: &str = "music";
/// Before the name of a bed of ambience in saves.
const BED: &str = "ambience/";
/// The first slot for the sounds of videos. No author counts that far.
const VIDEOS: u32 = 0xf000_0000;
/// Seconds in which a voice goes when the line is over.
const CUT_OFF: f32 = 0.05;
/// How the music changes when an old game goes on.
const RESUME: Change = Change::Cross(RESUMED);
const RESUMED: f32 = 0.3;
/// Seconds of a change of music that names none.
const CHANGE: f32 = 1.0;

/// Plays the music, sounds and voices of the story.
pub struct AudioModule {
    manifest: ModuleManifest,
    speaker: Option<Box<dyn Speaker>>,
}

impl AudioModule {
    /// With whoever does the work.
    pub fn new(speaker: impl Speaker) -> Result<Self, RegisterErrorKind> {
        let bad = |_| RegisterErrorKind::Namespace("rowl.audio".to_owned());
        let depends = ["rowl.engine", "rowl.story", "rowl.save"];
        let depends: Result<_, _> = depends.into_iter().map(str::parse).collect();
        let manifest = ModuleManifest {
            id: "rowl.audio".parse().map_err(bad)?,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            depends: depends.map_err(bad)?,
            kind: ModuleKind::Builtin,
        };
        Ok(Self {
            manifest,
            speaker: Some(Box::new(speaker)),
        })
    }
}

/// Name, type and what a number is when nobody says it.
type EventField = (&'static str, FieldType, Option<f64>);

/// Who plays the sounds, as a resource.
pub struct Mouth {
    speaker: Box<dyn Speaker>,
    /// The music came to its end, and [`NowPlaying`] was told so.
    over: bool,
    /// Something is heard that does not belong to the story, whose music and beds wait.
    aside: bool,
}

impl Mouth {
    /// Whether nothing shall be heard, and nothing go on, for now.
    pub fn rest(&mut self, rest: bool) {
        self.speaker.order(Order::Suspend(rest));
    }

    /// Plays music that does not belong to the story, such as in a music room. `waits` is what the
    /// story plays; it is heard again, from where it was, once there is `None` any more.
    pub fn listen(&mut self, music: Option<Music>, waits: &NowPlaying) {
        let was = std::mem::replace(&mut self.aside, music.is_some());
        if music.is_none() && !was {
            return;
        }
        let back = !self.aside;
        if was != self.aside {
            for (name, playing) in beds_of(&waits.0) {
                let bed = back.then(|| bed(&playing));
                self.speaker.order(Order::Bed(name, bed, RESUMED));
            }
        }
        let own = back.then(|| waits.0.get(MUSIC).map(self::music));
        self.speaker
            .order(Order::Music(music.or(own.flatten()), RESUME));
    }

    /// Lets the sound of a video be heard, in a slot of its own, or no longer.
    pub fn accompany(&mut self, slot: u32, sound: Option<Sound>) {
        let slot = VIDEOS.saturating_add(slot);
        self.speaker.order(match sound {
            Some(sound) => Order::Play(Sound {
                slot: Some(slot),
                ..sound
            }),
            None => Order::Hush(Channel::Sound, slot),
        });
    }

    /// Where the music of [`Mouth::listen`] is.
    pub fn heard(&self) -> Option<Playhead> {
        self.speaker.playhead().filter(|_| self.aside)
    }

    /// Whether nothing can be heard because there are no speakers; see [`Speaker::silent`].
    pub fn silent(&self) -> bool {
        self.speaker.silent()
    }

    /// Whether a line is still being spoken.
    pub fn speaks(&self) -> bool {
        self.speaker.speaks()
    }
}

impl std::fmt::Debug for Mouth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mouth").finish_non_exhaustive()
    }
}

impl Module for AudioModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let speaker = self.speaker.take();
        let speaker =
            speaker.ok_or_else(|| RegisterErrorKind::UnknownKind("speaker".to_owned()))?;
        registrar.resource(Mouth {
            speaker,
            over: false,
            aside: false,
        })?;
        let mut event = |name: &str, fields: &[EventField], scripts, private: &[&str]| {
            let field = |(name, kind, default): &EventField| {
                let mut field = FieldSchema::new(*name, kind.clone());
                field.default = default.map(Value::Float);
                field
            };
            registrar.event(EventTypeDesc {
                name: name.to_owned(),
                fields: fields.iter().map(field).collect(),
                private: private.iter().map(|&name| name.to_owned()).collect(),
                policy: EventPolicy {
                    scripts,
                    editor: true,
                    telemetry: true,
                },
            })
        };
        let channel = ("channel", FieldType::Text, None);
        let number = |name, default| (name, FieldType::Float, Some(default));
        let play = [
            ("asset", FieldType::Asset("audio".to_owned()), None),
            channel.clone(),
            number("gain", 1.0),
            number("pitch", 1.0),
            number("delay", 0.0),
            ("slot", FieldType::Int, None),
            // For music and ambience. What is not said is `null`.
            ("seconds", FieldType::Any, None),
            ("bed", FieldType::Any, None),
            ("loop", FieldType::Any, None),
            ("filter", FieldType::Text, None),
        ];
        let stop = [
            channel.clone(),
            number("seconds", CUT_OFF.into()),
            ("bed", FieldType::Any, None),
        ];
        let volume = [channel, number("value", 1.0)];
        let play = event("rowl.audio.play", &play, true, &[])?;
        let stop = event("rowl.audio.stop", &stop, true, &[])?;
        // How loud it is belongs to the player, not to the story.
        let volume = event("rowl.audio.volume", &volume, false, &[])?;
        // How the music gives way while somebody speaks.
        let usual = Duck::default();
        let duck = [
            number("to", usual.to.into()),
            number("down", usual.down.into()),
            number("up", usual.up.into()),
        ];
        let duck = event("rowl.audio.duck", &duck, false, &[])?;
        // For the settings, which tell the player why sounds come late.
        let about = [
            ("name", FieldType::Text, None),
            number("latency_ms", 0.0),
            ("bluetooth", FieldType::Bool, None),
            ("late", FieldType::Bool, None),
        ];
        let speakers = event("rowl.audio.speakers", &about, false, &["name"])?;
        let component = registrar.lookup("rowl.music")?;
        let beds = registrar.lookup("rowl.ambience")?;
        let conductor = Conductor {
            wanted: None,
            beds: BTreeMap::new(),
            live: None,
            live_beds: BTreeMap::new(),
            bed_component: beds,
            bed_name: registrar.field("rowl.ambience", "bed")?,
            bed_gain: registrar.field("rowl.ambience", "gain")?,
            bed_query: None,
            asked: registrar.lookup_event("rowl.story.sound")?,
            component,
            gain: registrar.field("rowl.music", "gain")?,
            query: None,
            play,
            stop,
            volume,
            duck,
            start: registrar.lookup_event("rowl.story.start")?,
            enter: registrar.lookup_event("rowl.scene.enter")?,
            exit: registrar.lookup_event("rowl.scene.exit")?,
            resume: registrar.lookup_event("rowl.scene.resume")?,
            line: registrar.lookup_event("rowl.story.line_shown")?,
        };
        let c = &conductor;
        let mut access = Access::new()
            .reads(component)
            .reads(beds)
            .reads_res::<Story>()
            .writes_res::<Mouth>()
            .writes_res::<NowPlaying>();
        for kind in [
            c.play, c.stop, c.volume, c.duck, c.asked, c.start, c.enter, c.exit, c.resume, c.line,
        ] {
            access = access.listens(kind);
        }
        registrar.system(
            SystemDesc::new("rowl.audio.conduct", Stage::Audio, access),
            conductor,
        )?;
        let access = Access::new()
            .emits(speakers)
            .writes_res::<Mouth>()
            .writes_res::<NowPlaying>();
        registrar.system(
            SystemDesc::new("rowl.audio.clock", Stage::Input, access),
            Clock {
                event: speakers,
                known: None,
            },
        )
    }
}

/// Tells how far the music is before anything is saved: many seconds may have passed since the last
/// frame, while the player was only reading. It also tells about new speakers.
struct Clock {
    event: EventTypeId,
    /// Name of the speakers, and whether they are late.
    known: Option<(String, bool)>,
}

impl Clock {
    fn tell(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let speakers = cx.res.get::<Mouth>()?.speaker.speakers();
        let now = speakers
            .as_ref()
            .map(|now| (now.name.clone(), now.is_late()));
        if now == self.known {
            return Ok(());
        }
        self.known = now;
        let Some(speakers) = speakers else {
            return Ok(());
        };
        let late = speakers.is_late();
        let latency = Value::Float(speakers.latency.as_secs_f64() * 1000.0);
        let mut data = BTreeMap::from([
            ("latency_ms".to_owned(), latency),
            ("name".to_owned(), Value::Text(speakers.name)),
            ("late".to_owned(), Value::Bool(late)),
        ]);
        if let Some(bluetooth) = speakers.bluetooth {
            data.insert("bluetooth".to_owned(), Value::Bool(bluetooth));
        }
        cx.events.emit(self.event, data)
    }
}

impl System for Clock {
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        self.tell(cx)?;
        let mouth = cx.res.get::<Mouth>()?;
        let Some(head) = mouth.speaker.playhead().filter(|_| !mouth.aside) else {
            return Ok(());
        };
        let playing = &mut cx.res.get_mut::<NowPlaying>()?.0;
        if let Some(music) = playing.get_mut(MUSIC)
            && music.asset == head.asset
        {
            music.position_s = head.seconds;
            if head.over {
                playing.remove(MUSIC);
                cx.res.get_mut::<Mouth>()?.over = true;
            }
        }
        Ok(())
    }
}

/// Values as they stand in files and events.
struct Read<'a>(&'a BTreeMap<String, Value>);

impl<'a> Read<'a> {
    fn text(&self, name: &str) -> &'a str {
        match self.0.get(name) {
            Some(Value::Text(text)) => text,
            _ => "",
        }
    }

    fn number(&self, name: &str, default: f64) -> f64 {
        let number = match self.0.get(name) {
            Some(Value::Float(number)) => *number,
            Some(Value::Int(number)) => *number as f64,
            _ => default,
        };
        if number.is_finite() { number } else { default }
    }

    fn id(&self, name: &str) -> Option<Id> {
        self.text(name).parse().ok()
    }
}

/// Decides what is heard.
struct Conductor {
    /// The music as it was left in the last frame.
    wanted: Option<Playing>,
    /// The same for the beds of ambience, by name.
    beds: BTreeMap<String, Playing>,
    /// How loud the music of the live scene was then.
    live: Option<Live>,
    /// How loud its beds were.
    live_beds: BTreeMap<String, Live>,
    bed_component: ComponentTypeId,
    bed_name: Field<String>,
    bed_gain: Field<f64>,
    bed_query: Option<PreparedQuery>,
    /// A script asks.
    asked: EventTypeId,
    component: ComponentTypeId,
    gain: Field<f64>,
    query: Option<PreparedQuery>,
    play: EventTypeId,
    stop: EventTypeId,
    volume: EventTypeId,
    duck: EventTypeId,
    start: EventTypeId,
    enter: EventTypeId,
    exit: EventTypeId,
    resume: EventTypeId,
    line: EventTypeId,
}

fn same_but_for_time(a: Option<&Playing>, b: Option<&Playing>) -> bool {
    let timeless = |playing: Option<&Playing>| {
        playing.map(|playing| Playing {
            position_s: 0.0,
            ..playing.clone()
        })
    };
    timeless(a) == timeless(b)
}

fn filter(name: &str) -> Filter {
    Filter::parse(name).unwrap_or_else(|| {
        tracing::warn!("there is no sound filter `{name}`");
        Filter::None
    })
}

fn music(playing: &Playing) -> Music {
    Music {
        asset: playing.asset.clone(),
        from: playing.position_s,
        gain: playing.gain as f32,
        looped: playing.looped,
        filter: filter(&playing.filter),
    }
}

fn playing(asset: &str) -> Playing {
    Playing {
        asset: asset.to_owned(),
        position_s: 0.0,
        gain: 1.0,
        looped: true,
        filter: String::new(),
        extra: BTreeMap::new(),
    }
}

/// What a component does to the music.
fn conduct(data: &Read<'_>, now: &mut Option<Playing>, change: &mut Change) {
    let track = data.text("track");
    if !track.is_empty() && now.as_ref().is_none_or(|now| now.asset != track) {
        *now = Some(playing(track));
        let seconds = data.number("duration", 0.0);
        let seconds = if seconds > 0.0 {
            seconds as f32
        } else {
            CHANGE
        };
        *change = match data.text("transition") {
            "fade" => Change::Fade(seconds),
            "crossfade" => Change::Cross(seconds),
            _ => Change::Cut,
        };
    }
    // Without a track it is about the music that plays.
    if let Some(now) = now {
        now.gain = data.number("gain", 1.0);
        now.looped = data.0.get("loop") != Some(&Value::Bool(false));
        data.text("dsp_filter").clone_into(&mut now.filter);
    }
}

fn bed(playing: &Playing) -> Bed {
    Bed {
        asset: playing.asset.clone(),
        gain: playing.gain as f32,
        filter: filter(&playing.filter),
    }
}

/// The beds among what plays, by name.
fn beds_of(playing: &BTreeMap<String, Playing>) -> BTreeMap<String, Playing> {
    let beds = playing.iter();
    let beds = beds.filter_map(|(key, bed)| Some((key.strip_prefix(BED)?.to_owned(), bed.clone())));
    beds.collect()
}

fn sound(data: &Read<'_>, asset: &str) -> Sound {
    let slot = match data.number("slot", 0.0) as i64 {
        0 => None,
        slot => u32::try_from(slot).ok(),
    };
    Sound {
        asset: asset.to_owned(),
        channel: Channel::Sound,
        gain: data.number("gain", 1.0) as f32,
        pitch: data.number("pitch", 1.0) as f32,
        delay: data.number("delay", 0.0) as f32,
        from: 0.0,
        speaks: false,
        slot,
    }
}

/// The voice of a line.
fn voice(story: &Story, data: &Read<'_>) -> Option<String> {
    let scene = story.book().scene(data.id("scene")?)?;
    let component = data.id("component")?;
    let component = scene.components().find(|part| part.id == component)?;
    let Some(Value::List(lines)) = component.data.get("lines") else {
        return None;
    };
    let Value::Map(line) = lines.get(data.number("index", 0.0) as usize)? else {
        return None;
    };
    let voice = Read(line).text("voice");
    (!voice.is_empty()).then(|| voice.to_owned())
}

/// What is asked for in one frame.
struct Score<'a> {
    story: &'a Story,
    now: Option<Playing>,
    change: Change,
    beds: BTreeMap<String, Playing>,
    /// Seconds in which the beds change, by name.
    fades: BTreeMap<String, f32>,
    /// The music was ended, so it begins anew even if it is the same.
    ended: bool,
    orders: Vec<Order>,
}

/// How loud something of the live scene is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    object: Option<Id>,
    gain: f64,
    /// The same in the file of the scene.
    written: f64,
}

impl Live {
    fn new(story: &Story, object: Option<Id>, kind: &str, gain: f64) -> Self {
        let objects = story.scene().map_or(&[][..], |scene| &scene.doc().objects);
        let found = objects.iter().find(|other| Some(other.id) == object);
        let mut components = found.into_iter().flat_map(|object| &object.components);
        let component = components.find(|component| component.type_name.as_str() == kind);
        Self {
            object,
            gain,
            written: component.map_or(1.0, |found| Read(&found.data).number("gain", 1.0)),
        }
    }

    /// Whether somebody changed it. When a scene begins, its file was heard already.
    fn changed(&self, before: Option<Self>) -> bool {
        match before.filter(|before| before.object == self.object) {
            Some(before) => before.gain != self.gain,
            None => self.gain != self.written,
        }
    }
}

impl Score<'_> {
    /// Something else for a bed. Without a file it falls silent.
    fn lay(&mut self, data: &Read<'_>, asset: &str, seconds: f64, filter: &str) {
        let name = data.text("bed").to_owned();
        self.fades.insert(name.clone(), seconds.max(0.0) as f32);
        if asset.is_empty() {
            self.beds.remove(&name);
        } else {
            let bed = Playing {
                gain: data.number("gain", 1.0),
                filter: filter.to_owned(),
                ..playing(asset)
            };
            self.beds.insert(name, bed);
        }
    }

    /// Every bed falls silent.
    fn clear(&mut self, seconds: f64) {
        for name in std::mem::take(&mut self.beds).into_keys() {
            self.fades.insert(name, seconds.max(0.0) as f32);
        }
    }

    /// The line is over, and with it all that was said.
    fn hush(&mut self) {
        // Of the lines that went by in one frame only the last one is heard.
        self.orders
            .retain(|order| !matches!(order, Order::Play(sound) if sound.speaks));
        self.orders.push(Order::Stop(Channel::Voice, CUT_OFF));
    }
}

/// Someone wants something to be heard.
fn play(data: &Read<'_>, score: &mut Score<'_>) {
    let channel = data.text("channel");
    let known = Channel::parse(channel);
    if known.is_none() && !channel.is_empty() {
        tracing::warn!("there is no sound channel `{channel}`");
    }
    let asset = data.text("asset");
    if asset.is_empty() {
        tracing::warn!("a sound to be played has no asset");
        return;
    }
    match known.unwrap_or(Channel::Sound) {
        Channel::Music => {
            let now = score.now.take().filter(|now| now.asset == asset);
            let mut now = now.unwrap_or_else(|| {
                let seconds = data.number("seconds", 0.0) as f32;
                score.change = match seconds > 0.0 {
                    true => Change::Cross(seconds),
                    false => Change::Cut,
                };
                playing(asset)
            });
            now.gain = data.number("gain", 1.0);
            now.looped = data.0.get("loop") != Some(&Value::Bool(false));
            data.text("filter").clone_into(&mut now.filter);
            score.now = Some(now);
        }
        Channel::Ambience => {
            let seconds = data.number("seconds", CHANGE.into());
            score.lay(data, asset, seconds, data.text("filter"));
        }
        channel => score.orders.push(Order::Play(Sound {
            channel,
            ..sound(data, asset)
        })),
    }
}

fn stop(data: &Read<'_>, score: &mut Score<'_>) {
    let seconds = data.number("seconds", CUT_OFF.into());
    match Channel::parse(data.text("channel")) {
        Some(Channel::Music) => {
            (score.now, score.ended) = (None, true);
            score.change = Change::Cross(seconds as f32);
        }
        // Only one bed; without a name all of them end.
        Some(Channel::Ambience) if matches!(data.0.get("bed"), Some(Value::Text(_))) => {
            score.lay(data, "", seconds, "");
        }
        Some(Channel::Ambience) => score.clear(seconds),
        Some(channel) => score.orders.push(Order::Stop(channel, seconds as f32)),
        None => tracing::warn!("there is no sound channel `{}`", data.text("channel")),
    }
}

impl Conductor {
    fn read(&self, event: &EventRecord, score: &mut Score<'_>) {
        let data = Read(&event.data);
        let kind = event.kind;
        if kind == self.start {
            // A new game begins in silence, unless its first scene has music.
            if start_scene(score.story.book(), &event.data).is_some() {
                (score.now, score.ended) = (None, true);
                score.clear(CUT_OFF.into());
                let channels = [Channel::Sound, Channel::Voice];
                let stop = channels.map(|channel| Order::Stop(channel, CUT_OFF));
                score.orders.extend(stop);
            }
        } else if kind == self.enter {
            let scene = data.id("scene").and_then(|id| score.story.book().scene(id));
            for component in scene.into_iter().flat_map(|scene| scene.components()) {
                self.enter(component, score);
            }
        } else if kind == self.exit || kind == self.resume {
            score.orders.push(Order::DropWaiting);
            score.hush();
        } else if kind == self.line {
            score.hush();
            if let Some(asset) = voice(score.story, &data) {
                score.orders.push(Order::Play(Sound {
                    channel: Channel::Voice,
                    speaks: true,
                    ..sound(&Read(&BTreeMap::new()), &asset)
                }));
            }
        } else if kind == self.play {
            play(&data, score);
        } else if kind == self.stop {
            stop(&data, score);
        } else if kind == self.asked {
            match data.0.get("stop") {
                Some(Value::Bool(true)) => stop(&data, score),
                _ => play(&data, score),
            }
        } else if kind == self.volume {
            let channel = data.text("channel");
            let known = Channel::parse(channel);
            if known.is_some() || channel.is_empty() {
                let value = data.number("value", 1.0) as f32;
                score.orders.push(Order::Volume(known, value));
            }
        } else if kind == self.duck {
            let usual = Duck::default();
            let number = |name, usual: f32| data.number(name, usual.into()) as f32;
            score.orders.push(Order::Duck(Duck {
                to: number("to", usual.to),
                down: number("down", usual.down),
                up: number("up", usual.up),
            }));
        }
    }

    fn enter(&self, component: &Component, score: &mut Score<'_>) {
        let data = Read(&component.data);
        match component.type_name.as_str() {
            "rowl.music" => conduct(&data, &mut score.now, &mut score.change),
            "rowl.ambience" => {
                let seconds = data.number("duration", CHANGE.into());
                score.lay(&data, data.text("track"), seconds, data.text("dsp_filter"));
            }
            "rowl.sound" => {
                let asset = data.text("track");
                if !asset.is_empty() {
                    let slot = u32::try_from(data.number("channel", 0.0) as i64);
                    score.orders.push(Order::Play(Sound {
                        slot: slot.ok().filter(|slot| *slot > 0),
                        ..sound(&data, asset)
                    }));
                }
            }
            _ => {}
        }
    }

    /// How loud the music of the live scene is; a script or an animation may change it.
    fn live(&mut self, cx: &SystemCtx<'_>) -> Result<Option<Live>, SystemError> {
        let Some(query) = &mut self.query else {
            return Ok(None);
        };
        let Some(object) = cx.scene.query(query).last().copied() else {
            return Ok(None);
        };
        let music = cx.scene.get(object, self.component)?;
        let gain = music.and_then(|music| music.read(self.gain));
        let story = cx.res.get::<Story>()?;
        let object = cx.scene.objects().id_of(object);
        Ok(gain.map(|gain| Live::new(story, object, "rowl.music", gain)))
    }
}

impl Conductor {
    /// How loud the beds of the live scene are, by name.
    fn live_beds(&mut self, cx: &SystemCtx<'_>) -> Result<BTreeMap<String, Live>, SystemError> {
        let mut gains = BTreeMap::new();
        let Some(query) = &mut self.bed_query else {
            return Ok(gains);
        };
        let story = cx.res.get::<Story>()?;
        for object in cx.scene.query(query) {
            if let Some(bed) = cx.scene.get(object, self.bed_component)?
                && let Some(gain) = bed.read(self.bed_gain)
            {
                let name = bed.read(self.bed_name).unwrap_or_default();
                let object = cx.scene.objects().id_of(object);
                let live = Live::new(story, object, "rowl.ambience", gain);
                gains.insert(name.to_owned(), live);
            }
        }
        Ok(gains)
    }

    /// Orders whatever is not the same as in the last frame.
    fn lay_beds(
        &self,
        beds: &BTreeMap<String, Playing>,
        fades: &BTreeMap<String, f32>,
        orders: &mut Vec<Order>,
    ) {
        let names: BTreeSet<_> = beds.keys().chain(self.beds.keys()).collect();
        for name in names {
            let (new, old) = (beds.get(name), self.beds.get(name));
            if new.map(|bed| &bed.asset) != old.map(|bed| &bed.asset) {
                // Nobody asked for it: a loaded game, or a step back.
                let seconds = fades.get(name).copied().unwrap_or(RESUMED);
                orders.push(Order::Bed(name.clone(), new.map(bed), seconds));
            } else if let Some(new) = new
                && !same_but_for_time(Some(new), old)
            {
                orders.push(Order::BedSound(name.clone(), bed(new)));
            }
        }
    }
}

impl System for Conductor {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        self.query = Some(cx.prepare(QuerySpec::new().with(self.component)));
        self.bed_query = Some(cx.prepare(QuerySpec::new().with(self.bed_component)));
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let live = self.live(cx)?;
        let live_beds = self.live_beds(cx)?;
        let events = cx.events.read();
        if std::mem::take(&mut cx.res.get_mut::<Mouth>()?.over) {
            self.wanted = None;
        }
        let found_beds = beds_of(&cx.res.get::<NowPlaying>()?.0);
        // A loaded game, or a step back, puts its own music here.
        let found = cx.res.get::<NowPlaying>()?.0.get(MUSIC).cloned();
        let foreign = !same_but_for_time(found.as_ref(), self.wanted.as_ref());
        let mut score = Score {
            story: cx.res.get::<Story>()?,
            now: found.clone(),
            change: if foreign { RESUME } else { Change::Cut },
            beds: found_beds.clone(),
            fades: BTreeMap::new(),
            ended: false,
            orders: Vec::new(),
        };
        for event in &events {
            self.read(event, &mut score);
        }
        let Score {
            mut now,
            change,
            mut beds,
            fades,
            ended,
            mut orders,
            ..
        } = score;
        if live != self.live {
            let gain = live
                .filter(|live| live.changed(self.live))
                .map(|live| live.gain);
            self.live = live;
            if let (Some(now), Some(gain)) = (&mut now, gain) {
                now.gain = gain;
            }
        }
        let asset = |playing: &Option<Playing>| playing.as_ref().map(|now| now.asset.clone());
        if asset(&now) != asset(&self.wanted) || ended && now.is_some() {
            orders.push(Order::Music(now.as_ref().map(music), change));
        } else if let Some(now) = &now
            && !same_but_for_time(Some(now), self.wanted.as_ref())
        {
            orders.push(Order::MusicSound {
                gain: now.gain as f32,
                filter: filter(&now.filter),
                looped: now.looped,
            });
        }
        // As above: only what changed while the scene goes on.
        for (name, live) in &live_beds {
            if live.changed(self.live_beds.get(name).copied())
                && let Some(bed) = beds.get_mut(name)
            {
                bed.gain = live.gain;
            }
        }
        self.live_beds = live_beds;
        self.lay_beds(&beds, &fades, &mut orders);
        if !orders.is_empty() {
            let mouth = cx.res.get_mut::<Mouth>()?;
            if mouth.aside {
                // It is heard as it stands in `NowPlaying` when the story is heard again.
                orders.retain(|order| {
                    !matches!(
                        order,
                        Order::Music(..)
                            | Order::MusicSound { .. }
                            | Order::Bed(..)
                            | Order::BedSound(..)
                    )
                });
            }
            let speaker = &mut mouth.speaker;
            orders.into_iter().for_each(|order| speaker.order(order));
        }
        if now != found {
            let playing = &mut cx.res.get_mut::<NowPlaying>()?.0;
            match now.clone() {
                Some(now) => playing.insert(MUSIC.to_owned(), now),
                None => playing.remove(MUSIC),
            };
        }
        self.wanted = now;
        if beds != found_beds {
            let playing = &mut cx.res.get_mut::<NowPlaying>()?.0;
            playing.retain(|key, _| !key.starts_with(BED));
            let named = beds.iter();
            playing.extend(named.map(|(name, bed)| (format!("{BED}{name}"), bed.clone())));
        }
        self.beds = beds;
        Ok(())
    }
}

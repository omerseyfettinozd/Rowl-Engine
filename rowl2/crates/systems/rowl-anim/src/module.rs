use std::collections::BTreeMap;

use rowl_frame::{Blend, Color, Filter, color};
use rowl_module::{
    Access, EventTypeId, Module, ModuleKind, ModuleManifest, RegisterErrorKind, Registrar,
    SetupCtx, Stage, System, SystemCtx, SystemDesc, SystemError,
};
use rowl_scene::{ComponentRef, PreparedQuery, QuerySpec};
use rowl_schema::{ComponentTypeId, Field, Value};

use rowl_util::Id;

use crate::curve::Curve;
use crate::flipbook::Flipbook;
use crate::motions::{
    CameraMove, Change, Direction, Effect, Flash, Glide, Motions, Part, Role, Tint, Video, Vignette,
};
use crate::particles::{Kind, Particles, Reach};
use crate::shake::Shake;
use crate::track::{Animation, Channel, Key, Repeat, Track};

/// The longest that an effect takes, in seconds, as in the first engine.
const LONGEST: f32 = 60.0;
/// What is less than this nobody can see.
const LEAST: f32 = 0.001;

/// Brings movement into a game: each frame it puts what moves in the scene into the resource
/// [`Motions`]. It moves nothing itself; whoever shows the scene knows the time.
#[derive(Debug)]
pub struct AnimModule {
    manifest: ModuleManifest,
}

impl AnimModule {
    /// For any project.
    pub fn new() -> Result<Self, RegisterErrorKind> {
        let bad = |_| RegisterErrorKind::Namespace("rowl.anim".to_owned());
        let manifest = ModuleManifest {
            id: "rowl.anim".parse().map_err(bad)?,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            // It has the component types.
            depends: vec![
                "rowl.engine".parse().map_err(bad)?,
                "rowl.story".parse().map_err(bad)?,
            ],
            kind: ModuleKind::Builtin,
        };
        Ok(Self { manifest })
    }
}

impl Module for AnimModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let names = [
            "rowl.transform",
            "rowl.animation",
            "rowl.camera",
            "rowl.transition",
            "rowl.sprite",
            "rowl.character",
            "rowl.video",
            "rowl.particles",
        ];
        let [
            transform,
            animation,
            camera,
            transition,
            sprite,
            character,
            video,
            particles,
        ] = names;
        let fields = Fields {
            enter: registrar.field(transform, "enter")?,
            exit: registrar.field(transform, "exit")?,
            tracks: registrar.field(animation, "tracks")?,
            repeat: registrar.field(animation, "repeat")?,
            delay: registrar.field(animation, "delay")?,
            speed: registrar.field(animation, "speed")?,
            pan: registrar.field(camera, "pan_duration")?,
            zoom: registrar.field(camera, "zoom_duration")?,
            curve: registrar.field(camera, "easing")?,
            shake: registrar.field(camera, "shake")?,
            effect: registrar.field(transition, "effect")?,
            duration: registrar.field(transition, "duration")?,
            direction: registrar.field(transition, "direction")?,
            easing: registrar.field(transition, "easing")?,
            color: registrar.field(transition, "color")?,
            flash: registrar.field(transition, "flash")?,
            tint: registrar.field(transition, "tint")?,
            vignette: registrar.field(transition, "vignette")?,
            flipbook: registrar.field(sprite, "flipbook")?,
            definition: registrar.field(character, "definition")?,
            expression: registrar.field(character, "expression")?,
            again: registrar.field(video, "loop")?,
            gain: registrar.field(video, "gain")?,
            end: registrar.field(video, "end")?,
            skip: registrar.field(video, "skip")?,
            filter: registrar.field(transition, "filter")?,
            kind: registrar.field(particles, "kind")?,
            amount: registrar.field(particles, "amount")?,
            fast: registrar.field(particles, "speed")?,
            size: registrar.field(particles, "size")?,
            sway: registrar.field(particles, "sway")?,
            spin: registrar.field(particles, "spin")?,
            wind: registrar.field(particles, "wind")?,
            reach: registrar.field(particles, "reach")?,
            blend: registrar.field(particles, "blend")?,
        };
        let mut kinds = [None; 8];
        let mut access = Access::new().writes_res::<Motions>();
        for (kind, name) in kinds.iter_mut().zip(names) {
            let found = registrar.lookup(name)?;
            access = access.reads(found);
            *kind = Some(found);
        }
        registrar.resource(Motions::default())?;
        let change = registrar.lookup_event("rowl.scene.change")?;
        let enter = registrar.lookup_event("rowl.scene.enter")?;
        let resume = registrar.lookup_event("rowl.scene.resume")?;
        for event in [change, enter, resume] {
            access = access.listens(event);
        }
        let system = Collect {
            kinds: kinds.into_iter().flatten().collect(),
            queries: Vec::new(),
            fields,
            change,
            glides: BTreeMap::new(),
            bursts: [0; 2],
            number: 0,
        };
        registrar.system(
            SystemDesc::new("rowl.anim.collect", Stage::RenderPrep, access),
            system,
        )
    }
}

struct Fields {
    enter: Field<Value>,
    exit: Field<Value>,
    tracks: Field<Value>,
    repeat: Field<String>,
    delay: Field<f64>,
    speed: Field<f64>,
    pan: Field<f64>,
    zoom: Field<f64>,
    curve: Field<String>,
    shake: Field<Value>,
    effect: Field<String>,
    duration: Field<f64>,
    direction: Field<String>,
    easing: Field<String>,
    color: Field<String>,
    flash: Field<Value>,
    tint: Field<Value>,
    vignette: Field<Value>,
    flipbook: Field<Value>,
    definition: Field<Option<Id>>,
    expression: Field<String>,
    again: Field<bool>,
    gain: Field<f64>,
    end: Field<String>,
    skip: Field<bool>,
    filter: Field<Value>,
    kind: Field<String>,
    amount: Field<f64>,
    fast: Field<f64>,
    size: Field<f64>,
    sway: Field<f64>,
    spin: Field<f64>,
    wind: Field<[f64; 2]>,
    reach: Field<String>,
    blend: Field<String>,
}

struct Collect {
    /// Transform, animation, camera, transition, sprite, character, video and particles, each with its query.
    kinds: Vec<ComponentTypeId>,
    queries: Vec<PreparedQuery>,
    fields: Fields,
    /// A script changed something. The other events are the beginning of a scene.
    change: EventTypeId,
    glides: BTreeMap<(Part, Id), Glide>,
    bursts: [u64; 2],
    number: u64,
}

impl Collect {
    /// A script changed a field.
    fn note(&mut self, data: &BTreeMap<String, Value>) {
        let data = Inner::of_map(data);
        let field = data.text("field");
        match field {
            "rowl.camera.shake" => self.bursts[0] += 1,
            "rowl.transition.flash" => self.bursts[1] += 1,
            _ => {}
        }
        if let Some(part) = Part::read(field)
            && let Ok(object) = data.text("object").parse()
        {
            self.number += 1;
            let glide = Glide {
                number: self.number,
                from: from(data.get("from")),
                seconds: data.number("seconds", 0.0).max(0.0),
                curve: Curve::read(data.text("easing")).unwrap_or_default(),
            };
            self.glides.insert((part, object), glide);
        }
    }
}

/// A number, a pair or a colour.
fn from(value: Option<&Value>) -> [f32; 3] {
    match value {
        Some(Value::Text(text)) => {
            let [red, green, blue, _] = color(text).unwrap_or(WHITE);
            [red, green, blue]
        }
        Some(Value::List(pair)) => [
            number(pair.first()).unwrap_or(0.0),
            number(pair.get(1)).unwrap_or(0.0),
            0.0,
        ],
        value => [number(value).unwrap_or(0.0), 0.0, 0.0],
    }
}

/// The fields of a struct.
#[derive(Clone, Copy)]
struct Inner<'a>(Option<&'a BTreeMap<String, Value>>);

impl<'a> Inner<'a> {
    fn of_map(map: &'a BTreeMap<String, Value>) -> Self {
        Self(Some(map))
    }

    fn of(value: Option<&'a Value>) -> Self {
        match value {
            Some(Value::Map(map)) => Self(Some(map)),
            _ => Self(None),
        }
    }

    fn get(self, name: &str) -> Option<&'a Value> {
        self.0?.get(name)
    }

    fn number(self, name: &str, default: f32) -> f32 {
        number(self.get(name)).unwrap_or(default)
    }

    fn text(self, name: &str) -> &'a str {
        match self.get(name) {
            Some(Value::Text(text)) => text,
            _ => "",
        }
    }

    fn color(self, default: Color, opacity: f32) -> Option<Color> {
        let mut color = color(self.text("color")).unwrap_or(default);
        color[3] *= opacity.clamp(0.0, 1.0);
        (color[3] > LEAST).then_some(color)
    }
}

fn number(value: Option<&Value>) -> Option<f32> {
    let number = match value? {
        Value::Int(number) => *number as f32,
        Value::Float(number) => *number as f32,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

const WHITE: Color = [1.0; 4];
const BLACK: Color = [0.0, 0.0, 0.0, 1.0];

/// How an object comes or goes, if that takes time.
fn change(value: Inner<'_>) -> Option<Change> {
    Some(Change {
        effect: Effect::read(value.text("effect"))?,
        duration: long(value.number("duration", 0.0))?,
        direction: Direction::read(value.text("direction")),
        curve: Curve::read(value.text("easing")).unwrap_or_default(),
        color: WHITE,
    })
}

/// A duration that is one.
fn long(seconds: f32) -> Option<f32> {
    (seconds > 0.0).then(|| seconds.clamp(0.01, LONGEST))
}

fn track(value: &Value) -> Option<Track> {
    let value = Inner::of(Some(value));
    let Some(Value::List(keys)) = value.get("keys") else {
        return None;
    };
    let keys = keys.iter().map(|key| Inner::of(Some(key)));
    let mut keys: Vec<Key> = keys
        .filter_map(|key| {
            Some(Key {
                at: number(key.get("at"))?.max(0.0),
                value: number(key.get("value"))?,
                curve: Curve::read(key.text("easing")).unwrap_or_default(),
            })
        })
        .collect();
    keys.sort_by(|one, other| one.at.total_cmp(&other.at));
    Some(Track {
        channel: Channel::read(value.text("channel"))?,
        keys,
    })
}

fn shake(value: Inner<'_>) -> Option<Shake> {
    let direction = match value.get("direction") {
        Some(Value::List(pair)) => [0, 1].map(|axis| {
            pair.get(axis)
                .and_then(|part| number(Some(part)))
                .unwrap_or(1.0)
        }),
        _ => [1.0; 2],
    };
    Some(Shake {
        intensity: Some(value.number("intensity", 0.0)).filter(|far| *far > 0.0)?,
        duration: long(value.number("duration", 0.0))?,
        frequency: value.number("frequency", 25.0),
        damping: value.number("damping", 1.0),
        direction,
        beats: value.get("beats") == Some(&Value::Bool(true)),
    })
}

fn repeat(name: Option<&str>) -> Repeat {
    match name {
        Some("again") => Repeat::Again,
        Some("back_and_forth") => Repeat::BackAndForth,
        _ => Repeat::Once,
    }
}

impl Flipbook {
    /// Reads what an author wrote. `None` when there is only one picture.
    pub fn read(value: &Value) -> Option<Self> {
        let value = Inner::of(Some(value));
        let whole = |name| value.number(name, 0.0).clamp(0.0, 1e6) as u32;
        let book = Flipbook {
            columns: whole("columns").clamp(1, 1024),
            rows: whole("rows").clamp(1, 1024),
            count: whole("count"),
            fps: value.number("fps", 12.0).clamp(0.0, 1000.0),
            repeat: match value.text("repeat") {
                "" => Repeat::Again,
                name => repeat(Some(name)),
            },
            start: whole("start"),
        };
        (book.frames() > 1).then_some(book)
    }
}

impl Fields {
    fn animation(&self, data: ComponentRef<'_>) -> Animation {
        let tracks = match data.json(self.tracks) {
            Some(Value::List(tracks)) => tracks.iter().filter_map(track).collect(),
            _ => Vec::new(),
        };
        let seconds = |field| real(data.read(field)).unwrap_or(0.0).max(0.0);
        Animation {
            delay: seconds(self.delay),
            speed: seconds(self.speed),
            repeat: repeat(data.read(self.repeat)),
            tracks,
        }
    }

    fn camera(&self, data: ComponentRef<'_>) -> CameraMove {
        let seconds = |field| {
            let seconds = real(data.read(field)).unwrap_or(0.0);
            seconds.clamp(0.0, LONGEST)
        };
        CameraMove {
            pan: seconds(self.pan),
            zoom: seconds(self.zoom),
            curve: data
                .read(self.curve)
                .and_then(Curve::read)
                .unwrap_or_default(),
            shake: shake(Inner::of(data.json(self.shake))),
        }
    }

    fn transition(&self, data: ComponentRef<'_>, motions: &mut Motions) {
        let flash = Inner::of(data.json(self.flash));
        let effect = data.read(self.effect).and_then(Effect::read);
        let duration = real(data.read(self.duration)).and_then(long);
        let through = data.read(self.color).and_then(color).unwrap_or(BLACK);
        motions.transition = effect.zip(duration).map(|(effect, duration)| Change {
            effect,
            duration,
            direction: Direction::read(data.read(self.direction).unwrap_or_default()),
            curve: data
                .read(self.easing)
                .and_then(Curve::read)
                .unwrap_or_default(),
            color: match effect {
                Effect::Flash => flash.color(WHITE, 1.0).unwrap_or(WHITE),
                _ => through,
            },
        });
        let light = flash.number("intensity", 0.0).clamp(0.0, 1.0);
        motions.flash = long(flash.number("duration", 0.0))
            .zip(flash.color(WHITE, 1.0))
            .filter(|_| light > LEAST)
            .map(|(duration, color)| Flash {
                color,
                duration,
                intensity: light,
            });
        let tint = Inner::of(data.json(self.tint));
        motions.tint = tint.color(WHITE, tint.number("opacity", 0.0)).map(Tint);
        let vignette = Inner::of(data.json(self.vignette));
        let color = vignette.color(BLACK, vignette.number("intensity", 0.0));
        motions.vignette = color.map(|color| Vignette {
            color,
            radius: vignette.number("radius", 0.75).clamp(0.0, 1.0),
        });
        let filter = Inner::of(data.json(self.filter));
        motions.filter = Filter {
            gray: filter.number("gray", 0.0).clamp(0.0, 1.0),
            sepia: filter.number("sepia", 0.0).clamp(0.0, 1.0),
            brightness: filter.number("brightness", 1.0).clamp(0.0, 4.0),
            contrast: filter.number("contrast", 1.0).clamp(0.0, 4.0),
            blur: filter.number("blur", 0.0).clamp(0.0, 200.0),
        };
    }

    fn particles(&self, data: ComponentRef<'_>) -> Particles {
        let times = |field, least: f32| {
            let times = real(data.read(field)).unwrap_or(1.0);
            times.clamp(least, 1000.0)
        };
        let wind = data.read(self.wind).unwrap_or_default();
        let wind = wind.map(|side| real(Some(side)).unwrap_or(0.0).clamp(-1e5, 1e5));
        Particles {
            kind: data
                .read(self.kind)
                .and_then(Kind::read)
                .unwrap_or_default(),
            amount: times(self.amount, 0.0),
            speed: times(self.fast, -1000.0),
            size: times(self.size, 0.0),
            sway: times(self.sway, 0.0),
            spin: times(self.spin, -1000.0),
            wind,
            reach: match data.read(self.reach) {
                Some("within") => Reach::Within,
                Some("from") => Reach::From,
                _ => Reach::Kind,
            },
            blend: match data.read(self.blend) {
                Some("normal") => Some(Blend::Normal),
                Some("add") => Some(Blend::Add),
                Some("multiply") => Some(Blend::Multiply),
                _ => None,
            },
            seed: 0,
        }
    }
}

fn real(number: Option<f64>) -> Option<f32> {
    number
        .map(|number| number as f32)
        .filter(|number| number.is_finite())
}

impl System for Collect {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        let kinds = self.kinds.iter();
        self.queries = kinds
            .map(|kind| cx.prepare(QuerySpec::new().with(*kind)))
            .collect();
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        for event in cx.events.read() {
            if event.kind == self.change {
                self.note(&event.data);
            } else {
                self.glides.clear();
            }
        }
        let mut motions = Motions {
            glides: self.glides.clone(),
            bursts: self.bursts,
            ..Motions::default()
        };
        let fields = &self.fields;
        for (part, (kind, query)) in self.kinds.iter().zip(&mut self.queries).enumerate() {
            for object in cx.scene.query(query) {
                let (Some(id), Some(data)) = (
                    cx.scene.objects().id_of(object),
                    cx.scene.get(object, *kind)?,
                ) else {
                    continue;
                };
                match part {
                    0 => {
                        let of = |field| change(Inner::of(data.json(field)));
                        motions
                            .enter
                            .extend(of(fields.enter).map(|change| (id, change)));
                        motions
                            .exit
                            .extend(of(fields.exit).map(|change| (id, change)));
                    }
                    1 => {
                        motions.animations.insert(id, fields.animation(data));
                    }
                    // Of several the last one counts.
                    2 => motions.camera = fields.camera(data),
                    3 => fields.transition(data, &mut motions),
                    4 => {
                        let book = data.json(fields.flipbook).and_then(Flipbook::read);
                        motions.flipbooks.extend(book.map(|book| (id, book)));
                    }
                    6 => {
                        let gain = real(data.read(fields.gain)).unwrap_or(1.0);
                        let video = Video {
                            looped: data.read(fields.again).unwrap_or(false),
                            gain: gain.clamp(0.0, 1.0),
                            goes_on: data.read(fields.end) != Some("stay"),
                            skip: data.read(fields.skip).unwrap_or(true),
                        };
                        // What never ends has no end to go on from.
                        let goes_on = video.goes_on && !video.looped;
                        motions.videos.insert(id, Video { goes_on, ..video });
                    }
                    7 => {
                        let mut found = fields.particles(data);
                        let same = motions.particles.values();
                        found.seed = same.filter(|one| one.kind == found.kind).count() as u64;
                        motions.particles.insert(id, found);
                    }
                    _ => {
                        let role = Role {
                            definition: data.read(fields.definition).flatten(),
                            expression: data.read(fields.expression).unwrap_or("").to_owned(),
                        };
                        motions.characters.insert(id, role);
                    }
                }
            }
        }
        *cx.res.get_mut::<Motions>()? = motions;
        Ok(())
    }
}

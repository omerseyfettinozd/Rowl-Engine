//! What moves in the picture of a scene: how scenes and objects come and go, the camera, and the
//! animations of the author. The game itself only knows where everything comes to rest.

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;
use std::time::Duration;

use rowl_anim::{
    Change, Direction, Effect, Flipbook, Glide, Motions, Part, Particles, Pose, Repeat, Vignette,
};
use rowl_frame::{Blend, Color, DrawList, Filter, ImagePart, Quad, Rect, TextureId, Transform};
use rowl_render::{Camera, SceneView, Sprite};
use rowl_util::Id;

use rowl_video::is_video;

use crate::cast::{AHEAD, Cast, Look, Manner, Voice, files, held, now as spoken};
use crate::films::Showing;
use crate::play::Play;
use crate::specks;

/// How many blocks a picture falls into, sideways and down.
const BLOCKS: [u32; 2] = [32, 18];
/// The part of the time in which a flash gets bright.
const BRIGHT: f32 = 0.2;
/// The picture of a vignette is so many pixels wide and high.
const ROUND: u32 = 256;
/// The time from one picture to the next while something moves.
const FRAME: Duration = Duration::from_millis(16);

/// The texture of an image, and its size in pixels.
pub type Found = Option<(TextureId, [u32; 2])>;

/// An object that is there.
#[derive(Clone, Copy, Debug)]
struct Birth {
    /// `None` until it is seen for the first time.
    since: Option<Duration>,
    /// It was there all along, for all the player knows.
    old: bool,
    /// It really was: the player came back to it.
    past: bool,
}

/// Something that happens once. It begins when it is seen for the first time.
#[derive(Clone, Copy, Debug, Default)]
struct Once {
    since: Option<Duration>,
    over: bool,
}

/// What a script changes little by little.
#[derive(Clone, Copy, Debug)]
struct Slide {
    from: [f32; 3],
    since: Option<Duration>,
    glide: Glide,
}

impl Slide {
    /// Where it is, on the way to `to`.
    fn at(&self, now: Duration, to: [f32; 3]) -> [f32; 3] {
        let part = self
            .glide
            .curve
            .at(after(self.since, now) / self.glide.seconds);
        [0, 1, 2].map(|at| self.from[at] + (to[at] - self.from[at]) * part)
    }

    fn goes(&self, now: Duration) -> bool {
        after(self.since, now) < self.glide.seconds
    }
}

/// A character that is there.
#[derive(Clone, Debug)]
struct Actor {
    cast: Cast,
    /// How it looked before somebody else spoke, and since when it does no longer.
    from: Manner,
    to: Manner,
    turned: Option<Duration>,
    /// The layers of its expression before, while they are still seen.
    before: Vec<(String, Look)>,
    changed: Option<Duration>,
}

/// An image, or a part of one, as it is seen at a moment.
#[derive(Clone, Debug)]
struct Piece {
    sprite: Sprite,
    /// The cell of a sheet.
    cell: Option<(Flipbook, u32)>,
    /// In how many seconds there will be another one.
    next: Option<f32>,
    /// It is not one image, but many small ones.
    many: Option<Particles>,
}

/// An object that is not there any more, but still seen.
#[derive(Clone, Debug)]
struct Leaving {
    layer: i64,
    pieces: Vec<Piece>,
    /// Where the player looked when it was still there.
    camera: Camera,
    change: Change,
    since: Option<Duration>,
}

/// Where an object is seen, for somebody who wants to take hold of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The object.
    pub object: Id,
    /// Its box as the author wrote it, before it is scaled and turned.
    pub area: Rect,
    /// From there to the picture of the game.
    pub shown: Transform,
    /// From a place in the scene to the picture: the camera, for something as near as this.
    pub camera: Transform,
    /// Whether something of it can be seen.
    pub visible: bool,
    /// Whether its size was written by the author; otherwise it follows from something else.
    pub sized: bool,
}

/// The picture of the scene as time goes by.
///
/// Whoever shows it gives the time, from any beginning. Something new begins when it is drawn for
/// the first time.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// Which scene of the story it is.
    scenes: Option<[u64; 2]>,
    view: SceneView,
    motions: Motions,
    /// When the scene was seen for the first time.
    since: Option<Duration>,
    /// The shake and the flash of the scene.
    shake: Once,
    flash: Once,
    slides: BTreeMap<(Part, Id), Slide>,
    /// What a script did with the camera of this scene, which no longer follows its own pace.
    steered: BTreeSet<Part>,
    /// The scene takes the place of another.
    changes: bool,
    /// Where the player looked before, and since when that changes.
    from: Camera,
    looks: Option<Duration>,
    born: BTreeMap<Id, Birth>,
    leaving: Vec<Leaving>,
    actors: BTreeMap<Id, Actor>,
    /// Letters of what is said still come.
    talking: bool,
    voice: Voice,
    /// In how many seconds an image is followed by the next one.
    next: Option<f32>,
    /// Nothing moves without need.
    quiet: bool,
    /// When it was drawn last.
    last: Duration,
    /// The vignette whose picture was made last.
    pub(crate) round: Option<f32>,
    /// The shapes of the particles were given to the graphics card.
    pub(crate) shapes: bool,
    /// What the scene before was seen through.
    through: Filter,
}

fn after(since: Option<Duration>, now: Duration) -> f32 {
    since.map_or(0.0, |since| now.saturating_sub(since).as_secs_f32())
}

/// For players who do not want things to move.
fn calm(motions: &mut Motions) {
    if let Some(change) = &mut motions.transition
        && change.effect != Effect::Fade
    {
        change.effect = Effect::Dissolve;
    }
    for change in motions.enter.values_mut().chain(motions.exit.values_mut()) {
        change.effect = Effect::Fade;
    }
    motions.flash = None;
    for glide in motions.glides.values_mut() {
        glide.seconds = 0.0;
    }
    for book in motions.flipbooks.values_mut() {
        *book = held(*book);
    }
    motions.camera = rowl_anim::CameraMove::default();
    motions.animations.retain(|_, animation| {
        // Where an animation ends is part of the story, so only the way there is left out.
        for track in &mut animation.tracks {
            track.keys.drain(..track.keys.len().saturating_sub(1));
            track.keys.iter_mut().for_each(|key| key.at = 0.0);
        }
        animation.repeat == Repeat::Once && animation.speed > 0.0
    });
}

impl Motion {
    /// The number of the picture of the scene before, see [`refresh`](Self::refresh).
    pub const BEFORE: TextureId = TextureId(4 << 32);
    const VIGNETTE: TextureId = TextureId((4 << 32) + 1);
    const SHAPES: TextureId = TextureId((4 << 32) + 2);

    /// Takes over what the scene shows now. When it takes the place of another one, this gives the
    /// picture of that one: whoever draws has to keep it as [`BEFORE`](Self::BEFORE), or else to
    /// call [`finish`](Self::finish).
    pub fn refresh(&mut self, play: &Play, image: impl Fn(&str) -> Found) -> Option<DrawList> {
        let mut motions = play.motions().cloned().unwrap_or_default();
        let quiet = play.settings().reduced_motion;
        self.quiet = quiet;
        if quiet {
            calm(&mut motions);
        }
        // What goes away does so with its mouth shut.
        self.talking = false;
        let scenes = play.scenes();
        let was = self.scenes.replace(scenes);
        let new = was != Some(scenes);
        // What was gone back to or loaded has happened already.
        let again = scenes[1] != was.map_or(0, |was| was[1]);
        let mut view = play.view().cloned().unwrap_or_default();
        view.size = play.size().map(|side| side as f32);
        let before = (new && !again && motions.transition.is_some()).then(|| {
            // Nobody has seen a scene that was gone at once, so it did not begin either.
            let mut before = match self.since {
                Some(_) => self.draw(self.last, &image),
                None => self.still(&image),
            };
            before.size = view.size;
            // The new scene is seen through it as well, for as long as both are there.
            before.filter = None;
            before
        });
        if new {
            self.through = self.motions.filter;
        }

        let camera = self.camera(self.last);
        if new {
            self.since = None;
            let once = Once {
                since: None,
                over: again,
            };
            (self.shake, self.flash) = (once, once);
            self.changes = before.is_some();
        } else {
            let bursts = [&mut self.shake, &mut self.flash].into_iter();
            for (at, once) in bursts.enumerate() {
                if motions.bursts[at] != self.motions.bursts[at] {
                    *once = Once::default();
                }
            }
        }
        let was: BTreeSet<Id> = self.seen().collect();
        self.slide(&motions, new, again);
        // One that a script makes clear is there until nothing can be seen of it.
        let slides = &self.slides;
        let there = |sprite: &Sprite| {
            let clears = |id| slides.contains_key(&(Part::Opacity, id));
            sprite.color[3] > 0.0 || sprite.object.is_some_and(clears)
        };
        view.sprites.retain(there);
        let there = |view: &SceneView, id: Id| {
            let mut objects = view.sprites.iter().map(|sprite| sprite.object);
            objects.any(|object| object == Some(id))
        };
        if again || self.changes && new {
            self.leaving.clear();
        } else {
            for sprite in &self.view.sprites {
                let gone = |id: &Id| was.contains(id) && (new || !there(&view, *id));
                let Some(id) = sprite.object.filter(gone) else {
                    continue;
                };
                if let Some(change) = self.motions.exit.get(&id) {
                    let pieces = self.pieces(&self.slid(sprite, self.last), self.last);
                    self.leaving.push(Leaving {
                        layer: sprite.layer,
                        pieces,
                        camera,
                        change: *change,
                        since: None,
                    });
                }
            }
        }
        self.leaving.sort_by_key(|gone| gone.layer);
        if new {
            self.born.clear();
        }
        self.born.retain(|id, _| there(&view, *id));
        for id in view.sprites.iter().filter_map(|sprite| sprite.object) {
            let birth = Birth {
                since: None,
                old: again,
                past: again,
            };
            self.born.entry(id).or_insert(birth);
        }
        if again {
            self.from = view.camera;
        } else if new || view.camera != self.view.camera {
            (self.from, self.looks) = (camera, None);
            self.from.shift = [0.0; 2];
        }
        self.act(play, &motions, quiet, new);
        (self.view, self.motions) = (view, motions);
        before
    }

    /// The objects that were not clear when the scene was drawn last.
    fn seen(&self) -> impl Iterator<Item = Id> {
        let seen = |sprite: &&Sprite| self.slid(sprite, self.last).color[3] > 0.0;
        self.view
            .sprites
            .iter()
            .filter(seen)
            .filter_map(|sprite| sprite.object)
    }

    /// Begins with what scripts changed since the last call.
    fn slide(&mut self, motions: &Motions, new: bool, again: bool) {
        if new {
            self.slides.clear();
            self.steered.clear();
        }
        let old = &self.motions.glides;
        for (key, glide) in &motions.glides {
            let known = !new && old.get(key).is_some_and(|old| old.number == glide.number);
            if known || again {
                continue;
            }
            let shown = if new { None } else { self.shown(*key) };
            let slide = Slide {
                from: shown.unwrap_or(glide.from),
                since: None,
                glide: *glide,
            };
            let part = key.0;
            if [Part::CameraPosition, Part::CameraZoom, Part::CameraRotation].contains(&part) {
                self.steered.insert(part);
                // There is only one that the player looks through.
                self.slides.retain(|(other, _), _| *other != part);
            }
            if glide.seconds > 0.0 {
                self.slides.insert(*key, slide);
            } else {
                self.slides.remove(key);
            }
        }
    }

    /// What was seen last of something that a script can change.
    fn shown(&self, (part, id): (Part, Id)) -> Option<[f32; 3]> {
        let camera = self.camera(self.last);
        match part {
            Part::CameraPosition => return Some([camera.position[0], camera.position[1], 0.0]),
            Part::CameraZoom => return Some([camera.zoom, 0.0, 0.0]),
            Part::CameraRotation => return Some([camera.rotation, 0.0, 0.0]),
            _ => {}
        }
        let mut sprites = self.view.sprites.iter();
        let sprite = sprites.find(|sprite| sprite.object == Some(id))?;
        Some(value(&self.slid(sprite, self.last), part))
    }

    /// A sprite where the changes of scripts have brought it so far.
    fn slid(&self, sprite: &Sprite, now: Duration) -> Sprite {
        let mut slid = sprite.clone();
        let Some(id) = sprite.object else {
            return slid;
        };
        for part in SLIDES {
            if let Some(slide) = self.slides.get(&(part, id)) {
                let [x, y, z] = slide.at(now, value(sprite, part));
                match part {
                    Part::Position => slid.position = [x, y],
                    Part::Scale => slid.scale = x,
                    Part::Rotation => slid.rotation = x,
                    Part::Opacity => slid.color[3] = x,
                    _ => slid.color[..3].copy_from_slice(&[x, y, z]),
                }
            }
        }
        slid
    }

    /// Who is there and how they look, now that somebody speaks.
    fn act(&mut self, play: &Play, motions: &Motions, calm: bool, new: bool) {
        let roles = motions.characters.values();
        let known: Vec<_> = roles.filter_map(|role| role.definition).collect();
        let (voice, asked) = spoken(play, &known);
        self.voice = voice;
        let mut actors = BTreeMap::new();
        // Nobody sees those who are hidden.
        let born = &self.born;
        let seen = motions.characters.iter();
        for (id, role) in seen.filter(|(id, _)| born.contains_key(id)) {
            let asked = asked.iter().find(|(who, _)| Some(*who) == role.definition);
            let asked = asked.map_or("", |(_, expression)| expression);
            let Some(cast) = Cast::new(play.project(), role, asked, calm) else {
                continue;
            };
            let to = cast.manner(voice);
            let was = self.actors.remove(id).filter(|_| !new);
            let actor = match was {
                None => Actor {
                    cast,
                    from: to,
                    to,
                    turned: None,
                    before: Vec::new(),
                    changed: None,
                },
                Some(mut was) => {
                    if was.to != to {
                        was.from = was.manner(self.last);
                        (was.to, was.turned) = (to, None);
                    }
                    if was.cast.layers != cast.layers {
                        was.before = std::mem::take(&mut was.cast.layers);
                        was.changed = None;
                    }
                    Actor { cast, ..was }
                }
            };
            actors.insert(*id, actor);
        }
        self.actors = actors;
    }

    /// Whether the letters of what is said still come, so that who says it moves the mouth.
    pub fn set_talking(&mut self, talking: bool) {
        self.talking = talking;
    }

    /// The next scene is another one, even if it is that of another game.
    pub(crate) fn leave(&mut self) {
        self.scenes = None;
    }

    /// Everything that happens once is over; what goes on without an end still does.
    pub fn finish(&mut self) {
        (self.shake.over, self.flash.over) = (true, true);
        self.changes = false;
        self.leaving.clear();
        self.slides.clear();
        self.from = self.view.camera;
        for birth in self.born.values_mut() {
            birth.old = true;
        }
        for actor in self.actors.values_mut() {
            actor.from = actor.to;
            actor.before.clear();
        }
    }

    /// Whether the scene before is still seen.
    pub fn changes(&self) -> bool {
        self.changes
    }

    /// The videos that are seen, from back to front.
    pub(crate) fn films(&self, now: Duration) -> Vec<Showing> {
        let mut films = Vec::new();
        for sprite in &self.view.sprites {
            let known = sprite.object.and_then(|id| Some((id, self.born.get(&id)?)));
            let slid = self.slid(sprite, now);
            let Some((object, birth)) = known.filter(|_| slid.color[3] > 0.0) else {
                continue;
            };
            let time = birth
                .since
                .map_or(Duration::ZERO, |since| now.saturating_sub(since));
            for piece in self.pieces(&slid, now) {
                let image = piece.sprite.image;
                if !is_video(&image) {
                    continue;
                }
                let own = self.motions.videos.get(&object);
                let own = own.filter(|_| image == sprite.image);
                let video = own.copied().unwrap_or_default();
                // Whoever comes back to a video that the story waits for sees it again.
                let over = birth.past && !video.looped && !video.goes_on;
                films.push(Showing {
                    image,
                    object,
                    time: if over {
                        f64::INFINITY
                    } else {
                        time.as_secs_f64()
                    },
                    held: self.quiet && video.looped,
                    video,
                });
            }
        }
        films
    }

    /// Images that are seen now or will be soon, but are not in the view of the scene.
    pub fn images(&self, now: Duration) -> Vec<String> {
        self.images_until(now, AHEAD)
    }

    /// Whether one of them is needed before long and still has to be loaded.
    pub fn lacks(&self, now: Duration, known: impl Fn(&str) -> bool) -> bool {
        let soon = self.images_until(now, AHEAD / 2);
        soon.iter().any(|image| !known(image))
    }

    fn images_until(&self, now: Duration, ahead: u32) -> Vec<String> {
        let gone = self.leaving.iter().flat_map(|gone| &gone.pieces);
        let mut images: Vec<_> = gone.map(|piece| piece.sprite.image.clone()).collect();
        for sprite in &self.view.sprites {
            let Some(id) = sprite.object else { continue };
            // Nobody else needs the image of one that will be clear.
            if sprite.color[3] == 0.0 {
                images.push(sprite.image.clone());
            }
            let time = self.age(id, now);
            if let Some(book) = self.motions.flipbooks.get(&id) {
                images.extend(files(&sprite.image, Some(book), time, ahead));
            }
            if let Some(actor) = self.actors.get(&id) {
                let layers = actor.cast.layers.iter().chain(&actor.before);
                images.extend(layers.flat_map(|(_, look)| look.images(time, ahead)));
            }
        }
        images.retain(|image| !image.is_empty());
        images
    }

    /// How long an object has been there. What happened once is long over for one from before.
    fn age(&self, id: Id, now: Duration) -> f32 {
        self.born
            .get(&id)
            .map_or(0.0, |birth| after(birth.since, now))
    }

    /// What is seen of a sprite: its own image, and the layers of a character over it.
    fn pieces(&self, sprite: &Sprite, now: Duration) -> Vec<Piece> {
        let plain = |sprite: Sprite| Piece {
            sprite,
            cell: None,
            next: None,
            many: None,
        };
        let Some(id) = sprite.object else {
            return vec![plain(sprite.clone())];
        };
        let time = self.age(id, now);
        let old = self.born.get(&id).is_some_and(|birth| birth.old);
        let shown = |sprite: Sprite, book: Option<&Flipbook>| {
            let Some(book) = book else {
                return plain(sprite);
            };
            let over = old && book.repeat == Repeat::Once;
            let frame = if over { book.rest() } else { book.at(time) };
            let image = match book.is_sheet() {
                true => sprite.image.clone(),
                false => book.file(&sprite.image, frame),
            };
            Piece {
                sprite: Sprite { image, ..sprite },
                cell: book.is_sheet().then_some((*book, frame)),
                next: book.next(time).filter(|_| !over),
                many: None,
            }
        };
        if let Some(particles) = self.motions.particles.get(&id) {
            let book = self.motions.flipbooks.get(&id);
            return vec![Piece {
                many: Some(*particles),
                ..shown(sprite.clone(), book)
            }];
        }
        let mut pieces = Vec::new();
        let actor = self.actors.get(&id);
        let mut base = sprite.clone();
        if let Some(actor) = actor {
            let manner = actor.manner(now);
            let up = match self.talks(actor) {
                true => manner.bob[0] * (now.as_secs_f32() * manner.bob[1] * PI).sin().abs(),
                false => 0.0,
            };
            for (part, by) in base.color.iter_mut().zip(manner.color) {
                *part *= by;
            }
            base.scale *= manner.scale;
            base.position[0] += manner.shift[0];
            base.position[1] += manner.shift[1] - up;
        }
        if !base.image.is_empty() {
            pieces.push(shown(base.clone(), self.motions.flipbooks.get(&id)));
        }
        let Some(actor) = actor else {
            return pieces;
        };
        let layer = |look: &Look, opacity: f32| {
            // It stays where it is on the character, however that is turned.
            let shift = look.shift.map(|far| far * base.scale);
            let shift = Transform::rotate(base.rotation).apply(shift);
            let mut sprite = Sprite {
                image: look.image.clone(),
                position: [0, 1].map(|axis| base.position[axis] + shift[axis]),
                ..base.clone()
            };
            sprite.color[3] *= look.opacity * opacity;
            if self.talks(actor) && !look.talk.is_empty() {
                let turned = (now.as_secs_f32() * look.talk_fps + 1e-4) as usize;
                sprite.image = look.talk[turned % look.talk.len()].clone();
                let next = (turned + 1) as f32 / look.talk_fps - now.as_secs_f32();
                return Piece {
                    next: (look.talk.len() > 1).then_some(next.max(0.0)),
                    ..plain(sprite)
                };
            }
            // Two of them do not close their eyes together.
            let seed = u128::from_be_bytes(id.to_bytes()) as u64;
            let (blink, next) = look.blink.at(time, seed);
            let mut piece = match blink.and_then(|frame| look.blinks.get(frame as usize)) {
                Some(image) => {
                    sprite.image.clone_from(image);
                    plain(sprite)
                }
                None => shown(sprite, look.book.as_ref()),
            };
            piece.next = [piece.next, next].into_iter().flatten().reduce(f32::min);
            piece
        };
        let blend = 1.0 - actor.blended(now);
        // Layers that the new expression does not have go away where they were.
        let mut order: Vec<&str> = Vec::new();
        order.extend(actor.cast.layers.iter().map(|(name, _)| name.as_str()));
        if blend > 0.0 {
            let mut place = 0;
            for (name, _) in &actor.before {
                match order.iter().position(|known| known == name) {
                    Some(at) => place = at + 1,
                    None => {
                        order.insert(place, name);
                        place += 1;
                    }
                }
            }
        }
        let find = |layers: &'_ [(String, Look)], name: &str| {
            let mut layers = layers.iter();
            layers
                .find(|(layer, _)| layer == name)
                .map(|(_, look)| look.clone())
        };
        for name in order {
            let look = find(&actor.cast.layers, name);
            let before = find(&actor.before, name).filter(|_| blend > 0.0);
            if let Some(look) = &look {
                // One that takes the place of another is under it, so that nothing shines through.
                let comes = before.is_none() && !actor.before.is_empty();
                pieces.push(layer(look, if comes { 1.0 - blend } else { 1.0 }));
            }
            if let Some(before) = before.filter(|before| Some(before) != look.as_ref()) {
                pieces.push(layer(&before, blend));
            }
        }
        pieces
    }

    /// Whether this one says what is still coming.
    fn talks(&self, actor: &Actor) -> bool {
        self.talking && self.voice == Voice::Of(actor.cast.definition)
    }

    /// Whether the picture will be another one soon.
    pub fn moves(&self) -> bool {
        let now = self.last;
        let goes = |once: Once, seconds: Option<f32>| {
            !once.over && seconds.is_some_and(|seconds| after(once.since, now) < seconds)
        };
        let shake = self.motions.camera.shake.map(|shake| shake.duration);
        let flash = self.motions.flash.map(|flash| flash.duration);
        let once = goes(self.shake, shake) || goes(self.flash, flash);
        let slides = self.slides.values().any(|slide| slide.goes(now));
        let camera = self.motions.camera;
        let looks =
            self.from != self.view.camera && after(self.looks, now) < camera.pan.max(camera.zoom);
        let object = |(id, birth): (&Id, &Birth)| {
            let time = after(birth.since, now);
            let enter = self.motions.enter.get(id).filter(|_| !birth.old);
            let animation = self.motions.animations.get(id);
            enter.is_some_and(|change| time < change.duration)
                || animation.is_some_and(|animation| {
                    animation.is_endless() || (!birth.old && !animation.is_over(time))
                })
        };
        let acts = |actor: &Actor| {
            let bobs = self.talks(actor) && actor.to.bob[0] != 0.0;
            bobs || actor.part(now) < 1.0 || actor.blended(now) < 1.0
        };
        let acts = self.actors.values().any(acts);
        let floats = |sprite: &Sprite| {
            let particles = |id| self.motions.particles.get(&id);
            let particles = sprite.object.and_then(particles);
            particles.is_some_and(Particles::moves) && sprite.color[3] > 0.0
        };
        let floats = !self.quiet && self.view.sprites.iter().any(floats);
        self.changes
            || acts
            || floats
            || once
            || slides
            || looks
            || !self.leaving.is_empty()
            || self.born.iter().any(object)
    }

    /// When the picture has to be drawn again.
    pub fn wait(&self) -> Option<Duration> {
        // A little later, so that it has surely come by then.
        let next = self
            .next
            .and_then(|next| Duration::try_from_secs_f32(next).ok());
        let next = next.map(|next| next + Duration::from_millis(1));
        if self.moves() { Some(FRAME) } else { next }
    }

    fn camera(&self, now: Duration) -> Camera {
        let (from, to) = (self.from, self.view.camera);
        let (moves, time) = (self.motions.camera, after(self.looks, now));
        let part = |part: Part, duration: f32| match duration > 0.0 && !self.steered.contains(&part)
        {
            true => moves.curve.at(time / duration),
            false => 1.0,
        };
        let pan = part(Part::CameraPosition, moves.pan);
        let turn = part(Part::CameraRotation, moves.pan);
        let zoom = part(Part::CameraZoom, moves.zoom);
        let mix = |from: f32, to: f32, part: f32| match part == 1.0 {
            true => to,
            false => from + (to - from) * part,
        };
        let shake = moves.shake.filter(|_| !self.shake.over);
        let slid = |part: Part, to: [f32; 3]| {
            let mut slides = self.slides.iter();
            let slide = slides.find(|((other, _), _)| *other == part);
            slide.map(|(_, slide)| slide.at(now, to))
        };
        let mut camera = Camera {
            position: [0, 1].map(|axis| mix(from.position[axis], to.position[axis], pan)),
            rotation: mix(from.rotation, to.rotation, turn),
            zoom: mix(from.zoom, to.zoom, zoom),
            shift: shake.map_or([0.0; 2], |shake| shake.at(after(self.shake.since, now))),
        };
        if let Some([x, y, _]) = slid(Part::CameraPosition, [to.position[0], to.position[1], 0.0]) {
            camera.position = [x, y];
        }
        if let Some([zoom, ..]) = slid(Part::CameraZoom, [to.zoom, 0.0, 0.0]) {
            camera.zoom = zoom;
        }
        if let Some([rotation, ..]) = slid(Part::CameraRotation, [to.rotation, 0.0, 0.0]) {
            camera.rotation = rotation;
        }
        camera
    }

    /// The picture of the scene where everything is at rest.
    pub fn still(&self, image: impl Fn(&str) -> Found) -> DrawList {
        let mut still = self.clone();
        still.finish();
        still.talking = false;
        still.quiet = true;
        still.motions.animations.retain(|_, one| !one.is_endless());
        still.draw(self.last, image)
    }

    /// Where an object is that has no image, only a box.
    pub(crate) fn place(&self, sprite: &Sprite, object: Id) -> Placed {
        const NONE: [u32; 2] = [100; 2];
        let (camera, size) = (self.camera(self.last), self.view.size);
        let (area, shown) = camera.place(size, sprite, NONE);
        Placed {
            object,
            area,
            shown,
            camera: camera.seen(size, sprite.parallax),
            visible: true,
            sized: true,
        }
    }

    /// Where the objects are that [`draw`](Self::draw) showed last, from back to front.
    pub fn placed(&self, image: impl Fn(&str) -> Found) -> Vec<Placed> {
        /// As large is a picture that is not there.
        const NONE: [u32; 2] = [100; 2];
        let (now, size) = (self.last, self.view.size);
        let camera = self.camera(now);
        let placed = |sprite: &Sprite| {
            let object = sprite.object?;
            let sprite = &self.slid(sprite, now);
            let many = self.motions.particles.contains_key(&object);
            if many && specks::whole(sprite) {
                // They are everywhere, but whoever points there means what is behind them.
                return Some(Placed {
                    object,
                    area: Rect::new(0.0, 0.0, size[0], size[1]),
                    shown: Transform::IDENTITY,
                    camera: Transform::IDENTITY,
                    visible: false,
                    sized: true,
                });
            }
            let time = self.age(object, now);
            let pose = self.motions.animations.get(&object);
            let pose = pose.map(|one| match one.is_endless() {
                true => one.at(time),
                false => one.rest(),
            });
            let posed = pose.map_or_else(|| sprite.clone(), |pose| posed(sprite, pose));
            let piece = self.pieces(&posed, now).into_iter().next();
            let pixels = piece.as_ref().and_then(|piece| {
                let (_, pixels) = image(&piece.sprite.image)?;
                Some(
                    piece
                        .cell
                        .map_or(pixels, |(book, at)| book.cell(at, pixels).1),
                )
            });
            let shown = piece.map_or(posed, |piece| piece.sprite);
            let pixels = match many {
                true => size.map(|side| (side as u32).max(1)),
                false => pixels.unwrap_or(NONE),
            };
            let (area, _) = camera.place(size, sprite, pixels);
            // It may be drawn beside the place where it was put.
            let (moved, way) = camera.place(size, &shown, pixels);
            Some(Placed {
                object,
                area,
                shown: Transform::translate(moved.x - area.x, moved.y - area.y).then(way),
                camera: camera.seen(size, sprite.parallax),
                visible: shown.color[3] > 0.0,
                sized: true,
            })
        };
        self.view.sprites.iter().filter_map(placed).collect()
    }

    /// The picture of the scene. `image` finds an image and its size in pixels.
    pub fn draw(&mut self, now: Duration, image: impl Fn(&str) -> Found) -> DrawList {
        self.last = now;
        self.since.get_or_insert(now);
        self.looks.get_or_insert(now);
        self.shake.since.get_or_insert(now);
        self.flash.since.get_or_insert(now);
        for slide in self.slides.values_mut() {
            slide.since.get_or_insert(now);
        }
        self.slides.retain(|_, slide| slide.goes(now));
        for birth in self.born.values_mut() {
            birth.since.get_or_insert(now);
        }
        for gone in &mut self.leaving {
            gone.since.get_or_insert(now);
        }
        for actor in self.actors.values_mut() {
            actor.turned.get_or_insert(now);
            actor.changed.get_or_insert(now);
            if actor.blended(now) == 1.0 {
                actor.before.clear();
            }
        }
        let time = |gone: &Leaving| after(gone.since, now);
        self.leaving
            .retain(|gone| time(gone) < gone.change.duration);
        let since = after(self.since, now);
        let change = self.motions.transition.filter(|_| self.changes);
        let change = change.filter(|change| since < change.duration);
        self.changes = change.is_some();

        let size = self.view.size;
        let camera = self.camera(now);
        let mut quads = Vec::new();
        let mut next: Option<f32> = None;
        // Players who do not want things to move see all of them, but at rest.
        let moment = if self.quiet { 0.0 } else { now.as_secs_f64() };
        let mut draw = |piece: &Piece, camera: &Camera, effect: Option<(Change, f32)>| {
            if let Some(particles) = &piece.many {
                let sprite = &piece.sprite;
                let own = image(&sprite.image).map(|(texture, pixels)| {
                    let cell = piece.cell.map(|(book, frame)| book.cell(frame, pixels));
                    let (cell, size) = cell.unwrap_or((Rect::FULL, pixels));
                    (texture, cell, size)
                });
                // An image of the author that is not there yet is waited for.
                if own.is_none() && !sprite.image.is_empty() {
                    return;
                }
                let mut sprite = sprite.clone();
                sprite.color[3] *= effect.map_or(1.0, |(_, part)| part);
                quads.extend(specks::draw(
                    particles,
                    moment,
                    &sprite,
                    camera,
                    size,
                    Self::SHAPES,
                    own,
                ));
                if sprite.color[3] > 0.0 {
                    next = [next, piece.next].into_iter().flatten().reduce(f32::min);
                }
                return;
            }
            if let Some((texture, pixels)) = image(&piece.sprite.image) {
                let cell = piece.cell.map(|(book, frame)| book.cell(frame, pixels));
                let pixels = cell.map_or(pixels, |(_, size)| size);
                let mut quad = camera.quad(size, &piece.sprite, texture, pixels);
                if let Some((cell, _)) = cell {
                    let Rect { x, y, w, h } = quad.uv;
                    let (x, y) = (cell.x + x * cell.w, cell.y + y * cell.h);
                    quad.uv = Rect::new(x, y, w * cell.w, h * cell.h);
                }
                // Nobody has to wait for the next picture of what cannot be seen.
                if piece.next.is_some() && quad.color[3] > 0.0 && seen(&quad, size) {
                    next = [next, piece.next].into_iter().flatten().reduce(f32::min);
                }
                match effect {
                    Some((change, part)) => come(quad, size, &change, part, &mut quads),
                    None => quads.push(quad),
                }
            }
        };
        let mut leaving = self.leaving.iter().peekable();
        for sprite in &self.view.sprites {
            let sprite = &self.slid(sprite, now);
            while let Some(gone) = leaving.next_if(|gone| gone.layer <= sprite.layer) {
                leave(gone, time(gone), &mut draw);
            }
            if sprite.color[3] <= 0.0 {
                continue;
            }
            let known = sprite.object.and_then(|id| Some((id, self.born.get(&id)?)));
            let Some((id, birth)) = known else {
                for piece in self.pieces(sprite, now) {
                    draw(&piece, &camera, None);
                }
                continue;
            };
            let time = after(birth.since, now);
            let pose = self.motions.animations.get(&id);
            let pose = pose.map(|animation| match birth.old && !animation.is_endless() {
                true => animation.rest(),
                false => animation.at(time),
            });
            let enter = self.motions.enter.get(&id);
            let enter = enter.filter(|change| !birth.old && time < change.duration);
            let effect = enter.map(|change| (*change, change.at(time)));
            let posed = pose.map(|pose| posed(sprite, pose));
            for piece in self.pieces(posed.as_ref().unwrap_or(sprite), now) {
                draw(&piece, &camera, effect);
            }
        }
        for gone in leaving {
            leave(gone, time(gone), &mut draw);
        }
        self.next = next;

        let whole = Rect::new(0.0, 0.0, size[0], size[1]);
        if let Some(tint) = self.motions.tint {
            quads.push(Quad::plain(whole, tint.0));
        }
        if let Some(Vignette { color, .. }) = self.motions.vignette {
            quads.push(Quad {
                color,
                ..Quad::image(whole, Self::VIGNETTE)
            });
        }
        let mut filter = self.motions.filter;
        if let Some(change) = change {
            let part = change.at(since);
            quads = replace(quads, whole, &change, part);
            filter = self.through.toward(filter, part);
        }
        let filter = (filter != Filter::NONE).then_some((filter, quads.len()));
        let flash = self.motions.flash.filter(|_| !self.flash.over);
        let since = after(self.flash.since, now);
        if let Some(flash) = flash
            && flash.at(since) > 0.0
        {
            quads.push(Quad::plain(whole, faded(flash.color, flash.at(since))));
        }
        DrawList {
            size,
            quads,
            filter,
        }
    }

    /// Pictures that have to be on the graphics card before the list is drawn.
    pub fn new_parts(&mut self) -> Vec<ImagePart> {
        let many = !self.motions.particles.is_empty();
        let shapes = many && !self.shapes;
        self.shapes |= many;
        let shapes = shapes.then(|| specks::shapes(Self::SHAPES));
        shapes.into_iter().chain(self.new_vignette()).collect()
    }

    fn new_vignette(&mut self) -> Option<ImagePart> {
        let radius = self.motions.vignette?.radius;
        if self.round.replace(radius) == Some(radius) {
            return None;
        }
        let middle = (ROUND - 1) as f32 / 2.0;
        let (near, far) = (middle * radius, middle * std::f32::consts::SQRT_2);
        let pixel = |at: u32| {
            let [x, y] = [at % ROUND, at / ROUND].map(|place| place as f32 - middle);
            let out = ((x.hypot(y) - near) / (far - near)).clamp(0.0, 1.0);
            let dark = out * out * (3.0 - 2.0 * out);
            [(dark * 255.0).round() as u8; 4]
        };
        Some(ImagePart {
            image: Self::VIGNETTE,
            image_size: [ROUND; 2],
            at: [0; 2],
            size: [ROUND; 2],
            rgba: (0..ROUND * ROUND).flat_map(pixel).collect(),
        })
    }

    /// The graphics card has lost everything, the picture of the scene before as well.
    pub fn forget(&mut self) {
        self.round = None;
        self.shapes = false;
        self.changes = false;
    }
}

/// Whether some of it is in a picture of `size`.
fn seen(quad: &Quad, size: [f32; 2]) -> bool {
    let Rect { x, y, w, h } = quad.rect;
    let corners = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]];
    let corners = corners.map(|corner| quad.transform.apply(corner));
    [0, 1].into_iter().all(|axis| {
        corners.iter().any(|at| at[axis] > 0.0) && corners.iter().any(|at| at[axis] < size[axis])
    })
}

impl Actor {
    /// How far it has turned to its new manner.
    fn part(&self, now: Duration) -> f32 {
        match self.from != self.to && self.cast.turn > 0.0 {
            true => (after(self.turned, now) / self.cast.turn).min(1.0),
            false => 1.0,
        }
    }

    fn manner(&self, now: Duration) -> Manner {
        self.from.toward(&self.to, self.part(now))
    }

    /// How far its new expression has come.
    fn blended(&self, now: Duration) -> f32 {
        match !self.before.is_empty() && self.cast.blend > 0.0 {
            true => (after(self.changed, now) / self.cast.blend).min(1.0),
            false => 1.0,
        }
    }
}

/// What scripts can change in a sprite.
const SLIDES: [Part; 5] = [
    Part::Position,
    Part::Scale,
    Part::Rotation,
    Part::Opacity,
    Part::Tint,
];

fn value(sprite: &Sprite, part: Part) -> [f32; 3] {
    let [red, green, blue, solid] = sprite.color;
    match part {
        Part::Position => [sprite.position[0], sprite.position[1], 0.0],
        Part::Scale => [sprite.scale, 0.0, 0.0],
        Part::Rotation => [sprite.rotation, 0.0, 0.0],
        Part::Opacity => [solid, 0.0, 0.0],
        _ => [red, green, blue],
    }
}

fn faded(color: Color, part: f32) -> Color {
    [color[0], color[1], color[2], color[3] * part]
}

fn posed(sprite: &Sprite, pose: Pose) -> Sprite {
    Sprite {
        position: [0, 1].map(|axis| sprite.position[axis] + pose.shift[axis]),
        scale: sprite.scale * pose.scale,
        rotation: sprite.rotation + pose.rotation,
        color: faded(sprite.color, pose.opacity),
        ..sprite.clone()
    }
}

fn leave(gone: &Leaving, time: f32, draw: &mut impl FnMut(&Piece, &Camera, Option<(Change, f32)>)) {
    // It goes where it should, so it comes from there when time runs backwards.
    let back = match gone.change.direction {
        Direction::Left => Direction::Right,
        Direction::Right => Direction::Left,
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
    };
    let change = Change {
        direction: back,
        ..gone.change
    };
    let effect = Some((change, 1.0 - gone.change.at(time)));
    for piece in &gone.pieces {
        draw(piece, &gone.camera, effect);
    }
}

/// The part of a rectangle that is seen when an edge has moved so far across it.
fn wiped(rect: Rect, direction: Direction, part: f32) -> Rect {
    let (w, h) = (rect.w * part, rect.h * part);
    match direction {
        Direction::Left => Rect::new(rect.x + rect.w - w, rect.y, w, rect.h),
        Direction::Right => Rect::new(rect.x, rect.y, w, rect.h),
        Direction::Up => Rect::new(rect.x, rect.y + rect.h - h, rect.w, h),
        Direction::Down => Rect::new(rect.x, rect.y, rect.w, h),
    }
}

fn centered(rect: Rect, part: f32) -> Rect {
    let (w, h) = (rect.w * part, rect.h * part);
    Rect::new(
        rect.x + (rect.w - w) / 2.0,
        rect.y + (rect.h - h) / 2.0,
        w,
        h,
    )
}

/// An object that has come so far, from 0 to 1.
fn come(quad: Quad, size: [f32; 2], change: &Change, part: f32, quads: &mut Vec<Quad>) {
    match change.effect {
        Effect::Fade | Effect::Dissolve | Effect::Blocks => quads.push(Quad {
            color: faded(quad.color, part),
            ..quad
        }),
        Effect::Wipe => quads.push(Quad {
            rect: wiped(quad.rect, change.direction, part),
            uv: wiped(quad.uv, change.direction, part),
            ..quad
        }),
        Effect::Iris => {
            let rect = centered(quad.rect, part);
            quads.push(Quad {
                rect,
                uv: centered(quad.uv, part),
                radius: rect.w.min(rect.h) / 2.0 * (1.0 - part),
                ..quad
            });
        }
        Effect::Shrink => quads.push(Quad {
            rect: centered(quad.rect, part),
            ..quad
        }),
        Effect::Slide | Effect::Push | Effect::Uncover => {
            let Rect { x, y, w, h } = quad.rect;
            let corners = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]];
            let corners = corners.map(|corner| quad.transform.apply(corner));
            let least = |axis: usize| corners.iter().map(|at| at[axis]).fold(f32::MAX, f32::min);
            let most = |axis: usize| corners.iter().map(|at| at[axis]).fold(f32::MIN, f32::max);
            // From just outside of the picture.
            let [dx, dy] = match change.direction {
                Direction::Left => [size[0] - least(0), 0.0],
                Direction::Right => [-most(0), 0.0],
                Direction::Up => [0.0, size[1] - least(1)],
                Direction::Down => [0.0, -most(1)],
            };
            let away = 1.0 - part;
            quads.push(Quad {
                transform: quad
                    .transform
                    .then(Transform::translate(dx * away, dy * away)),
                ..quad
            });
        }
        Effect::Flash => {
            let light = Quad {
                color: faded(quad.color, (1.0 - part) * (1.0 - part)),
                blend: Blend::Add,
                ..quad.clone()
            };
            quads.extend([quad, light]);
        }
    }
}

/// The new picture in the place of the one before, so far from 0 to 1.
fn replace(mut new: Vec<Quad>, whole: Rect, change: &Change, part: f32) -> Vec<Quad> {
    let old = Quad::image(whole, Motion::BEFORE);
    let moved = |quad: Quad, [x, y]: [f32; 2]| {
        let clip = quad.clip.unwrap_or(whole);
        Quad {
            transform: quad.transform.then(Transform::translate(x, y)),
            clip: Some(Rect::new(clip.x + x, clip.y + y, clip.w, clip.h)),
            ..quad
        }
    };
    let [x, y] = change.direction.step();
    let away = |part: f32| [x * whole.w * part, y * whole.h * part];
    match change.effect {
        Effect::Fade | Effect::Flash => {
            // A flash is there at once and takes its time to go.
            let middle = if change.effect == Effect::Fade {
                0.5
            } else {
                BRIGHT
            };
            let solid = if part < middle {
                new = vec![old];
                part / middle
            } else {
                (1.0 - part) / (1.0 - middle)
            };
            new.push(Quad::plain(whole, faded(change.color, solid)));
        }
        Effect::Dissolve => new.push(Quad {
            color: [1.0, 1.0, 1.0, 1.0 - part],
            ..old
        }),
        Effect::Wipe => {
            // What the edge has not reached yet.
            let left = match change.direction {
                Direction::Left => Direction::Right,
                Direction::Right => Direction::Left,
                Direction::Up => Direction::Down,
                Direction::Down => Direction::Up,
            };
            new.push(Quad {
                clip: Some(wiped(whole, left, 1.0 - part)),
                ..old
            });
        }
        Effect::Iris => {
            // A ring so wide that only its hole is in the picture.
            let far = whole.w.hypot(whole.h);
            let (w, h) = (2.0 * far / whole.w, 2.0 * far / whole.h);
            new.push(Quad {
                rect: Rect::new(
                    whole.w / 2.0 - far,
                    whole.h / 2.0 - far,
                    2.0 * far,
                    2.0 * far,
                ),
                uv: Rect::new(0.5 - w / 2.0, 0.5 - h / 2.0, w, h),
                radius: far,
                ring: far - part * far / 2.0,
                ..old
            });
        }
        Effect::Slide | Effect::Push => {
            let come = away(part - 1.0);
            let ground = Quad::plain(whole, [0.0, 0.0, 0.0, 1.0]);
            let new = std::iter::once(ground).chain(new);
            let new = new.map(|quad| moved(quad, come));
            let old = match change.effect {
                Effect::Push => moved(old, away(part)),
                _ => old,
            };
            return std::iter::once(old).chain(new).collect();
        }
        Effect::Uncover => new.push(moved(old, away(part))),
        Effect::Shrink => new.push(Quad {
            rect: centered(whole, 1.0 - part),
            ..old
        }),
        Effect::Blocks => {
            let [across, down] = BLOCKS;
            let (w, h) = (1.0 / across as f32, 1.0 / down as f32);
            for block in 0..across * down {
                let (column, row) = (block % across, block / across);
                // The first engine let them go in this order.
                let mixed =
                    column.wrapping_mul(73_856_093) ^ row.wrapping_mul(19_349_663) ^ 83_492_791;
                if (mixed % 1000) as f32 / 1000.0 < part {
                    continue;
                }
                let (left, top) = (column as f32 * w, row as f32 * h);
                new.push(Quad {
                    rect: Rect::new(left * whole.w, top * whole.h, w * whole.w, h * whole.h),
                    uv: Rect::new(left, top, w, h),
                    ..old.clone()
                });
            }
        }
    }
    new
}

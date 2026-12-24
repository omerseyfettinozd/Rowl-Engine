//! What moves in the picture of a scene: how scenes and objects come and go, the camera, and the
//! animations of the author. The game itself only knows where everything comes to rest.

use std::collections::BTreeMap;
use std::time::Duration;

use rowl_anim::{Change, Direction, Effect, Motions, Pose, Repeat, Vignette};
use rowl_frame::{Blend, Color, DrawList, ImagePart, Quad, Rect, TextureId, Transform};
use rowl_render::{Camera, SceneView, Sprite};
use rowl_util::Id;

use crate::play::Play;

/// How many blocks a picture falls into, sideways and down.
const BLOCKS: [u32; 2] = [32, 18];
/// The part of the time in which a flash gets bright.
const BRIGHT: f32 = 0.2;
/// The picture of a vignette is so many pixels wide and high.
const ROUND: u32 = 256;

type Found = Option<(TextureId, [u32; 2])>;

/// An object that is there.
#[derive(Clone, Copy, Debug)]
struct Birth {
    /// `None` until it is seen for the first time.
    since: Option<Duration>,
    /// It was there all along, for all the player knows.
    old: bool,
}

/// An object that is not there any more, but still seen.
#[derive(Clone, Debug)]
struct Leaving {
    sprite: Sprite,
    /// Where the player looked when it was still there.
    camera: Camera,
    change: Change,
    since: Option<Duration>,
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
    /// Everything that happens once is over.
    done: bool,
    /// The scene takes the place of another.
    changes: bool,
    /// Where the player looked before, and since when that changes.
    from: Camera,
    looks: Option<Duration>,
    born: BTreeMap<Id, Birth>,
    leaving: Vec<Leaving>,
    /// When it was drawn last.
    last: Duration,
    /// The vignette whose picture was made last.
    pub(crate) round: Option<f32>,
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

    /// Takes over what the scene shows now. When it takes the place of another one, this gives the
    /// picture of that one: whoever draws has to keep it as [`BEFORE`](Self::BEFORE), or else to
    /// call [`finish`](Self::finish).
    pub fn refresh(&mut self, play: &Play, image: impl Fn(&str) -> Found) -> Option<DrawList> {
        let mut motions = play.motions().cloned().unwrap_or_default();
        if play.settings().reduced_motion {
            calm(&mut motions);
        }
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
            before
        });

        let camera = self.camera(self.last);
        let there = |view: &SceneView, id: Id| {
            let mut objects = view.sprites.iter().map(|sprite| sprite.object);
            objects.any(|object| object == Some(id))
        };
        if new {
            self.born.clear();
            (self.since, self.done) = (None, again);
            self.changes = before.is_some();
        }
        if again || self.changes && new {
            self.leaving.clear();
        } else {
            for sprite in &self.view.sprites {
                let Some(id) = sprite.object.filter(|id| new || !there(&view, *id)) else {
                    continue;
                };
                if let Some(change) = self.motions.exit.get(&id) {
                    self.leaving.push(Leaving {
                        sprite: sprite.clone(),
                        camera,
                        change: *change,
                        since: None,
                    });
                }
            }
        }
        self.leaving.sort_by_key(|gone| gone.sprite.layer);
        self.born.retain(|id, _| there(&view, *id));
        for id in view.sprites.iter().filter_map(|sprite| sprite.object) {
            let birth = Birth {
                since: None,
                old: again,
            };
            self.born.entry(id).or_insert(birth);
        }
        if again {
            self.from = view.camera;
        } else if new || view.camera != self.view.camera {
            (self.from, self.looks) = (camera, None);
            self.from.shift = [0.0; 2];
        }
        (self.view, self.motions) = (view, motions);
        before
    }

    /// Everything that happens once is over; what goes on without an end still does.
    pub fn finish(&mut self) {
        (self.done, self.changes) = (true, false);
        self.leaving.clear();
        self.from = self.view.camera;
        for birth in self.born.values_mut() {
            birth.old = true;
        }
    }

    /// Whether the scene before is still seen.
    pub fn changes(&self) -> bool {
        self.changes
    }

    /// Images of what is gone but still seen.
    pub fn images(&self) -> impl Iterator<Item = &str> {
        self.leaving.iter().map(|gone| gone.sprite.image.as_str())
    }

    /// Whether the picture will be another one soon.
    pub fn moves(&self) -> bool {
        let now = self.last;
        let time = after(self.since, now);
        let once = !self.done && {
            let shake = self.motions.camera.shake;
            shake.is_some_and(|shake| time < shake.duration)
                || self
                    .motions
                    .flash
                    .is_some_and(|flash| time < flash.duration)
        };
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
        self.changes || once || looks || !self.leaving.is_empty() || self.born.iter().any(object)
    }

    fn camera(&self, now: Duration) -> Camera {
        let (from, to) = (self.from, self.view.camera);
        let (moves, time) = (self.motions.camera, after(self.looks, now));
        let part = |duration: f32| match duration > 0.0 {
            true => moves.curve.at(time / duration),
            false => 1.0,
        };
        let (pan, zoom) = (part(moves.pan), part(moves.zoom));
        let mix = |from: f32, to: f32, part: f32| match part == 1.0 {
            true => to,
            false => from + (to - from) * part,
        };
        let shake = moves.shake.filter(|_| !self.done);
        Camera {
            position: [0, 1].map(|axis| mix(from.position[axis], to.position[axis], pan)),
            rotation: mix(from.rotation, to.rotation, pan),
            zoom: mix(from.zoom, to.zoom, zoom),
            shift: shake.map_or([0.0; 2], |shake| shake.at(after(self.since, now))),
        }
    }

    /// The picture of the scene where everything is at rest.
    pub fn still(&self, image: impl Fn(&str) -> Found) -> DrawList {
        let mut still = self.clone();
        still.finish();
        still.motions.animations.retain(|_, one| !one.is_endless());
        still.draw(self.last, image)
    }

    /// The picture of the scene. `image` finds an image and its size in pixels.
    pub fn draw(&mut self, now: Duration, image: impl Fn(&str) -> Found) -> DrawList {
        self.last = now;
        self.since.get_or_insert(now);
        self.looks.get_or_insert(now);
        for birth in self.born.values_mut() {
            birth.since.get_or_insert(now);
        }
        for gone in &mut self.leaving {
            gone.since.get_or_insert(now);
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
        let mut draw = |sprite: &Sprite, camera: &Camera, effect: Option<(Change, f32)>| {
            if let Some((texture, pixels)) = image(&sprite.image) {
                let quad = camera.quad(size, sprite, texture, pixels);
                match effect {
                    Some((change, part)) => come(quad, size, &change, part, &mut quads),
                    None => quads.push(quad),
                }
            }
        };
        let mut leaving = self.leaving.iter().peekable();
        for sprite in &self.view.sprites {
            while let Some(gone) = leaving.next_if(|gone| gone.sprite.layer <= sprite.layer) {
                leave(gone, time(gone), &mut draw);
            }
            let known = sprite.object.and_then(|id| Some((id, self.born.get(&id)?)));
            let Some((id, birth)) = known else {
                draw(sprite, &camera, None);
                continue;
            };
            let time = after(birth.since, now);
            let pose = self.motions.animations.get(&id).map(|animation| {
                match birth.old && !animation.is_endless() {
                    true => animation.rest(),
                    false => animation.at(time),
                }
            });
            let enter = self.motions.enter.get(&id);
            let enter = enter.filter(|change| !birth.old && time < change.duration);
            let effect = enter.map(|change| (*change, change.at(time)));
            match pose {
                Some(pose) => draw(&posed(sprite, pose), &camera, effect),
                None => draw(sprite, &camera, effect),
            }
        }
        for gone in leaving {
            leave(gone, time(gone), &mut draw);
        }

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
        if let Some(change) = change {
            quads = replace(quads, whole, &change, change.at(since));
        }
        let flash = self.motions.flash.filter(|_| !self.done);
        if let Some(flash) = flash
            && flash.at(since) > 0.0
        {
            quads.push(Quad::plain(whole, faded(flash.color, flash.at(since))));
        }
        DrawList { size, quads }
    }

    /// Pictures that have to be on the graphics card before the list is drawn.
    pub fn new_parts(&mut self) -> Option<ImagePart> {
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
        self.changes = false;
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

fn leave(
    gone: &Leaving,
    time: f32,
    draw: &mut impl FnMut(&Sprite, &Camera, Option<(Change, f32)>),
) {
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
    draw(&gone.sprite, &gone.camera, effect);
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

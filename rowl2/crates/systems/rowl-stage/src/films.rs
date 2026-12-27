//! The pictures of a game on the graphics card, with the videos among them, which change while they
//! are shown.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use rowl_anim::Video;
use rowl_audio::{Channel, Sound};
use rowl_frame::{ImagePart, TextureId};
use rowl_render::{Gpu, Images, Painter};
use rowl_util::Id;
use rowl_video::{Film, Reel, is_video};

use crate::motion::Found;

/// The first number of the pictures of videos.
const FILMS: u64 = 7 << 32;
/// So many videos that are not shown stay ready.
const READY: usize = 3;
/// How long the game stands still for the first picture of a video.
const FIRST: Duration = Duration::from_millis(400);
/// Sound and picture may be so many seconds apart before the sound begins anew.
const APART: f64 = 0.12;

/// A video that is seen now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Showing {
    pub image: String,
    pub object: Id,
    /// Seconds since it began. Without an end it stays at its last picture.
    pub time: f64,
    /// Nothing moves for this player; only its first picture is shown.
    pub held: bool,
    pub video: Video,
}

struct Known {
    /// `None` for one that cannot be shown; it is not tried again and again.
    reel: Option<Reel>,
    texture: TextureId,
    /// There is a picture of it.
    there: bool,
    /// It was shown the last time.
    shown: bool,
    /// Grows with the last time that somebody wanted it.
    wanted: u64,
}

/// What came of [`Pictures::play`].
#[derive(Debug, Default)]
pub(crate) struct Played {
    /// Something looks different.
    pub changed: bool,
    /// When to look again.
    pub wait: Option<Duration>,
    /// What cannot be shown, by name.
    pub failed: Vec<(String, String)>,
}

/// Every picture that a game shows.
pub(crate) struct Pictures {
    images: Images,
    films: BTreeMap<String, Known>,
    next: u64,
    time: u64,
    language: String,
}

impl Pictures {
    /// Keeps up to `budget` bytes of images that are not shown.
    pub fn new(budget: u64) -> Self {
        Self {
            images: Images::new(budget),
            films: BTreeMap::new(),
            next: FILMS,
            time: 0,
            language: String::new(),
        }
    }

    /// The number and size of a picture that is there.
    pub fn get(&self, name: &str) -> Found {
        let Some(film) = self.films.get(name) else {
            return self.images.get(name);
        };
        let reel = film.reel.as_ref().filter(|_| film.there)?;
        Some((film.texture, reel.film().size))
    }

    /// Whether a picture was asked for before, even if it cannot be read.
    pub fn knows(&self, name: &str) -> bool {
        self.films.contains_key(name) || self.images.knows(name)
    }

    /// See [`Images::prepare`]. Videos are opened, but not begun.
    pub fn prepare<'a>(
        &mut self,
        gpu: &Gpu,
        painter: &mut Painter,
        shown: impl IntoIterator<Item = &'a str>,
        read: impl Fn(&str) -> Result<Vec<u8>, String> + Sync,
    ) -> Vec<(String, String)> {
        let (films, images): (BTreeSet<_>, Vec<_>) = {
            let (films, images): (Vec<_>, Vec<_>) =
                shown.into_iter().partition(|name| is_video(name));
            (films.into_iter().collect(), images)
        };
        let mut failed = Vec::new();
        for name in films {
            self.time += 1;
            if let Some(known) = self.films.get_mut(name) {
                known.wanted = self.time;
                continue;
            }
            let reel = read(name).and_then(|file| Film::open(&file));
            let reel = reel.and_then(|film| Reel::new(film, true, 0.0));
            let reel = reel.map_err(|error| failed.push((name.to_owned(), error)));
            let known = Known {
                reel: reel.ok(),
                texture: TextureId(self.next),
                there: false,
                shown: false,
                wanted: self.time,
            };
            self.next += 1;
            self.films.insert(name.to_owned(), known);
        }
        failed.extend(self.images.prepare(gpu, painter, images, read));
        failed
    }

    /// Goes on with the videos that are seen, and lets go of others. With `still` each shows the
    /// picture that tells best what it is. The first picture of a video is waited for, and with
    /// `patience` every one.
    pub fn play(
        &mut self,
        gpu: &Gpu,
        painter: &mut Painter,
        showing: &[Showing],
        still: bool,
        patience: Option<Duration>,
    ) -> Played {
        let mut played = Played::default();
        let mut waits: Vec<f64> = Vec::new();
        for known in self.films.values_mut() {
            known.shown = false;
        }
        for one in showing {
            // The same video runs in step wherever it is seen.
            let known = self.films.get_mut(&one.image);
            let Some(known) = known.filter(|known| !known.shown) else {
                continue;
            };
            known.shown = true;
            let Some(reel) = &mut known.reel else {
                continue;
            };
            reel.set_again(one.video.looped);
            let seconds = reel.film().seconds;
            let time = match () {
                () if one.held => 0.0,
                () if !still => one.time,
                () if one.video.looped => 0.0,
                // It often begins and ends in the dark.
                () if one.video.goes_on => seconds / 2.0,
                () => seconds,
            };
            let first = if known.there { Duration::ZERO } else { FIRST };
            if let Some(frame) = reel.show(time, patience.unwrap_or(first)) {
                let part = ImagePart {
                    image: known.texture,
                    image_size: frame.size,
                    at: [0; 2],
                    size: frame.size,
                    rgba: std::mem::take(&mut frame.rgba),
                };
                match painter.set_part(gpu, &part) {
                    Ok(()) => (known.there, played.changed) = (true, true),
                    Err(error) => played.failed.push((one.image.clone(), error.to_string())),
                }
                // Its memory is used again.
                frame.rgba = part.rgba;
            }
            if !one.held && !still {
                waits.extend(reel.next());
                let left = seconds - time;
                waits.extend((!one.video.looped && left > 0.0).then_some(left));
            }
            if let Some(why) = reel.problem() {
                played.failed.push((one.image.clone(), why));
                if !known.there {
                    known.reel = None;
                }
            }
        }
        let wait = waits.into_iter().reduce(f64::min);
        let wait = wait.and_then(|wait| Duration::try_from_secs_f64(wait).ok());
        // A little later, so that it has surely come by then.
        played.wait = wait.map(|wait| wait + Duration::from_millis(1));
        self.make_room(painter);
        played
    }

    fn make_room(&mut self, painter: &mut Painter) {
        let ready = |known: &&Known| !known.shown;
        while self.films.values().filter(ready).count() > READY {
            let old = self.films.iter().filter(|(_, known)| !known.shown);
            let old = old.min_by_key(|(_, known)| known.wanted);
            let Some(old) = old.map(|(name, _)| name.clone()) else {
                break;
            };
            if let Some(known) = self.films.remove(&old) {
                painter.remove_image(known.texture);
            }
        }
    }

    /// Whether a video came to its end. One that cannot be shown has none that is worth waiting for.
    pub fn is_over(&self, one: &Showing) -> bool {
        let known = self.films.get(&one.image);
        let reel = known.and_then(|known| known.reel.as_ref());
        reel.is_none_or(|reel| !one.video.looped && one.time >= reel.film().seconds)
    }

    /// The videos that are heard, with where they are and whether they begin again.
    pub fn heard<'a>(
        &'a self,
        showing: &'a [Showing],
    ) -> impl Iterator<Item = (&'a Showing, f64)> + 'a {
        showing.iter().filter_map(|one| {
            let known = self.films.get(&one.image)?;
            let film = known.reel.as_ref().filter(|_| known.there)?.film();
            let heard = film.sound && one.video.gain > 0.0 && !self.is_over(one);
            let time = match one.video.looped {
                true => one.time.rem_euclid(film.seconds),
                false => one.time,
            };
            heard.then_some((one, time))
        })
    }

    /// Pictures can be others in another language.
    pub fn speak(&mut self, painter: &mut Painter, language: &str) {
        self.images.speak(painter, language);
        if self.language != language {
            language.clone_into(&mut self.language);
            self.drop_films(painter);
        }
    }

    /// Forgets everything, as when files changed or the graphics card was lost.
    pub fn clear(&mut self, painter: &mut Painter) {
        self.images.clear(painter);
        self.drop_films(painter);
    }

    fn drop_films(&mut self, painter: &mut Painter) {
        for known in std::mem::take(&mut self.films).into_values() {
            painter.remove_image(known.texture);
        }
    }
}

/// The sounds of the videos that are heard now.
#[derive(Debug, Default)]
pub(crate) struct Tracks(BTreeMap<String, Track>);

#[derive(Clone, Copy, Debug)]
struct Track {
    slot: u32,
    /// When its beginning was heard, or would have been, by the clock of the window.
    begun: f64,
    gain: f32,
}

impl Tracks {
    /// Keeps the sounds together with their pictures. `order` lets one be heard in a slot instead of
    /// any other, or none.
    pub fn follow<'a>(
        &mut self,
        now: Duration,
        heard: impl Iterator<Item = (&'a Showing, f64)>,
        mut order: impl FnMut(u32, Option<Sound>),
    ) {
        let now = now.as_secs_f64();
        let mut old = std::mem::take(&mut self.0);
        for (one, time) in heard {
            if self.0.contains_key(&one.image) {
                continue;
            }
            let begun = now - time;
            let was = old.remove(&one.image);
            let gain = one.video.gain;
            let goes = |was: &Track| (was.begun - begun).abs() <= APART && was.gain == gain;
            let track = was.filter(goes).unwrap_or_else(|| {
                let used = |slot: &u32| {
                    let mut all = self.0.values().chain(old.values());
                    all.any(|other| other.slot == *slot)
                };
                let free = || (0..).find(|slot| !used(slot)).unwrap_or(0);
                let slot = was.map_or_else(free, |was| was.slot);
                let sound = Sound {
                    asset: one.image.clone(),
                    channel: Channel::Sound,
                    gain,
                    pitch: 1.0,
                    delay: 0.0,
                    from: time,
                    speaks: false,
                    slot: None,
                };
                order(slot, Some(sound));
                Track { slot, begun, gain }
            });
            self.0.insert(one.image.clone(), track);
        }
        for gone in old.into_values() {
            order(gone.slot, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_stay_with_their_pictures() {
        let mut tracks = Tracks::default();
        let one = |image: &str, gain| Showing {
            image: image.to_owned(),
            object: Id::new_v7(),
            time: 0.0,
            held: false,
            video: Video {
                gain,
                ..Video::default()
            },
        };
        let [rain, sea, loud] =
            [("rain", 0.5), ("sea", 1.0), ("rain", 1.0)].map(|(image, gain)| one(image, gain));
        let mut follow = |now: f64, heard: &[(&Showing, f64)]| {
            let mut orders = Vec::new();
            let now = Duration::from_secs_f64(now);
            tracks.follow(now, heard.iter().copied(), |slot, sound| {
                orders.push((
                    slot,
                    sound.map(|sound| (sound.asset, sound.from, sound.gain)),
                ));
            });
            orders
        };
        let begins =
            |slot, one: &Showing, from| (slot, Some((one.image.clone(), from, one.video.gain)));
        assert_eq!(follow(5.0, &[(&rain, 0.0)]), [begins(0, &rain, 0.0)]);
        assert_eq!(follow(6.0, &[(&rain, 1.0)]), []);
        // Another one beside it, and one that is seen twice is heard once.
        let both = [(&rain, 2.0), (&sea, 0.0), (&rain, 2.0)];
        assert_eq!(follow(7.0, &both), [begins(1, &sea, 0.0)]);
        // The picture was late, began again, or is louder now.
        assert_eq!(
            follow(8.0, &[(&rain, 2.5), (&sea, 1.0)]),
            [begins(0, &rain, 2.5)]
        );
        assert_eq!(
            follow(9.0, &[(&rain, 0.1), (&sea, 2.0)]),
            [begins(0, &rain, 0.1)]
        );
        assert_eq!(
            follow(10.0, &[(&loud, 1.1), (&sea, 3.0)]),
            [begins(0, &loud, 1.1)]
        );
        assert_eq!(follow(11.0, &[(&sea, 4.0)]), [(0, None)]);
        assert_eq!(follow(12.0, &[]), [(1, None)]);
    }
}

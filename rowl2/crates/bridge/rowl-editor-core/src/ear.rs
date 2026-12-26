//! Lets the author hear files and scenes, and see how loud they are. It has nothing to do with the
//! rest of the editor, so nobody waits for a picture before a sound begins, or the other way round.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use rowl_audio::{
    Audio, Change, Channel, Duck, Filter, Level, Levels, Music, Order, Playhead, Read, Speaker,
    wave,
};
use rowl_game::Files;
use rowl_util::Id;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::error::EditError;

/// Seconds within which something ends that somebody stops.
const SOFT: f32 = 0.05;

/// Everything that can be done with the ear, as JSON: `{"hear": "file", "asset": "…"}`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "hear", rename_all = "snake_case", deny_unknown_fields)]
pub enum Hear {
    /// Plays a file as it is, whatever the volumes of the game are. A scene that plays ends.
    File {
        asset: String,
        /// Seconds from its beginning.
        #[serde(default)]
        from: f64,
        #[serde(default = "full")]
        gain: f32,
        #[serde(default, rename = "loop")]
        looped: bool,
        #[serde(default)]
        filter: String,
    },
    /// The file that plays sounds different from now on.
    Change {
        #[serde(default = "full")]
        gain: f32,
        #[serde(default, rename = "loop")]
        looped: bool,
        #[serde(default)]
        filter: String,
    },
    /// Plays what is heard when a scene begins, as loud as in the game. The answer has the number of
    /// `sounds` that it is.
    Scene { scene: Id },
    /// Ends all of it, and whatever is played from now on takes its time but nobody hears it.
    Mute,
    /// Ends all of it.
    Stop,
    /// How loud a channel of the scene is, or all of it without one.
    Volume { channel: Option<String>, value: f32 },
    /// How the music of the scene gives way while somebody speaks.
    Duck { to: f32, down: f32, up: f32 },
    /// What plays, where it is, and how loud it was since this was asked the last time.
    Now,
    /// How long and how loud a file is, and its highest samples in at most so many `parts`.
    Wave { asset: String, parts: usize },
}

fn full() -> f32 {
    1.0
}

type Open = Box<dyn Fn(Read, bool) -> Box<dyn Speaker> + Send + Sync>;

/// One for files and one for scenes; what is set for one of them does not change the other.
#[derive(Default)]
struct Speakers {
    file: Option<Box<dyn Speaker>>,
    scene: Option<Box<dyn Speaker>>,
    /// Nobody is to hear anything.
    muted: bool,
}

/// See [`Hear`].
pub struct Ear {
    files: Files,
    open: Open,
    speakers: Mutex<Speakers>,
}

impl fmt::Debug for Ear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ear").finish_non_exhaustive()
    }
}

fn filter(name: &str) -> Result<Filter, EditError> {
    Filter::parse(name).ok_or_else(|| EditError::Invalid(format!("there is no filter {name:?}")))
}

fn level(level: Level) -> Json {
    json!({"peak": level.peak, "mean": level.mean})
}

fn levels(levels: Levels) -> Json {
    let mut all = json!({"all": level(levels.all)});
    for (channel, one) in Channel::ALL.into_iter().zip(levels.channels) {
        all[channel.name()] = level(one);
    }
    all
}

impl Ear {
    /// Hears the files of a project through the speakers of this device.
    pub fn new(files: Files) -> Self {
        Self::with(
            files,
            Box::new(|read, muted| match muted {
                true => Box::new(Audio::pretend(read)),
                false => Box::new(Audio::open(read)),
            }),
        )
    }

    /// With other speakers; those that are opened for `true` make no noise.
    pub fn with(files: Files, open: Open) -> Self {
        Self {
            files,
            open,
            speakers: Mutex::default(),
        }
    }

    fn read(&self) -> Read {
        let files = self.files.clone();
        Box::new(move |name| files.open_asset(name).map_err(|error| error.to_string()))
    }

    /// Does what is wanted. `sounds` tells what is heard when a scene begins.
    pub fn hear(
        &self,
        wanted: Hear,
        sounds: impl FnOnce(Id) -> Result<Vec<Order>, EditError>,
    ) -> Result<Json, EditError> {
        // These take a while, and what plays goes on.
        let wanted = match wanted {
            Hear::Wave { asset, parts } => return self.wave(&asset, parts),
            Hear::Scene { scene } => return Ok(self.play(sounds(scene)?)),
            wanted => wanted,
        };
        let mut speakers = self.speakers.lock().unwrap_or_else(PoisonError::into_inner);
        let Speakers { file, scene, muted } = &mut *speakers;
        match wanted {
            Hear::File {
                asset,
                from,
                gain,
                looped,
                filter: name,
            } => {
                let filter = filter(&name)?;
                silence(scene);
                let file = file.get_or_insert_with(|| (self.open)(self.read(), *muted));
                let music = Music {
                    asset,
                    from,
                    gain,
                    looped,
                    filter,
                };
                file.order(Order::Music(Some(music), Change::Cross(SOFT)));
            }
            Hear::Change {
                gain,
                looped,
                filter: name,
            } => {
                let filter = filter(&name)?;
                if let Some(file) = file {
                    file.order(Order::MusicSound {
                        gain,
                        filter,
                        looped,
                    });
                }
            }
            Hear::Mute => {
                *speakers = Speakers {
                    muted: true,
                    ..Speakers::default()
                }
            }
            Hear::Stop => {
                silence(file);
                silence(scene);
            }
            Hear::Volume { channel, value } => {
                let channel = channel
                    .map(|name| {
                        let bad = || EditError::Invalid(format!("there is no channel {name:?}"));
                        Channel::parse(&name).ok_or_else(bad)
                    })
                    .transpose()?;
                if let Some(scene) = scene {
                    scene.order(Order::Volume(channel, value));
                }
            }
            Hear::Duck { to, down, up } => {
                if let Some(scene) = scene {
                    scene.order(Order::Duck(Duck { to, down, up }));
                }
            }
            Hear::Now => {
                let of = |speaker: &Option<Box<dyn Speaker>>| {
                    let speaker = speaker.as_ref()?;
                    let head = speaker.playhead().map(
                        |Playhead {
                             asset,
                             seconds,
                             over,
                         }| {
                            json!({"asset": asset, "seconds": seconds, "over": over})
                        },
                    );
                    Some(json!({"music": head, "levels": speaker.levels().map(levels)}))
                };
                let any = file.as_ref().or(scene.as_ref());
                let name = any
                    .and_then(|speaker| speaker.speakers())
                    .map(|about| json!({"name": about.name, "late": about.is_late()}));
                let silent = any.is_some_and(|speaker| speaker.silent());
                return Ok(
                    json!({"file": of(file), "scene": of(scene), "speakers": name,
                    "silent": silent}),
                );
            }
            Hear::Wave { .. } | Hear::Scene { .. } => {}
        }
        Ok(Json::Null)
    }

    fn play(&self, sounds: Vec<Order>) -> Json {
        let mut speakers = self.speakers.lock().unwrap_or_else(PoisonError::into_inner);
        let Speakers { file, scene, muted } = &mut *speakers;
        silence(file);
        silence(scene);
        let count = sounds.iter().filter(|order| {
            matches!(
                order,
                Order::Music(Some(_), _) | Order::Bed(_, Some(_), _) | Order::Play(_)
            )
        });
        let count = count.count();
        let scene = scene.get_or_insert_with(|| (self.open)(self.read(), *muted));
        // The scene before may have been in another state of the project.
        let channels = Channel::ALL.into_iter().map(Some).chain([None]);
        // Those that the project sets do not become loud in between.
        let set = |channel| {
            let mut orders = sounds.iter();
            orders.any(|order| matches!(order, Order::Volume(of, _) if *of == channel))
        };
        for channel in channels.filter(|channel| !set(*channel)) {
            scene.order(Order::Volume(channel, 1.0));
        }
        scene.order(Order::Duck(Duck::default()));
        for order in sounds {
            scene.order(order);
        }
        json!({"sounds": count})
    }

    fn wave(&self, asset: &str, parts: usize) -> Result<Json, EditError> {
        let file = (self.read())(asset).map_err(EditError::NotFound)?;
        let wave = wave(file, parts).map_err(EditError::Invalid)?;
        Ok(
            json!({"seconds": wave.seconds, "peak": wave.peak, "mean": wave.mean,
            "parts": wave.parts}),
        )
    }
}

/// Ends whatever plays there.
fn silence(speaker: &mut Option<Box<dyn Speaker>>) {
    let Some(speaker) = speaker else {
        return;
    };
    speaker.order(Order::DropWaiting);
    speaker.order(Order::Music(None, Change::Cross(SOFT)));
    for channel in Channel::ALL {
        if channel != Channel::Music {
            speaker.order(Order::Stop(channel, SOFT));
        }
    }
}

/// Notes what somebody orders.
#[derive(Clone, Debug, Default)]
pub(crate) struct Notes(Arc<Mutex<Vec<Order>>>);

impl Notes {
    pub(crate) fn take(&self) -> Vec<Order> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Speaker for Notes {
    fn order(&mut self, order: Order) {
        let mut orders = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        orders.push(order);
    }

    fn playhead(&self) -> Option<Playhead> {
        None
    }
}

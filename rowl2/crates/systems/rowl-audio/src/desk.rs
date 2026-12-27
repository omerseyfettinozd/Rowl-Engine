//! Between the game and the mixer: reads files, unpacks them bit by bit, and does what is ordered.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rowl_platform::RandomRead;
use rtrb::{Consumer, Producer, RingBuffer};

use crate::decode::{Decoder, File};
use crate::mixer::{Command, Feed, Mixer, Numbers, Ramp, SOFT, Tone, VOICES, Voice};
use crate::order::{Bed, Change, Channel, Duck, Filter, Music, Order, Sound};

/// Seconds that are unpacked ahead: for music, and for sounds.
const AHEAD: [f32; 2] = [0.5, 0.25];
/// Seconds that have to be there before something begins; the rest comes right after.
const FIRST: f32 = 0.04;
/// How often more is unpacked.
const REFILL: Duration = Duration::from_millis(50);
/// How often it is seen whether the last sounds are over.
const WATCH: Duration = Duration::from_millis(200);
/// Files of sounds that were just heard stay in memory up to so many bytes.
const KEPT: u64 = 4 << 20;
/// Frames that a file must have to be played again and again. Less is a buzz at best, and opening
/// it all the time would take longer than hearing it.
const SHORTEST: u64 = 480;
/// The slowest and the fastest a sound can be played.
const PITCH: [f32; 2] = [0.1, 8.0];

/// Opens a file of the game by the name that the scenes use.
pub type Read = Box<dyn Fn(&str) -> Result<Box<dyn RandomRead>, String> + Send>;

/// Where the music is.
#[derive(Clone, Debug, PartialEq)]
pub struct Playhead {
    /// Its file, as in [`Music::asset`].
    pub asset: String,
    /// Seconds from its beginning.
    pub seconds: f64,
    /// It came to its end.
    pub over: bool,
}

/// The way from the frames that were heard to the time in the file.
#[derive(Debug)]
pub(crate) struct Place {
    asset: String,
    feed: Arc<Feed>,
    rate: f64,
    over: bool,
    /// The time in the file from a frame on. One is kept that has passed.
    marks: VecDeque<(u64, f64)>,
}

impl Place {
    fn seconds(&mut self) -> f64 {
        let played = self.feed.played.load(Ordering::Relaxed);
        while self.marks.get(1).is_some_and(|(frame, _)| *frame <= played) {
            self.marks.pop_front();
        }
        let (frame, seconds) = self.marks.front().copied().unwrap_or_default();
        seconds + played.saturating_sub(frame) as f64 / self.rate
    }
}

pub(crate) type Shared = Arc<Mutex<Option<Place>>>;

/// How many sounds that speak were ordered and are not over yet.
pub(crate) type Speeches = Arc<AtomicUsize>;

/// One of them. It counts until it is dropped.
struct Speech(Speeches);

impl Drop for Speech {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub(crate) fn playhead(shared: &Shared) -> Option<Playhead> {
    let mut place = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let place = place.as_mut()?;
    Some(Playhead {
        asset: place.asset.clone(),
        seconds: place.seconds(),
        over: place.over,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Left {
    /// More of the file.
    File,
    /// Only what was unpacked already.
    Rest,
    Nothing,
}

/// A sound that is being unpacked.
struct Stream {
    id: u32,
    channel: Channel,
    slot: Option<u32>,
    waits: bool,
    looped: bool,
    decoder: Decoder,
    ring: Producer<f32>,
    feed: Arc<Feed>,
    /// Unpacked, but there was no room yet; the first `taken` samples are in the ring.
    sound: Vec<f32>,
    taken: usize,
    /// Frames put into the ring so far.
    given: u64,
    /// How many it were when the file began the last time.
    begun: u64,
    left: Left,
    _speech: Option<Speech>,
}

impl Stream {
    /// Puts sound into the ring until there are so many samples in it. `again` is told the frame
    /// at which the file begins once more.
    fn fill(&mut self, wanted: usize, mut again: impl FnMut(u64)) {
        while self.left != Left::Nothing {
            let inside = self.ring.buffer().capacity() - self.ring.slots();
            let room = wanted.saturating_sub(inside);
            let count = room.min(self.sound.len() - self.taken);
            if count > 0 {
                let part = self.sound[self.taken..self.taken + count].iter().copied();
                if let Ok(chunk) = self.ring.write_chunk_uninit(count) {
                    chunk.fill_from_iter(part);
                }
                self.taken += count;
                self.given += count as u64 / 2;
                continue;
            }
            if room == 0 {
                return;
            }
            self.sound.clear();
            self.taken = 0;
            if self.left == Left::Rest {
                self.left = Left::Nothing;
                self.feed.ended.store(true, Ordering::Release);
            } else if !self.decoder.next(&mut self.sound) {
                let long = self.given - self.begun >= SHORTEST;
                if self.looped && long && self.decoder.again() {
                    self.begun = self.given;
                    again(self.given);
                } else {
                    self.decoder.finish(&mut self.sound);
                    self.left = Left::Rest;
                }
            }
        }
    }
}

/// The way to a mixer.
struct Line {
    rate: u32,
    commands: Producer<Command>,
    over: Consumer<Box<Voice>>,
}

/// How a voice begins.
struct Entry {
    wait: f32,
    /// Seconds until it is all there.
    fade: f32,
    equal: bool,
}

pub(crate) struct Desk {
    read: Read,
    line: Option<Line>,
    /// Commands that found no room.
    pending: VecDeque<Command>,
    streams: Vec<Stream>,
    last_id: u32,
    /// The music that should play, and its voice.
    music: Option<(u32, Music)>,
    /// The same for every bed of ambience.
    beds: BTreeMap<String, (u32, Bed)>,
    place: Shared,
    speeches: Speeches,
    volumes: Vec<(Option<Channel>, f32)>,
    duck: Duck,
    files: VecDeque<(String, File)>,
}

impl Desk {
    pub(crate) fn new(read: Read, place: Shared, speeches: Speeches) -> Self {
        Self {
            read,
            line: None,
            pending: VecDeque::new(),
            streams: Vec::new(),
            last_id: 0,
            music: None,
            beds: BTreeMap::new(),
            place,
            speeches,
            volumes: Vec::new(),
            duck: Duck::default(),
            files: VecDeque::new(),
        }
    }

    /// A mixer for speakers with this rate. The music goes on in it, all other sounds are gone.
    pub(crate) fn connect(&mut self, rate: u32, numbers: Arc<Numbers>) -> Mixer {
        self.disconnect();
        let (commands, orders) = RingBuffer::new(256);
        let (gone, over) = RingBuffer::new(VOICES * 2);
        self.line = Some(Line {
            rate,
            commands,
            over,
        });
        for (of, to) in self.volumes.clone() {
            self.send(Command::Volume { of, to });
        }
        self.send(Command::Duck(self.duck));
        if let Some((_, music)) = self.music.take() {
            self.begin(music, Change::Cut);
        }
        for (name, (_, bed)) in std::mem::take(&mut self.beds) {
            self.lay(name, bed, 0.0);
        }
        Mixer::new(orders, gone, numbers, rate)
    }

    /// The speakers are gone.
    pub(crate) fn disconnect(&mut self) {
        if let (Some((_, music)), Some(head)) = (&mut self.music, playhead(&self.place)) {
            music.from = head.seconds;
        }
        self.line = None;
        self.pending.clear();
        self.streams.clear();
    }

    /// Whether the mixer still has to be told something.
    pub(crate) fn has_news(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(crate) fn order(&mut self, order: Order) {
        match order {
            Order::Music(music, change) => {
                if let Some(music) = music {
                    self.begin(music, change);
                } else {
                    self.end_music(change);
                }
            }
            Order::MusicSound {
                gain,
                filter,
                looped,
            } => {
                if let Some((id, music)) = &mut self.music {
                    let id = *id;
                    (music.gain, music.filter, music.looped) = (gain, filter, looped);
                    let mut streams = self.streams.iter_mut();
                    if let Some(stream) = streams.find(|stream| stream.id == id) {
                        stream.looped = looped;
                    }
                    self.send(Command::Gain {
                        id,
                        to: level(gain),
                    });
                    self.send(Command::Tone { id, filter });
                }
            }
            Order::Bed(name, bed, seconds) => {
                self.clear_bed(&name, seconds);
                if let Some(bed) = bed {
                    self.lay(name, bed, seconds);
                }
            }
            Order::BedSound(name, sound) => {
                if let Some((id, bed)) = self.beds.get_mut(&name) {
                    let id = *id;
                    (bed.gain, bed.filter) = (sound.gain, sound.filter);
                    self.send(Command::Gain {
                        id,
                        to: level(sound.gain),
                    });
                    let filter = sound.filter;
                    self.send(Command::Tone { id, filter });
                }
            }
            Order::Play(sound) => self.play(&sound),
            Order::Stop(channel, seconds) => {
                if channel == Channel::Music {
                    self.end_music(Change::Cross(seconds));
                }
                if channel == Channel::Ambience {
                    self.beds.clear();
                }
                // What fades out already has its own time.
                self.leave(seconds, false, |stream| {
                    stream.channel == channel && channel != Channel::Music
                });
            }
            Order::Hush(channel, slot) => self.hush(channel, slot),
            Order::DropWaiting => self.leave(0.0, false, |stream| {
                stream.waits && stream.feed.played.load(Ordering::Relaxed) == 0
            }),
            Order::Volume(of, to) => {
                let to = level(to);
                self.volumes.retain(|(known, _)| *known != of);
                self.volumes.push((of, to));
                self.send(Command::Volume { of, to });
            }
            Order::Duck(duck) => {
                let usual = Duck::default();
                let time = |seconds: f32, usual| match seconds.is_finite() {
                    true => seconds.clamp(0.0, 10.0),
                    false => usual,
                };
                let duck = Duck {
                    to: level(duck.to),
                    down: time(duck.down, usual.down),
                    up: time(duck.up, usual.up),
                };
                self.duck = duck;
                self.send(Command::Duck(duck));
            }
            // It concerns the speakers only.
            Order::Suspend(_) => {}
        }
    }

    /// Unpacks more and clears up. Tells when to come again; `None` when nothing plays.
    pub(crate) fn work(&mut self) -> Option<Duration> {
        self.flush();
        while let Some(voice) = self.line.as_mut().and_then(|line| line.over.pop().ok()) {
            self.streams.retain(|stream| stream.id != voice.id);
            self.beds.retain(|_, (id, _)| *id != voice.id);
            if self.music.as_ref().is_some_and(|(id, _)| *id == voice.id) {
                self.music = None;
                let mut place = self.place.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(place) = &mut *place {
                    place.over = true;
                }
            }
        }
        for stream in &mut self.streams {
            let is_music = self.music.as_ref().is_some_and(|(id, _)| *id == stream.id);
            let place = is_music.then_some(&self.place);
            stream.fill(stream.ring.buffer().capacity(), |frame| mark(place, frame));
        }
        let more = self
            .streams
            .iter()
            .any(|stream| stream.left != Left::Nothing);
        (!self.streams.is_empty()).then_some(if more { REFILL } else { WATCH })
    }

    fn send(&mut self, command: Command) {
        self.pending.push_back(command);
        self.flush();
    }

    fn flush(&mut self) {
        let Some(line) = &mut self.line else {
            return self.pending.clear();
        };
        while line.commands.slots() > 0
            && let Some(command) = self.pending.pop_front()
        {
            let _ = line.commands.push(command);
        }
    }

    fn leave(&mut self, seconds: f32, equal: bool, which: impl Fn(&Stream) -> bool) {
        let Some(rate) = self.line.as_ref().map(|line| line.rate) else {
            return;
        };
        let frames = frames(seconds.max(SOFT), rate) as u32;
        let leaving = self.streams.iter().filter(|stream| which(stream));
        for id in leaving.map(|stream| stream.id).collect::<Vec<_>>() {
            self.send(Command::Leave { id, frames, equal });
        }
    }

    fn clear_bed(&mut self, name: &str, seconds: f32) {
        if let Some((id, _)) = self.beds.remove(name) {
            self.leave(seconds, true, |stream| stream.id == id);
        }
    }

    /// Lets a bed be heard, within so many seconds.
    fn lay(&mut self, name: String, bed: Bed, seconds: f32) {
        let sound = Sound {
            asset: bed.asset.clone(),
            channel: Channel::Ambience,
            gain: bed.gain,
            pitch: 1.0,
            delay: 0.0,
            from: 0.0,
            speaks: false,
            slot: None,
        };
        let entry = Entry {
            wait: 0.0,
            fade: seconds,
            equal: true,
        };
        let id = self.start(&sound, Some(bed.filter), &entry);
        if id.is_some() || self.line.is_none() {
            self.beds.insert(name, (id.unwrap_or_default(), bed));
        }
    }

    fn end_music(&mut self, change: Change) {
        let mut place = self.place.lock().unwrap_or_else(PoisonError::into_inner);
        *place = None;
        drop(place);
        let Some((id, _)) = self.music.take() else {
            return;
        };
        let (seconds, equal) = match change {
            Change::Cut => (SOFT, false),
            Change::Fade(seconds) => (seconds / 2.0, false),
            Change::Cross(seconds) => (seconds, true),
        };
        self.leave(seconds, equal, |stream| stream.id == id);
    }

    fn begin(&mut self, music: Music, change: Change) {
        let first = self.music.is_none();
        self.end_music(change);
        let entry = match change {
            Change::Cut => Entry {
                wait: 0.0,
                // In the middle of a file it would begin with a click.
                fade: if music.from > 0.0 { SOFT } else { 0.0 },
                equal: false,
            },
            Change::Fade(seconds) => Entry {
                wait: if first { 0.0 } else { seconds / 2.0 },
                fade: seconds / 2.0,
                equal: false,
            },
            Change::Cross(seconds) => Entry {
                wait: 0.0,
                fade: seconds,
                equal: true,
            },
        };
        let sound = Sound {
            asset: music.asset.clone(),
            channel: Channel::Music,
            gain: music.gain,
            pitch: 1.0,
            delay: 0.0,
            from: 0.0,
            speaks: false,
            slot: None,
        };
        let id = self.start_at(&sound, Some(music.filter), &entry, music.from, music.looped);
        // Without speakers it waits for them; a file that cannot be read never plays.
        if id.is_some() || self.line.is_none() {
            self.music = Some((id.unwrap_or_default(), music));
        }
    }

    fn play(&mut self, sound: &Sound) {
        if let Some(slot) = sound.slot {
            self.hush(sound.channel, slot);
        }
        // More would not be heard anyway.
        if self.streams.len() >= VOICES {
            drop(sound.speaks.then(|| Speech(Arc::clone(&self.speeches))));
            return;
        }
        let entry = Entry {
            wait: sound.delay,
            // In the middle of a file it would begin with a click.
            fade: if sound.from > 0.0 { SOFT } else { 0.0 },
            equal: false,
        };
        self.start_at(sound, None, &entry, sound.from, true);
    }

    fn hush(&mut self, channel: Channel, slot: u32) {
        let same = |stream: &Stream| stream.slot == Some(slot) && stream.channel == channel;
        self.leave(SOFT, false, same);
    }

    fn file(&mut self, asset: &str) -> Result<File, String> {
        if let Some(at) = self.files.iter().position(|(name, _)| name == asset)
            && let Some(known) = self.files.remove(at)
        {
            let file = known.1.clone();
            self.files.push_back(known);
            return Ok(file);
        }
        let mut file = File((self.read)(asset)?.into());
        // Music is long and seldom comes twice; it is read while it plays.
        if file.0.len() <= KEPT / 4 {
            let mut bytes = vec![0; file.0.len() as usize];
            let read = file.0.read_at(0, &mut bytes);
            read.map_err(|error| error.to_string())?;
            file = File(Arc::new(bytes));
            self.files.push_back((asset.to_owned(), file.clone()));
            let size = |files: &VecDeque<(String, File)>| -> u64 {
                files.iter().map(|(_, file)| file.0.len()).sum()
            };
            while size(&self.files) > KEPT {
                self.files.pop_front();
            }
        }
        Ok(file)
    }

    fn start(&mut self, sound: &Sound, long: Option<Filter>, entry: &Entry) -> Option<u32> {
        self.start_at(sound, long, entry, 0.0, true)
    }

    /// Makes a voice; tells its id. A long one has a filter and may go around.
    fn start_at(
        &mut self,
        sound: &Sound,
        long: Option<Filter>,
        entry: &Entry,
        at: f64,
        looped: bool,
    ) -> Option<u32> {
        let speech = sound.speaks.then(|| Speech(Arc::clone(&self.speeches)));
        let rate = self.line.as_ref()?.rate;
        let pitch = if sound.pitch.is_finite() {
            sound.pitch.clamp(PITCH[0], PITCH[1])
        } else {
            1.0
        };
        let file = self.file(&sound.asset);
        let mut decoder = match file.and_then(|file| Decoder::open(file, pitch, rate)) {
            Ok(decoder) => decoder,
            Err(why) => {
                tracing::warn!("{} cannot be played: {why}", sound.asset);
                return None;
            }
        };
        self.last_id += 1;
        let id = self.last_id;
        let is_music = sound.channel == Channel::Music;
        let ahead = AHEAD[usize::from(long.is_none())];
        let (ring, heard) = RingBuffer::new(frames(ahead, rate) as usize * 2);
        let feed = Arc::<Feed>::default();
        let from = if at > 0.0 && decoder.jump(at) {
            at
        } else {
            0.0
        };
        if is_music {
            let place = Place {
                asset: sound.asset.clone(),
                feed: Arc::clone(&feed),
                rate: f64::from(rate),
                over: false,
                marks: VecDeque::from([(0, from)]),
            };
            *self.place.lock().unwrap_or_else(PoisonError::into_inner) = Some(place);
        }
        let mut stream = Stream {
            id,
            channel: sound.channel,
            slot: sound.slot,
            waits: entry.wait > 0.0 && long.is_none(),
            looped: long.is_some() && looped,
            decoder,
            ring,
            feed: Arc::clone(&feed),
            sound: Vec::new(),
            taken: 0,
            given: 0,
            begun: 0,
            left: Left::File,
            _speech: speech,
        };
        let place = is_music.then_some(&self.place);
        let first = frames(FIRST, rate) as usize * 2;
        stream.fill(first, |frame| mark(place, frame));
        let mut fade = Ramp::new(1.0);
        if entry.fade > 0.0 {
            fade = Ramp::new(0.0);
            fade.go(1.0, frames(entry.fade, rate) as u32);
        }
        let voice = Voice {
            id,
            channel: sound.channel,
            ring: heard,
            feed,
            speaks: sound.speaks,
            wait: frames(entry.wait, rate),
            gain: Ramp::new(level(sound.gain)),
            fade,
            equal: entry.equal,
            leaves: false,
            tone: Tone::new(long.unwrap_or_default(), long.is_some(), rate),
        };
        self.streams.push(stream);
        self.send(Command::Play(Box::new(voice)));
        Some(id)
    }
}

/// The music begins again at this frame.
fn mark(place: Option<&Shared>, frame: u64) {
    if let Some(place) = place {
        let mut place = place.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(place) = &mut *place {
            place.marks.push_back((frame, 0.0));
        }
    }
}

fn level(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// An hour is the longest that anything here can take.
fn frames(seconds: f32, rate: u32) -> u64 {
    let seconds = f64::from(seconds).clamp(0.0, 3600.0);
    (seconds * f64::from(rate)).round() as u64
}

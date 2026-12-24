//! What runs on the sound thread. It takes no lock, asks for no memory and frees none: orders come
//! in through a ring, and what is over goes out through another one.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rtrb::{Consumer, Producer};

use crate::meter::{Levels, Meter};
use crate::order::{Channel, Duck, Filter};

/// So many sounds can be heard at once.
pub(crate) const VOICES: usize = 64;
/// Frames that are mixed in one go.
const BLOCK: usize = 256;
/// Seconds of a change that nobody should hear as a click.
pub(crate) const SOFT: f32 = 0.005;
/// Louder than this is pressed together, so that it never goes beyond 1.
const KNEE: f32 = 0.8;
/// Seconds until the echo of a cave comes back, and how much of it.
const ECHO: f32 = 0.125;
const ECHO_LEFT: f32 = 0.28;

/// A value that never jumps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ramp {
    now: f32,
    to: f32,
    step: f32,
    left: u32,
}

impl Ramp {
    pub(crate) fn new(now: f32) -> Self {
        Self {
            now,
            to: now,
            step: 0.0,
            left: 0,
        }
    }

    pub(crate) fn go(&mut self, to: f32, frames: u32) {
        self.to = to;
        self.left = frames.max(1);
        self.step = (to - self.now) / self.left as f32;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            // The last step lands exactly, whatever was lost on the way.
            self.now = if self.left == 0 {
                self.to
            } else {
                self.now + self.step
            };
        }
        self.now
    }

    fn is_silent(&self) -> bool {
        self.left == 0 && self.now == 0.0
    }
}

/// Between a sound and those that watch it.
#[derive(Debug, Default)]
pub(crate) struct Feed {
    /// Everything there is has been put into the ring.
    pub ended: AtomicBool,
    /// Frames that were taken out of it.
    pub played: AtomicU64,
}

/// The filter of a voice, with all that it remembers.
pub(crate) struct Tone {
    kind: Filter,
    /// What it becomes once it has faded out.
    next: Filter,
    /// How much of it is heard.
    wet: Ramp,
    low: [[f32; 2]; 2],
    high: [[f32; 2]; 2],
    /// Empty for voices that can never be in a cave.
    echo: Vec<f32>,
    at: usize,
    rate: f32,
}

/// The weight of a filter with one pole for a frequency.
fn pole(hertz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hertz / rate).exp()
}

impl Tone {
    /// `any` makes room for every filter, so that it can be changed later.
    pub(crate) fn new(kind: Filter, any: bool, rate: u32) -> Self {
        let rate = rate as f32;
        let room = if any || kind == Filter::Cave {
            (rate * ECHO) as usize * 2
        } else {
            0
        };
        Self {
            kind,
            next: kind,
            wet: Ramp::new(if kind == Filter::None { 0.0 } else { 1.0 }),
            low: Default::default(),
            high: Default::default(),
            echo: vec![0.0; room],
            at: 0,
            rate,
        }
    }

    fn change(&mut self, next: Filter) {
        self.next = next;
        self.turn();
    }

    /// Fades to what is wanted now.
    fn turn(&mut self) {
        if self.kind != self.next && self.wet.is_silent() {
            self.kind = self.next;
            (self.low, self.high) = Default::default();
            self.echo.fill(0.0);
        }
        let frames = (self.rate * 0.03) as u32;
        if self.kind == Filter::None {
            // Nothing is there to fade, and nobody would count its frames.
            self.wet = Ramp::new(0.0);
        } else {
            self.wet.go(f32::from(self.kind == self.next), frames);
        }
    }

    fn pass(&mut self, sound: &mut [f32]) {
        if self.kind != self.next && self.wet.is_silent() {
            self.turn();
        }
        let (low, high) = match self.kind {
            Filter::None => return,
            Filter::Telephone => (pole(3400.0, self.rate), pole(300.0, self.rate)),
            Filter::Underwater => (pole(800.0, self.rate), 0.0),
            Filter::Cave => (0.0, 0.0),
        };
        for frame in sound.as_chunks_mut::<2>().0 {
            let wet = self.wet.next();
            for (side, one) in frame.iter_mut().enumerate() {
                let dry = *one;
                let mut now = dry;
                if self.kind == Filter::Cave {
                    if let Some(old) = self.echo.get_mut(self.at + side) {
                        now += *old * ECHO_LEFT;
                        // What comes back must not begin with a click either.
                        *old = now * wet;
                    }
                } else {
                    for low_pass in &mut self.low {
                        low_pass[side] += low * (now - low_pass[side]);
                        now = low_pass[side];
                    }
                    if self.kind == Filter::Telephone {
                        for high_pass in &mut self.high {
                            high_pass[side] += high * (now - high_pass[side]);
                            now -= high_pass[side];
                        }
                        // Narrow sound is weaker.
                        now *= 1.6;
                    }
                }
                *one = dry + (now - dry) * wet;
            }
            self.at += 2;
            if self.at >= self.echo.len() {
                self.at = 0;
            }
        }
    }
}

/// A sound that is heard.
pub(crate) struct Voice {
    pub id: u32,
    pub channel: Channel,
    pub ring: Consumer<f32>,
    pub feed: Arc<Feed>,
    /// The music goes down as long as it is heard.
    pub speaks: bool,
    /// Frames until it begins.
    pub wait: u64,
    pub gain: Ramp,
    /// From 0 to 1, for coming and going.
    pub fade: Ramp,
    /// Two fades against each other sound equally loud all the way.
    pub equal: bool,
    /// It is over when the fade is at 0.
    pub leaves: bool,
    pub tone: Tone,
}

/// What the mixer can be told.
pub(crate) enum Command {
    Play(Box<Voice>),
    Gain {
        id: u32,
        to: f32,
    },
    Tone {
        id: u32,
        filter: Filter,
    },
    Leave {
        id: u32,
        frames: u32,
        equal: bool,
    },
    /// Of a channel, or of everything.
    Volume {
        of: Option<Channel>,
        to: f32,
    },
    Duck(Duck),
}

/// Numbers that others may look at.
#[derive(Debug, Default)]
pub(crate) struct Numbers {
    /// Blocks in which sound was missing.
    pub gaps: AtomicU64,
    /// Frames given to the speakers.
    pub frames: AtomicU64,
    all: Meter,
    channels: [Meter; Channel::ALL.len()],
}

impl Numbers {
    /// How loud it was since the last time.
    pub(crate) fn levels(&self) -> Levels {
        Levels {
            all: self.all.take(),
            channels: self.channels.each_ref().map(Meter::take),
        }
    }
}

pub(crate) struct Mixer {
    #[expect(clippy::vec_box, reason = "what comes in a box goes out in it")]
    voices: Vec<Box<Voice>>,
    commands: Consumer<Command>,
    over: Producer<Box<Voice>>,
    numbers: Arc<Numbers>,
    rate: f32,
    master: Ramp,
    volumes: [Ramp; Channel::ALL.len()],
    duck: Ramp,
    ducking: Duck,
    speaking: bool,
}

/// Quiet sound stays as it is.
#[inline]
fn limit(one: f32) -> f32 {
    let size = one.abs();
    if size <= KNEE {
        one
    } else {
        let room = 1.0 - KNEE;
        (KNEE + room * ((size - KNEE) / room).tanh()).copysign(one)
    }
}

impl Mixer {
    pub(crate) fn new(
        commands: Consumer<Command>,
        over: Producer<Box<Voice>>,
        numbers: Arc<Numbers>,
        rate: u32,
    ) -> Self {
        Self {
            voices: Vec::with_capacity(VOICES),
            commands,
            over,
            numbers,
            rate: rate as f32,
            master: Ramp::new(1.0),
            volumes: [Ramp::new(1.0); Channel::ALL.len()],
            duck: Ramp::new(1.0),
            ducking: Duck::default(),
            speaking: false,
        }
    }

    fn voice(&mut self, id: u32) -> Option<&mut Voice> {
        let mut voices = self.voices.iter_mut();
        voices
            .find(|voice| voice.id == id)
            .map(|voice| &mut **voice)
    }

    fn listen(&mut self) {
        let soft = (self.rate * SOFT) as u32;
        // A voice needs a place, or a way out.
        while self.over.slots() > 0 {
            let Ok(command) = self.commands.pop() else {
                return;
            };
            match command {
                Command::Play(voice) => {
                    if self.voices.len() < VOICES {
                        self.voices.push(voice);
                    } else {
                        let _ = self.over.push(voice);
                    }
                }
                Command::Gain { id, to } => {
                    if let Some(voice) = self.voice(id) {
                        voice.gain.go(to, soft * 4);
                    }
                }
                Command::Tone { id, filter } => {
                    if let Some(voice) = self.voice(id) {
                        voice.tone.change(filter);
                    }
                }
                Command::Leave { id, frames, equal } => {
                    if let Some(voice) = self.voice(id) {
                        // In the middle of a fade the other way to count must not be louder.
                        let now = voice.fade.now;
                        match (voice.equal, equal) {
                            (true, false) => voice.fade = Ramp::new(now.max(0.0).sqrt()),
                            (false, true) => voice.fade = Ramp::new(now * now),
                            _ => {}
                        }
                        voice.fade.go(0.0, frames.max(soft));
                        voice.equal = equal;
                        voice.leaves = true;
                    }
                }
                Command::Duck(duck) => {
                    self.ducking = duck;
                    if self.speaking {
                        self.duck.go(duck.to, soft * 4);
                    }
                }
                Command::Volume { of: None, to } => self.master.go(to, soft * 4),
                Command::Volume { of: Some(of), to } => self.volumes[of as usize].go(to, soft * 4),
            }
        }
    }

    /// Fills `out` with frames of so many channels.
    pub(crate) fn render(&mut self, out: &mut [f32], channels: usize) {
        self.listen();
        let mut gap = false;
        for out in out.chunks_mut(BLOCK * channels.max(1)) {
            let frames = out.len() / channels.max(1);
            let mut mix = [0.0; BLOCK * 2];
            gap |= self.mix(&mut mix[..frames * 2]);
            for (out, [left, right]) in out.chunks_mut(channels.max(1)).zip(mix.as_chunks().0) {
                let [left, right] = [limit(*left), limit(*right)];
                match out {
                    [one] => *one = (left + right) / 2.0,
                    [first, second, rest @ ..] => {
                        (*first, *second) = (left, right);
                        rest.fill(0.0);
                    }
                    [] => {}
                }
            }
            self.numbers
                .frames
                .fetch_add(frames as u64, Ordering::Relaxed);
        }
        if gap {
            self.numbers.gaps.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Adds up one block; tells whether sound was missing.
    fn mix(&mut self, mix: &mut [f32]) -> bool {
        let mut voices = self.voices.iter();
        let speaking = voices.any(|voice| voice.speaks && voice.wait == 0 && !voice.leaves);
        if speaking != self.speaking {
            self.speaking = speaking;
            let (to, seconds) = if speaking {
                (self.ducking.to, self.ducking.down)
            } else {
                (1.0, self.ducking.up)
            };
            self.duck.go(to, (seconds * self.rate) as u32);
        }

        let mut gap = false;
        let mut buses = [[0.0; BLOCK * 2]; Channel::ALL.len()];
        let mut at = 0;
        while at < self.voices.len() {
            let voice = &mut self.voices[at];
            let (missing, over) = voice.add(&mut buses[voice.channel as usize][..mix.len()]);
            gap |= missing;
            // It is freed somewhere else, so it stays as long as there is no way out.
            if over && self.over.slots() > 0 {
                let voice = self.voices.swap_remove(at);
                let _ = self.over.push(voice);
            } else {
                at += 1;
            }
        }
        for (frame, out) in mix.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let (master, duck) = (self.master.next(), self.duck.next());
            for (channel, bus) in Channel::ALL.iter().zip(&mut buses) {
                let mut volume = self.volumes[*channel as usize].next() * master;
                if *channel == Channel::Music {
                    volume *= duck;
                }
                for side in 0..2 {
                    bus[frame * 2 + side] *= volume;
                    out[side] += bus[frame * 2 + side];
                }
            }
        }
        self.numbers.all.add(mix);
        for (meter, bus) in self.numbers.channels.iter().zip(&buses) {
            meter.add(&bus[..mix.len()]);
        }
        gap
    }
}

impl Voice {
    /// Adds a block of its sound; tells whether some was missing, and whether it is over.
    fn add(&mut self, bus: &mut [f32]) -> (bool, bool) {
        let wait = self.wait.min(bus.len() as u64 / 2) as usize;
        self.wait -= wait as u64;
        if self.wait > 0 {
            return (false, self.leaves);
        }
        let bus = &mut bus[wait * 2..];
        // Asked first: what comes before the end is in the ring by then.
        let ended = self.feed.ended.load(Ordering::Acquire);
        let ready = self.ring.slots() / 2 * 2;
        let count = ready.min(bus.len());
        let mut sound = [0.0; BLOCK * 2];
        let sound = &mut sound[..count];
        if let Ok(chunk) = self.ring.read_chunk(count) {
            let (first, second) = chunk.as_slices();
            sound[..first.len()].copy_from_slice(first);
            sound[first.len()..].copy_from_slice(second);
            chunk.commit_all();
        }
        let played = count as u64 / 2;
        self.feed.played.fetch_add(played, Ordering::Relaxed);
        self.tone.pass(sound);
        for (out, one) in bus
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(sound.as_chunks::<2>().0)
        {
            let fade = self.fade.next();
            let volume = self.gain.next()
                * if self.equal {
                    fade.max(0.0).sqrt()
                } else {
                    fade
                };
            out[0] += one[0] * volume;
            out[1] += one[1] * volume;
        }
        let missing = count < bus.len();
        let over = missing && ended || self.leaves && self.fade.is_silent();
        (missing && !ended, over)
    }
}

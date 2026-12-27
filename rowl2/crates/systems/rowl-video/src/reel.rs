//! A video that plays. A thread of its own unpacks a few pictures ahead.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::Frame;
use crate::av1::Decoder;
use crate::colors::paint;
use crate::file::Film;

/// Pictures that are ready before they are seen.
const READY: usize = 4;
/// How often the decoder is asked to take a packet, with a picture taken out in between.
const TRIES: usize = 16;
/// Pictures that come too late are left out, but one is seen at least this often.
const LATE: Duration = Duration::from_millis(100);
/// Seconds that are passed picture by picture; for more it is faster to begin elsewhere.
const FAR: f64 = 2.0;

/// A picture with the time when it is seen. After the video began again the time goes on.
struct Timed {
    at: f64,
    end: f64,
    frame: Frame,
}

#[derive(Default)]
struct Shared {
    ready: VecDeque<Timed>,
    /// The time that is seen. What is over by then is not even written.
    wanted: f64,
    /// Where to go on from.
    jump: Option<f64>,
    /// Memory to be used again.
    spare: Vec<Frame>,
    /// The video begins anew at its end.
    again: bool,
    /// There is nothing more to come.
    done: bool,
    failed: Option<String>,
    /// Nobody watches any more.
    left: bool,
}

#[derive(Default)]
struct Desk {
    shared: Mutex<Shared>,
    changed: Condvar,
}

impl Desk {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, shared: MutexGuard<'a, Shared>) -> MutexGuard<'a, Shared> {
        let shared = self.changed.wait(shared);
        shared.unwrap_or_else(PoisonError::into_inner)
    }
}

/// A video that plays.
pub struct Reel {
    film: Arc<Film>,
    desk: Arc<Desk>,
    again: bool,
    now: Option<Timed>,
    time: f64,
}

impl fmt::Debug for Reel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reel")
            .field("film", &self.film)
            .field("time", &self.time)
            .finish_non_exhaustive()
    }
}

impl Reel {
    /// Begins to unpack, from a time on. With `again` the video begins anew at its end.
    pub fn new(film: Film, again: bool, from: f64) -> Result<Self, String> {
        let film = Arc::new(film);
        let desk = Arc::new(Desk::default());
        let shared = Shared {
            wanted: from,
            jump: Some(from),
            again,
            ..Shared::default()
        };
        *desk.lock() = shared;
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let whole = [film.size[0], film.size[1] * if film.clear { 2 } else { 1 }];
        let decoder = Decoder::new(threads.min(6), whole)?;
        let worker = Worker {
            film: Arc::clone(&film),
            desk: Arc::clone(&desk),
            again,
            decoder,
            seen: false,
            broken: None,
            given: Instant::now(),
        };
        let thread = std::thread::Builder::new().name("rowl-video".to_owned());
        thread
            .spawn(move || worker.work())
            .map_err(|error| error.to_string())?;
        Ok(Self {
            film,
            desk,
            again,
            now: None,
            time: from,
        })
    }

    /// What is played.
    pub fn film(&self) -> &Film {
        &self.film
    }

    /// Whether the video begins anew at its end from now on.
    pub fn set_again(&mut self, again: bool) {
        if self.again != again {
            self.again = again;
            // What it shows ends at another time now.
            self.now = None;
            let mut shared = self.desk.lock();
            shared.again = again;
            shared.jump = Some(self.time);
            shared.done = false;
            shared.ready.clear();
            self.desk.changed.notify_all();
        }
    }

    /// Goes to a time and gives the picture that is seen then, if it is another one than before.
    /// While it is not ready, for as long as somebody has the `patience`, the one before stays.
    pub fn show(&mut self, time: f64, patience: Duration) -> Option<&mut Frame> {
        let time = match self.again {
            true => time.max(0.0),
            false => time.clamp(0.0, self.film.seconds - 1e-6),
        };
        let desk = Arc::clone(&self.desk);
        let mut shared = desk.lock();
        // What is seen now is not the past.
        let back = self
            .now
            .as_ref()
            .map_or(self.time, |now| now.at.min(self.time));
        if time < back - 1e-6 || time > self.time.max(back) + FAR {
            shared.jump = Some(time);
            shared.done = false;
            shared.spare.extend(self.now.take().map(|now| now.frame));
            let old = std::mem::take(&mut shared.ready);
            shared.spare.extend(old.into_iter().map(|old| old.frame));
        }
        self.time = time;
        shared.wanted = time;
        desk.changed.notify_all();
        let until = Instant::now() + patience;
        let mut newer = None;
        loop {
            while shared
                .ready
                .front()
                .is_some_and(|next| next.at <= time + 1e-6)
            {
                let next = shared.ready.pop_front();
                shared
                    .spare
                    .extend(newer.take().map(|old: Timed| old.frame));
                newer = next;
            }
            let seen = newer.as_ref().or(self.now.as_ref());
            let there = seen.is_some_and(|now| now.end > time + 1e-6) || !shared.ready.is_empty();
            let left = until.saturating_duration_since(Instant::now());
            if there || shared.done || shared.failed.is_some() || left.is_zero() {
                break;
            }
            let waited = desk.changed.wait_timeout(shared, left);
            shared = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        desk.changed.notify_all();
        let newer = newer?;
        shared.spare.extend(self.now.take().map(|old| old.frame));
        shared.spare.truncate(READY);
        Some(&mut self.now.insert(newer).frame)
    }

    /// In how many seconds there will be another picture. `None` if this one stays.
    pub fn next(&self) -> Option<f64> {
        let shared = self.desk.lock();
        if let Some(next) = shared.ready.front() {
            return Some((next.at - self.time).max(0.0));
        }
        let last = self.now.as_ref().is_some_and(|now| now.end.is_infinite());
        let stays = last || shared.done || shared.failed.is_some();
        // It is late.
        (!stays).then_some(0.008)
    }

    /// Why nothing more can be seen, told once.
    pub fn problem(&mut self) -> Option<String> {
        let mut shared = self.desk.lock();
        let problem = shared.failed.take();
        shared.done |= problem.is_some();
        problem
    }
}

impl Drop for Reel {
    fn drop(&mut self) {
        self.desk.lock().left = true;
        self.desk.changed.notify_all();
    }
}

struct Worker {
    film: Arc<Film>,
    desk: Arc<Desk>,
    again: bool,
    decoder: Decoder,
    /// There was a picture.
    seen: bool,
    /// What was wrong with one the last time.
    broken: Option<String>,
    /// When a picture was given away the last time.
    given: Instant,
}

/// Why the pictures do not go on one after the other.
enum Stop {
    /// Somebody wants to see another time.
    Jump,
    Left,
    Failed(String),
}

impl Worker {
    fn work(mut self) {
        let desk = Arc::clone(&self.desk);
        loop {
            let from = {
                let mut shared = desk.lock();
                loop {
                    if shared.left {
                        return;
                    }
                    if let Some(from) = shared.jump.take() {
                        self.again = shared.again;
                        break from;
                    }
                    shared = desk.wait(shared);
                }
            };
            match self.play(from) {
                Ok(()) => {
                    let mut shared = desk.lock();
                    shared.done = shared.jump.is_none();
                }
                Err(Stop::Left) => return,
                Err(Stop::Jump) => {}
                Err(Stop::Failed(error)) => desk.lock().failed = Some(error),
            }
            desk.changed.notify_all();
        }
    }

    fn play(&mut self, from: f64) -> Result<(), Stop> {
        let long = self.film.seconds;
        let mut round = if self.again {
            (from / long).floor()
        } else {
            0.0
        };
        let mut packet = self.film.key_before(from - round * long);
        loop {
            self.decoder.flush();
            self.round(packet, round * long)?;
            if !self.again {
                return Ok(());
            }
            let wanted = self.desk.lock().wanted;
            round = (round + 1.0).max((wanted / long).floor());
            packet = 0;
        }
    }

    /// From a packet to the end.
    fn round(&mut self, from: usize, start: f64) -> Result<(), Stop> {
        let film = Arc::clone(&self.film);
        let mut next = from;
        while let Some(packet) = film.packets.get(next) {
            // A slow device goes on from the last place that needs nothing before it.
            let wanted = self.desk.lock().wanted;
            let key = film.key_before(wanted - start);
            if key > next {
                self.decoder.flush();
                next = key;
                continue;
            }
            next += 1;
            let bytes = &film.bytes[packet.bytes.clone()];
            // What waits inside goes on even when no picture comes out of it.
            for _ in 0..TRIES {
                let fed = self.decoder.feed(bytes, (packet.at * 1e6).round() as i64);
                self.take(start)?;
                match fed {
                    Ok(false) => {}
                    Ok(true) => break,
                    // The next ones may be whole again.
                    Err(error) => {
                        self.broken = Some(error);
                        break;
                    }
                }
            }
        }
        // The first time that nothing comes it only begins to give away the last ones.
        let mut nothing = 0;
        while nothing < 2 {
            nothing = if self.take(start)? { 0 } else { nothing + 1 };
        }
        match self.seen {
            true => Ok(()),
            // Again and again it would be the same.
            false => {
                Err(Stop::Failed(self.broken.take().unwrap_or_else(|| {
                    "there are no pictures in it".to_owned()
                })))
            }
        }
    }

    /// Takes a picture out and puts it to the others. Tells whether there was one.
    fn take(&mut self, start: f64) -> Result<bool, Stop> {
        let picture = match self.decoder.take() {
            Ok(Some(picture)) => picture,
            Ok(None) => return Ok(false),
            Err(error) => {
                self.broken = Some(error);
                return Ok(false);
            }
        };
        self.seen = true;
        let at = picture.time() as f64 / 1e6;
        let mut end = start + self.film.end(at);
        let at = start + at;
        if !self.again && end >= self.film.seconds {
            end = f64::INFINITY;
        }
        let mut shared = self.desk.lock();
        loop {
            if shared.left {
                return Err(Stop::Left);
            }
            if shared.jump.is_some() {
                return Err(Stop::Jump);
            }
            if end <= shared.wanted && self.given.elapsed() < LATE {
                return Ok(true);
            }
            if shared.ready.len() < READY {
                break;
            }
            shared = self.desk.wait(shared);
        }
        let mut frame = shared.spare.pop().unwrap_or_default();
        drop(shared);
        let planes = picture.planes();
        let planes = planes.ok_or_else(|| Stop::Failed("a picture is broken".to_owned()))?;
        paint(&planes, self.film.clear, &mut frame);
        let mut shared = self.desk.lock();
        if shared.jump.is_none() {
            shared.ready.push_back(Timed { at, end, frame });
            self.given = Instant::now();
            self.desk.changed.notify_all();
        }
        Ok(true)
    }
}

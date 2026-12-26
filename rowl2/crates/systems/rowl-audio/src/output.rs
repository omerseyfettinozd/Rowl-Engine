//! The speakers, and the thread that serves them.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::Builder;
use std::time::Duration;

use web_time::Instant;

use crate::desk::Desk;
#[cfg(not(target_arch = "wasm32"))]
use crate::device;
use crate::mixer::{Mixer, Numbers};
use crate::order::Order;
#[cfg(target_arch = "wasm32")]
use crate::web as device;

/// Frames that are asked for at a time: a tenth of what an ear notices, and few enough wake-ups.
pub(crate) const BUFFER: u32 = 256;
/// The speakers rest when nothing was heard for so long.
const REST: Duration = Duration::from_secs(5);
/// From here on a click and its sound do not belong together any more.
const LATE: Duration = Duration::from_millis(100);
/// When the speakers are gone, they are looked for again after this time, then more and more
/// seldom. Whoever plugs some in does not want to wait long for the sound.
const LOOK: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(10)];

/// What is known about the speakers.
#[derive(Clone, Debug, PartialEq)]
pub struct Speakers {
    /// How the system calls them.
    pub name: String,
    /// Frames in a second.
    pub rate: u32,
    /// From the mixer to the ear, as far as the system knows.
    pub latency: Duration,
    /// Whether they are connected by Bluetooth, which is always late; `None` when it is unknown.
    pub bluetooth: Option<bool>,
}

impl Speakers {
    /// Whether a sound is heard so late that the player notices it.
    pub fn is_late(&self) -> bool {
        self.latency >= LATE || self.bluetooth == Some(true)
    }
}

/// What the thread tells about itself.
#[derive(Debug, Default)]
pub(crate) struct Report {
    speakers: Mutex<Option<Speakers>>,
    /// It was looked for speakers, and there are none.
    pub(crate) silent: AtomicBool,
    pub(crate) latency_ns: AtomicU64,
    pub numbers: Arc<Numbers>,
    /// Times that the system itself had no sound in time.
    pub late: AtomicU64,
}

impl Report {
    pub(crate) fn speakers(&self) -> Option<Speakers> {
        let speakers = self.speakers.lock().unwrap_or_else(PoisonError::into_inner);
        let mut speakers = speakers.clone()?;
        let heard = self.latency_ns.load(Ordering::Relaxed);
        if heard > 0 {
            speakers.latency = Duration::from_nanos(heard);
        }
        Some(speakers)
    }

    pub(crate) fn set(&self, speakers: Option<Speakers>) {
        if speakers.is_some() {
            self.silent.store(false, Ordering::Relaxed);
        }
        self.latency_ns.store(0, Ordering::Relaxed);
        *self.speakers.lock().unwrap_or_else(PoisonError::into_inner) = speakers;
    }
}

pub(crate) enum Message {
    Order(Order),
    /// The speakers that were opened as the n-th do not work any more.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Lost(u64),
    End,
}

/// Opens the speakers. The number says how many were opened with these; it comes back when they are
/// lost.
pub(crate) type Open =
    fn(&mut Desk, &Arc<Report>, (&Sender<Message>, u64)) -> Result<Stream, String>;

/// Those of this device.
pub(crate) fn real(
    desk: &mut Desk,
    report: &Arc<Report>,
    lost: (&Sender<Message>, u64),
) -> Result<Stream, String> {
    device::open(desk, report, lost).map(Stream::Real)
}

/// Speakers of a device, or none that only take as long as real ones would.
pub(crate) enum Stream {
    Real(device::Stream),
    Pretended(Pretended),
}

impl Stream {
    fn rest(&self, rest: bool) -> Result<(), String> {
        match self {
            Self::Real(stream) => stream.rest(rest),
            Self::Pretended(it) => {
                it.rests.store(rest, Ordering::Relaxed);
                Ok(())
            }
        }
    }
}

/// Everything is mixed and measured in time, and nobody hears it. Tests need no speakers this way,
/// and nobody is woken up by them.
pub(crate) struct Pretended {
    rests: Arc<AtomicBool>,
    /// Gone with this; then the thread ends.
    _alive: Sender<()>,
}

impl Pretended {
    const RATE: u32 = 48_000;

    fn new(mut mixer: Mixer) -> Result<Self, String> {
        let rests = Arc::<AtomicBool>::default();
        let (alive, gone) = channel();
        let resting = Arc::clone(&rests);
        let work = move || {
            let mut block = [0.0; BUFFER as usize * 2];
            let pause = Duration::from_secs(1) * BUFFER / Self::RATE;
            let mut next = Instant::now();
            while let Err(RecvTimeoutError::Timeout) =
                gone.recv_timeout(next.saturating_duration_since(Instant::now()))
            {
                // After a long sleep nothing is made up for.
                next = (next + pause).max(Instant::now());
                if !resting.load(Ordering::Relaxed) {
                    mixer.render(&mut block, 2);
                }
            }
        };
        let thread = Builder::new().name("rowl-no-speakers".to_owned());
        thread.spawn(work).map_err(|error| error.to_string())?;
        Ok(Self {
            rests,
            _alive: alive,
        })
    }
}

pub(crate) fn pretend(
    desk: &mut Desk,
    report: &Arc<Report>,
    _: (&Sender<Message>, u64),
) -> Result<Stream, String> {
    let mixer = desk.connect(Pretended::RATE, Arc::clone(&report.numbers));
    let stream = Pretended::new(mixer)?;
    report.set(Some(Speakers {
        name: String::new(),
        rate: Pretended::RATE,
        latency: Duration::ZERO,
        bluetooth: Some(false),
    }));
    Ok(Stream::Pretended(stream))
}

/// Serves the speakers until the game ends.
pub(crate) struct Service {
    desk: Desk,
    lost: Sender<Message>,
    report: Arc<Report>,
    open: Open,
    stream: Option<Stream>,
    opened: u64,
    /// When to look for the speakers, and how long to wait after that.
    look: Option<(Instant, Duration)>,
    suspended: bool,
    resting: bool,
    quiet: Option<Instant>,
}

/// What comes after a [`Service::turn`].
pub(crate) enum Then {
    /// The next turn is due after this time, or with the next message.
    After(Duration),
    /// Only a message brings something new.
    Message,
}

impl Service {
    pub(crate) fn new(desk: Desk, lost: Sender<Message>, report: Arc<Report>, open: Open) -> Self {
        Self {
            desk,
            lost,
            report,
            open,
            stream: None,
            opened: 0,
            look: Some((Instant::now(), LOOK[0])),
            suspended: false,
            resting: false,
            quiet: None,
        }
    }

    /// Does all that is due.
    pub(crate) fn turn(&mut self) -> Then {
        if let Some((at, pause)) = self.look
            && !self.suspended
            && at <= Instant::now()
        {
            self.look_for_speakers(pause);
        }
        let refill = self.desk.work();
        let mut wait = refill;
        if let Some(stream) = &self.stream {
            let rest = if refill.is_some() || self.desk.has_news() {
                self.quiet = None;
                false
            } else {
                let since = *self.quiet.get_or_insert_with(Instant::now);
                let left = REST.saturating_sub(since.elapsed());
                if !self.resting && !self.suspended {
                    wait = Some(left);
                }
                left.is_zero()
            };
            let rest = rest || self.suspended;
            if rest != self.resting {
                self.resting = rest;
                if let Err(error) = stream.rest(rest) {
                    tracing::debug!("sound: {error}");
                }
                return Then::After(Duration::ZERO);
            }
            // Nothing is taken out of the rings now.
            if self.suspended {
                wait = None;
            }
        } else if let Some((at, _)) = self.look
            && !self.suspended
        {
            wait = Some(at.saturating_duration_since(Instant::now()));
        }
        wait.map_or(Then::Message, Then::After)
    }

    fn look_for_speakers(&mut self, pause: Duration) {
        self.look = None;
        self.opened += 1;
        let lost = (&self.lost, self.opened);
        match (self.open)(&mut self.desk, &self.report, lost) {
            Ok(new) => {
                self.stream = Some(new);
                self.resting = false;
            }
            Err(why) => {
                if pause == LOOK[0] {
                    tracing::warn!("the game stays silent: {why}");
                }
                self.report.silent.store(true, Ordering::Relaxed);
                let next = Instant::now() + pause;
                self.look = Some((next, (pause * 2).min(LOOK[1])));
            }
        }
    }

    /// Tells whether the game goes on.
    pub(crate) fn take(&mut self, message: Message) -> bool {
        match message {
            Message::Order(Order::Suspend(now)) => self.suspended = now,
            Message::Order(order) => self.desk.order(order),
            Message::Lost(number) if number != self.opened => {}
            Message::Lost(_) => {
                self.stream = None;
                self.report.set(None);
                self.desk.disconnect();
                self.look = Some((Instant::now(), LOOK[0]));
            }
            Message::End => return false,
        }
        true
    }
}

/// Serves until the end, on a thread that has nothing else to do.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn serve(mut service: Service, messages: &Receiver<Message>) {
    loop {
        let first = match service.turn() {
            Then::After(wait) => messages.recv_timeout(wait),
            Then::Message => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mut next = match first {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some(message) = next {
            if !service.take(message) {
                return;
            }
            next = messages.try_recv().ok();
        }
    }
}

/// Serves until the end. A browser has one thread for everything, so this looks after the sound
/// now and then, and often enough that none is missing.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn serve(mut service: Service, messages: Receiver<Message>) {
    const OFTEN: Duration = Duration::from_millis(16);
    const SELDOM: Duration = Duration::from_millis(40);
    use std::sync::mpsc::TryRecvError;
    loop {
        let wait = match service.turn() {
            Then::After(wait) => wait.clamp(OFTEN, SELDOM),
            Then::Message => SELDOM,
        };
        if crate::web::sleep(wait).await.is_err() {
            return;
        }
        loop {
            match messages.try_recv() {
                Ok(message) => {
                    if !service.take(message) {
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }
}

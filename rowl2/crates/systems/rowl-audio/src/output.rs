//! The speakers, and the thread that serves them.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::Builder;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, DeviceDescription, ErrorKind, FromSample, InterfaceType, SampleFormat,
    SizedSample, StreamConfig, SupportedBufferSize,
};

use crate::desk::Desk;
use crate::mixer::{Mixer, Numbers};
use crate::order::Order;

/// Frames that are asked for at a time: a tenth of what an ear notices, and few enough wake-ups.
const BUFFER: u32 = 256;
/// The speakers rest when nothing was heard for so long.
const REST: Duration = Duration::from_secs(5);
/// From here on a click and its sound do not belong together any more.
const LATE: Duration = Duration::from_millis(100);
/// When the speakers are gone, they are looked for again after this time, then more and more
/// seldom.
const LOOK: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(60)];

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
    latency_ns: AtomicU64,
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

    fn set(&self, speakers: Option<Speakers>) {
        self.latency_ns.store(0, Ordering::Relaxed);
        *self.speakers.lock().unwrap_or_else(PoisonError::into_inner) = speakers;
    }
}

pub(crate) enum Message {
    Order(Order),
    /// The speakers that were opened as the n-th do not work any more.
    Lost(u64),
    End,
}

/// Whether it is a Bluetooth device. Names such as `default` hide what is behind them.
fn is_bluetooth(about: &DeviceDescription) -> Option<bool> {
    match about.interface_type() {
        InterfaceType::Bluetooth => return Some(true),
        InterfaceType::Unknown | InterfaceType::Virtual => {}
        _ => return Some(false),
    }
    let mut words = about.name().to_lowercase();
    let generic = ["", "pipewire", "pulse"].contains(&words.trim());
    let generic = generic || words.starts_with("default");
    for more in about.driver().into_iter().chain(about.extended()) {
        words.push(' ');
        words.push_str(&more.to_lowercase());
    }
    let known = ["bluetooth", "bluez", "a2dp"];
    match known.iter().any(|word| words.contains(word)) {
        true => Some(true),
        false if generic => None,
        false => Some(false),
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut mixer: Mixer,
    report: &Arc<Report>,
    lost: (&Sender<Message>, u64),
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    // Made here, since the thread of the sound must not ask for memory.
    let mut scratch = vec![0.0; 1024 * channels];
    let (told, errors) = (Arc::clone(report), Arc::clone(report));
    let (lost, number) = (lost.0.clone(), lost.1);
    let fill = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        let time = info.timestamp();
        let latency = time.playback.saturating_duration_since(time.callback);
        told.latency_ns
            .store(latency.as_nanos() as u64, Ordering::Relaxed);
        for out in out.chunks_mut(scratch.len()) {
            let sound = &mut scratch[..out.len()];
            mixer.render(sound, channels);
            for (out, one) in out.iter_mut().zip(sound) {
                *out = T::from_sample_(*one);
            }
        }
    };
    let failed = move |error: cpal::Error| match error.kind() {
        ErrorKind::Xrun => {
            errors.late.fetch_add(1, Ordering::Relaxed);
        }
        ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => tracing::debug!("sound: {error}"),
        ErrorKind::DeviceNotAvailable
        | ErrorKind::StreamInvalidated
        | ErrorKind::HostUnavailable => {
            tracing::info!("the speakers are gone: {error}");
            let _ = lost.send(Message::Lost(number));
        }
        _ => tracing::warn!("sound: {error}"),
    };
    device.build_output_stream::<T, _, _>(config, fill, failed, None)
}

/// Speakers of a device, or none that only take as long as real ones would.
enum Stream {
    Real(cpal::Stream),
    Pretended(Pretended),
}

impl Stream {
    fn rest(&self, rest: bool) -> Result<(), cpal::Error> {
        match self {
            Self::Real(stream) if rest => stream.pause(),
            Self::Real(stream) => stream.play(),
            Self::Pretended(it) => {
                it.rests.store(rest, Ordering::Relaxed);
                Ok(())
            }
        }
    }
}

/// Everything is mixed and measured in time, and nobody hears it. Tests need no speakers this way,
/// and nobody is woken up by them.
struct Pretended {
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

fn pretend(desk: &mut Desk, report: &Report) -> Result<Stream, String> {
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

fn open(
    desk: &mut Desk,
    report: &Arc<Report>,
    lost: (&Sender<Message>, u64),
) -> Result<Stream, String> {
    let device = cpal::default_host().default_output_device();
    let device = device.ok_or("there are no speakers")?;
    let usual = device.default_output_config();
    let usual = usual.map_err(|error| error.to_string())?;
    if usual.channels() == 0 || usual.sample_rate() == 0 {
        return Err("the speakers do not say how they work".to_owned());
    }
    let buffer = match usual.buffer_size() {
        // Android's own size is the fast one.
        _ if cfg!(target_os = "android") => BufferSize::Default,
        SupportedBufferSize::Range { min, max } => {
            BufferSize::Fixed(BUFFER.clamp(*min, (*max).max(*min)))
        }
        SupportedBufferSize::Unknown => BufferSize::Default,
    };
    let sizes = [buffer, BufferSize::Default];
    let mut why = String::new();
    for size in &sizes[usize::from(matches!(buffer, BufferSize::Default))..] {
        let mut config = usual.config();
        config.buffer_size = *size;
        let rate = config.sample_rate;
        let mixer = desk.connect(rate, Arc::clone(&report.numbers));
        let stream = match usual.sample_format() {
            SampleFormat::I16 => build::<i16>(&device, config, mixer, report, lost),
            SampleFormat::I32 => build::<i32>(&device, config, mixer, report, lost),
            SampleFormat::I24 => build::<cpal::I24>(&device, config, mixer, report, lost),
            SampleFormat::U16 => build::<u16>(&device, config, mixer, report, lost),
            SampleFormat::F64 => build::<f64>(&device, config, mixer, report, lost),
            SampleFormat::U8 => build::<u8>(&device, config, mixer, report, lost),
            _ => build::<f32>(&device, config, mixer, report, lost),
        };
        match stream.and_then(|stream| stream.play().map(|()| stream)) {
            Ok(stream) => {
                let about = device.description().ok();
                let frames = stream.buffer_size().unwrap_or(BUFFER);
                let speakers = Speakers {
                    name: about
                        .as_ref()
                        .map_or_else(String::new, |about| about.name().to_owned()),
                    rate,
                    latency: Duration::from_secs_f64(f64::from(frames) / f64::from(rate.max(1))),
                    bluetooth: about.as_ref().and_then(is_bluetooth),
                };
                tracing::debug!("{speakers:?}");
                report.set(Some(speakers));
                return Ok(Stream::Real(stream));
            }
            Err(error) => why = error.to_string(),
        }
    }
    desk.disconnect();
    Err(why)
}

/// Serves the speakers until the game ends.
pub(crate) fn serve(
    mut desk: Desk,
    messages: &Receiver<Message>,
    lost: &Sender<Message>,
    report: &Arc<Report>,
    real: bool,
) {
    let mut stream = None;
    let mut opened = 0;
    // When to look for the speakers, and how long to wait after that.
    let mut look = Some((Instant::now(), LOOK[0]));
    let mut suspended = false;
    let mut resting = false;
    let mut quiet: Option<Instant> = None;
    loop {
        if let Some((at, pause)) = look
            && !suspended
            && at <= Instant::now()
        {
            look = None;
            opened += 1;
            let found = match real {
                true => open(&mut desk, report, (lost, opened)),
                false => pretend(&mut desk, report),
            };
            match found {
                Ok(new) => {
                    stream = Some(new);
                    resting = false;
                }
                Err(why) => {
                    if pause == LOOK[0] {
                        tracing::warn!("the game stays silent: {why}");
                    }
                    let next = Instant::now() + pause;
                    look = Some((next, (pause * 2).min(LOOK[1])));
                }
            }
        }
        let refill = desk.work();
        let mut wait = refill;
        if let Some(stream) = &stream {
            let rest = if refill.is_some() || desk.has_news() {
                quiet = None;
                false
            } else {
                let since = *quiet.get_or_insert_with(Instant::now);
                let left = REST.saturating_sub(since.elapsed());
                if !resting && !suspended {
                    wait = Some(left);
                }
                left.is_zero()
            };
            let rest = rest || suspended;
            if rest != resting {
                resting = rest;
                if let Err(error) = stream.rest(rest) {
                    tracing::debug!("sound: {error}");
                }
                continue;
            }
            // Nothing is taken out of the rings now.
            if suspended {
                wait = None;
            }
        } else if let Some((at, _)) = look
            && !suspended
            && desk.wants_speakers()
        {
            // Without them the next sound is soon enough.
            wait = Some(at.saturating_duration_since(Instant::now()));
        }
        let first = match wait {
            Some(wait) => messages.recv_timeout(wait),
            None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mut next = match first {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some(message) = next {
            match message {
                Message::Order(Order::Suspend(now)) => suspended = now,
                Message::Order(order) => desk.order(order),
                Message::Lost(number) if number != opened => {}
                Message::Lost(_) => {
                    stream = None;
                    report.set(None);
                    desk.disconnect();
                    look = Some((Instant::now(), LOOK[0]));
                }
                Message::End => return,
            }
            next = messages.try_recv().ok();
        }
    }
}

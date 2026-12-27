use std::fmt;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, PoisonError};
#[cfg(not(target_arch = "wasm32"))]
use std::thread::{Builder, JoinHandle};

use crate::desk::{Desk, Playhead, Read, Shared, Speeches, playhead};
use crate::meter::Levels;
use crate::order::Order;
use crate::output::{Message, Open, Report, Service, Speakers, pretend, real, serve};

/// Whoever does what [`Order`]s say: the real speakers, or something that only writes them down.
pub trait Speaker: Send + Sync + 'static {
    /// Does it, or begins to. It never waits.
    fn order(&mut self, order: Order);

    /// Where the music is; `None` without music, and as long as it was not even begun.
    fn playhead(&self) -> Option<Playhead>;

    /// What is known about the speakers; `None` when there are none.
    fn speakers(&self) -> Option<Speakers> {
        None
    }

    /// How loud it was since this was asked the last time; `None` without speakers.
    fn levels(&self) -> Option<Levels> {
        None
    }

    /// Whether nothing can be heard because the device has no speakers, or has lost them. As soon as
    /// there are some again, this is over.
    fn silent(&self) -> bool {
        false
    }

    /// Whether a sound that [`speaks`](crate::Sound::speaks) is not over yet, from its order on.
    fn speaks(&self) -> bool {
        false
    }
}

impl Speaker for Box<dyn Speaker> {
    fn order(&mut self, order: Order) {
        (**self).order(order);
    }

    fn playhead(&self) -> Option<Playhead> {
        (**self).playhead()
    }

    fn speakers(&self) -> Option<Speakers> {
        (**self).speakers()
    }

    fn levels(&self) -> Option<Levels> {
        (**self).levels()
    }

    fn silent(&self) -> bool {
        (**self).silent()
    }

    fn speaks(&self) -> bool {
        (**self).speaks()
    }
}

/// Plays nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Silence;

impl Speaker for Silence {
    fn order(&mut self, _: Order) {}

    fn playhead(&self) -> Option<Playhead> {
        None
    }
}

/// The speakers of this device. Without any the game goes on in silence, and once there are some
/// the music is heard from then on.
pub struct Audio {
    messages: Sender<Message>,
    place: Shared,
    speeches: Speeches,
    report: Arc<Report>,
    #[cfg(not(target_arch = "wasm32"))]
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("report", &self.report)
            .finish_non_exhaustive()
    }
}

impl Audio {
    /// Takes the speakers that the system uses for everything. `read` gets the files of the game;
    /// it is called on a thread of its own.
    pub fn open(read: Read) -> Self {
        Self::start(read, real)
    }

    /// Takes as long as real speakers and measures the same, but nobody hears anything.
    pub fn pretend(read: Read) -> Self {
        Self::start(read, pretend)
    }

    fn start(read: Read, open: Open) -> Self {
        let (messages, inbox) = channel();
        let place = Shared::default();
        let report = Arc::<Report>::default();
        let speeches = Speeches::default();
        let desk = Desk::new(read, Arc::clone(&place), Arc::clone(&speeches));
        let (lost, told) = (messages.clone(), Arc::clone(&report));
        #[cfg(not(target_arch = "wasm32"))]
        let thread = {
            let work = move || serve(Service::new(desk, lost, told, open), &inbox);
            let thread = Builder::new().name("rowl-audio".to_owned()).spawn(work);
            thread.inspect_err(|error| tracing::warn!("no sound: {error}"))
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(serve(Service::new(desk, lost, told, open), inbox));
        Self {
            messages,
            place,
            speeches,
            report,
            #[cfg(not(target_arch = "wasm32"))]
            thread: thread.ok(),
        }
    }

    /// How often sound came too late since the start: here, and in the system.
    pub fn gaps(&self) -> [u64; 2] {
        [&self.report.numbers.gaps, &self.report.late].map(|count| count.load(Ordering::Relaxed))
    }
}

impl Speaker for Audio {
    fn order(&mut self, order: Order) {
        if matches!(order, Order::Music(..)) {
            // Until the other music begins nobody may take the place of the old one for its.
            *self.place.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        let speaks = matches!(&order, Order::Play(sound) if sound.speaks);
        if speaks {
            // The thread takes it away again when the sound is over.
            self.speeches.fetch_add(1, Ordering::Relaxed);
        }
        if self.messages.send(Message::Order(order)).is_err() && speaks {
            self.speeches.fetch_sub(1, Ordering::Relaxed);
        }
    }

    fn playhead(&self) -> Option<Playhead> {
        playhead(&self.place)
    }

    fn speakers(&self) -> Option<Speakers> {
        self.report.speakers()
    }

    fn levels(&self) -> Option<Levels> {
        let levels = self.report.numbers.levels();
        self.report.speakers().map(|_| levels)
    }

    fn silent(&self) -> bool {
        self.report.silent.load(Ordering::Relaxed)
    }

    fn speaks(&self) -> bool {
        // Without its thread nothing would ever be over.
        #[cfg(target_arch = "wasm32")]
        let works = true;
        #[cfg(not(target_arch = "wasm32"))]
        let works = self.thread.as_ref().is_some_and(|it| !it.is_finished());
        works && self.speeches.load(Ordering::Relaxed) > 0
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::End);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::{Channel, Sound};

    #[test]
    fn a_speech_is_noted_at_once() {
        let (messages, inbox) = channel();
        let (seen, orders) = channel();
        let work = move || {
            while let Ok(Message::Order(order)) = inbox.recv() {
                let _ = seen.send(order);
            }
        };
        let mut audio = Audio {
            messages,
            place: Shared::default(),
            speeches: Speeches::default(),
            report: Arc::default(),
            thread: Some(std::thread::spawn(work)),
        };
        let sound = |speaks| {
            Order::Play(Sound {
                asset: "line".to_owned(),
                channel: Channel::Voice,
                gain: 1.0,
                pitch: 1.0,
                delay: 0.0,
                from: 0.0,
                speaks,
                slot: None,
            })
        };
        // Letters that tick are no speech.
        audio.order(sound(false));
        assert!(!audio.speaks());
        audio.order(sound(true));
        assert!(audio.speaks());
        assert_eq!(
            [orders.recv(), orders.recv()],
            [false, true].map(|speaks| Ok(sound(speaks)))
        );
        // Whoever would tell that it is over is gone.
        audio.messages.send(Message::End).unwrap();
        while orders.recv().is_ok() {}
        while audio.speaks() {
            std::thread::yield_now();
        }
        let before = audio.speeches.load(Ordering::Relaxed);
        audio.order(sound(false));
        audio.order(sound(true));
        assert_eq!(audio.speeches.load(Ordering::Relaxed), before);
    }
}

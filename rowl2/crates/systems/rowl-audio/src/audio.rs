use std::fmt;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, PoisonError};
use std::thread::{Builder, JoinHandle};

use crate::desk::{Desk, Playhead, Read, Shared, playhead};
use crate::order::Order;
use crate::output::{Message, Report, Speakers, serve};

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
    report: Arc<Report>,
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
        let (messages, inbox) = channel();
        let place = Shared::default();
        let report = Arc::<Report>::default();
        let desk = Desk::new(read, Arc::clone(&place));
        let (lost, told) = (messages.clone(), Arc::clone(&report));
        let work = move || serve(desk, &inbox, &lost, &told);
        let thread = Builder::new().name("rowl-audio".to_owned()).spawn(work);
        let thread = thread.inspect_err(|error| tracing::warn!("no sound: {error}"));
        Self {
            messages,
            place,
            report,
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
        let _ = self.messages.send(Message::Order(order));
    }

    fn playhead(&self) -> Option<Playhead> {
        playhead(&self.place)
    }

    fn speakers(&self) -> Option<Speakers> {
        self.report.speakers()
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::End);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

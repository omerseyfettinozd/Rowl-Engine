//! The way of git into the network: libgit2 speaks, `rowl-online` carries.

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use git2::transport::{Service, SmartSubtransport, SmartSubtransportStream, Transport};
use rowl_online::{Counted, Login, OnlineError, Sending, ask, is_same_host};

use crate::ShareError;

/// Told how much of how much went out; and whether it goes on is asked at the same time.
pub(crate) type Told = Arc<dyn Fn(u64, u64) + Send + Sync>;

/// What one way there and back needs.
pub(crate) struct Trip {
    pub login: Option<Login>,
    pub stop: Arc<AtomicBool>,
    pub told: Told,
    /// What is sent waits here, for it may be more than there is memory.
    pub waiting: PathBuf,
    /// Why it did not work: libgit2 keeps only a text.
    pub failure: Mutex<Option<OnlineError>>,
    /// Where the project really is, after the other side said so.
    base: Mutex<Option<String>>,
    /// Where somebody wanted to go. Nobody else gets to know the login.
    home: String,
}

thread_local! {
    static TRIP: RefCell<Option<Arc<Trip>>> = const { RefCell::new(None) };
}

impl Trip {
    pub fn new(
        login: Option<Login>,
        stop: Arc<AtomicBool>,
        told: Told,
        waiting: PathBuf,
        home: String,
    ) -> Self {
        Self {
            login,
            stop,
            told,
            waiting,
            failure: Mutex::default(),
            base: Mutex::default(),
            home,
        }
    }

    pub fn goes_on(&self) -> bool {
        !self.stop.load(Ordering::SeqCst)
    }

    fn fail(&self, error: OnlineError) -> git2::Error {
        let text = error.to_string();
        *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
        git2::Error::from_str(&text)
    }

    /// How they know somebody at this address.
    fn login(&self, address: &str) -> Option<&Login> {
        let known = is_same_host(&self.home, address);
        self.login.as_ref().filter(|_| known)
    }

    fn base(&self) -> Option<String> {
        self.base
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Settings of libgit2 for all of the program; every use of it begins here.
pub(crate) fn begin() -> Result<(), ShareError> {
    static DONE: OnceLock<Result<(), String>> = OnceLock::new();
    let done = DONE.get_or_init(|| set_up().map_err(|error| error.message().to_owned()));
    done.clone().map_err(ShareError::Git)
}

#[allow(unsafe_code)]
fn set_up() -> Result<(), git2::Error> {
    use git2::ConfigLevel::{Global, System, XDG};
    for level in [Global, System, XDG] {
        // SAFETY: this runs once, before anything else of libgit2 does. What somebody set for
        // their own git, such as other addresses, is not meant for the editor.
        unsafe { git2::opts::set_search_path(level, "")? };
    }
    // SAFETY: as above. Projects lie on sticks and shared folders of other owners, and nothing in
    // a repository is run by libgit2.
    unsafe { git2::opts::set_verify_owner_validation(false)? };
    for scheme in ["https", "http"] {
        // SAFETY: as above, so no transport is made meanwhile.
        unsafe { git2::transport::register(scheme, |remote| Transport::smart(remote, true, Way))? };
    }
    Ok(())
}

/// Everything that `work` asks of the network belongs to this trip.
pub(crate) fn on<T>(
    trip: &Arc<Trip>,
    work: impl FnOnce() -> Result<T, git2::Error>,
) -> Result<T, ShareError> {
    struct Back(Option<Arc<Trip>>);
    impl Drop for Back {
        fn drop(&mut self) {
            TRIP.set(self.0.take());
        }
    }
    let _back = Back(TRIP.replace(Some(Arc::clone(trip))));
    work().map_err(|error| {
        let failure = trip
            .failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match failure {
            _ if !trip.goes_on() => ShareError::Stopped,
            Some(failure) => ShareError::Online(failure),
            None => ShareError::Git(error.message().to_owned()),
        }
    })
}

struct Way;

const LIST: &str = "/info/refs?service=";

impl SmartSubtransport for Way {
    fn action(
        &self,
        url: &str,
        action: Service,
    ) -> Result<Box<dyn SmartSubtransportStream>, git2::Error> {
        let trip = TRIP.with_borrow(Clone::clone);
        let trip = trip.ok_or_else(|| git2::Error::from_str("nobody asked for this"))?;
        let service = match action {
            Service::UploadPackLs | Service::UploadPack => "git-upload-pack",
            Service::ReceivePackLs | Service::ReceivePack => "git-receive-pack",
        };
        let url = trip.base().unwrap_or_else(|| url.to_owned());
        let url = url.trim_end_matches('/');
        if matches!(action, Service::UploadPack | Service::ReceivePack) {
            return Ok(Box::new(Exchange {
                address: format!("{url}/{service}"),
                service,
                state: State::Asks(Vec::new()),
                trip,
            }));
        }
        let accept = format!("application/x-{service}-advertisement");
        let answer = ask(
            &format!("{url}{LIST}{service}"),
            &accept,
            trip.login(url),
            None,
        );
        let answer = answer.map_err(|error| trip.fail(error))?;
        if answer.kind != accept {
            return Err(trip.fail(OnlineError::NotFound));
        }
        if let Some((base, _)) = answer.address.split_once(LIST) {
            *trip.base.lock().unwrap_or_else(PoisonError::into_inner) = Some(base.to_owned());
        }
        Ok(Box::new(Listing(answer.body, trip)))
    }

    fn close(&self) -> Result<(), git2::Error> {
        Ok(())
    }
}

struct Listing(Box<dyn Read + Send + Sync>, Arc<Trip>);

impl Read for Listing {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.1.goes_on() {
            true => self.0.read(buf),
            false => Err(io::Error::other("stopped")),
        }
    }
}

impl Write for Listing {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("this only answers"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// So much stays in memory.
const SMALL: usize = 1 << 20;

/// A file that is gone when nobody uses it any more.
struct Waiting {
    file: File,
    path: PathBuf,
}

impl Waiting {
    fn new(trip: &Trip) -> io::Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rowl-send-{}-{number}", std::process::id());
        let path = trip.waiting.join(name);
        let mut options = OpenOptions::new();
        let file = options.read(true).write(true).create(true).truncate(true);
        let file = file.open(&path)?;
        Ok(Self { file, path })
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

enum State {
    Asks(Vec<u8>),
    AsksMuch(Waiting),
    Hears(Box<dyn Read + Send + Sync>),
}

/// One question and its answer: the question is over when the answer is read.
struct Exchange {
    address: String,
    service: &'static str,
    state: State,
    trip: Arc<Trip>,
}

impl Exchange {
    fn send(&mut self) -> io::Result<()> {
        let trip = Arc::clone(&self.trip);
        let (from, length): (Box<dyn Read + '_>, u64) = match &mut self.state {
            State::Hears(_) => return Ok(()),
            State::Asks(bytes) => (Box::new(&bytes[..]), bytes.len() as u64),
            State::AsksMuch(waiting) => {
                let length = waiting.file.stream_position()?;
                waiting.file.rewind()?;
                (Box::new(&waiting.file), length)
            }
        };
        let mut sent = 0;
        let counted = Counted::new(from, |count| {
            sent += count as u64;
            if length > SMALL as u64 {
                (trip.told)(sent, length);
            }
            trip.goes_on()
        });
        let service = self.service;
        let kind = format!("application/x-{service}-request");
        let sending = Sending {
            kind: &kind,
            length,
            from: Box::new(counted),
        };
        let accept = format!("application/x-{service}-result");
        let answer = ask(
            &self.address,
            &accept,
            trip.login(&self.address),
            Some(sending),
        );
        let answer = answer.map_err(|error| io::Error::other(trip.fail(error)))?;
        self.state = State::Hears(answer.body);
        Ok(())
    }
}

impl Read for Exchange {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.send()?;
        let trip = &self.trip;
        match &mut self.state {
            State::Hears(_) if !trip.goes_on() => Err(io::Error::other("stopped")),
            State::Hears(body) => body.read(buf).map_err(|error| {
                let error = OnlineError::Offline(error.to_string());
                io::Error::other(trip.fail(error))
            }),
            _ => Ok(0),
        }
    }
}

impl Write for Exchange {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        if !self.trip.goes_on() {
            return Err(io::Error::other("stopped"));
        }
        if let State::Asks(bytes) = &self.state
            && bytes.len() + part.len() > SMALL
        {
            let mut waiting = Waiting::new(&self.trip)?;
            waiting.file.write_all(bytes)?;
            self.state = State::AsksMuch(waiting);
        }
        match &mut self.state {
            State::Asks(bytes) => bytes.extend_from_slice(part),
            State::AsksMuch(waiting) => waiting.file.write_all(part)?,
            State::Hears(_) => return Err(io::Error::other("this was sent already")),
        }
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

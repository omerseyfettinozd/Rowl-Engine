use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use git2::{
    AutotagOption, Commit, Direction, ErrorCode, FetchOptions, Oid, PushOptions, Remote,
    RemoteCallbacks, Repository, RepositoryInitOptions, RepositoryOpenFlags, Signature, Sort,
};
use rowl_online::{Login, is_safe};
use serde::Serialize;
use serde_json::Value as Json;

use crate::ShareError;
use crate::error::Git;
use crate::merge::{Answers, Conflict};
use crate::tree::{PROJECT, State, Together, read, together, understood};
use crate::wire::{self, Trip};

const REMOTE: &str = "origin";
/// Git wants an address of everybody; nobody has to give theirs away.
const MAIL: &str = "rowl@localhost";
/// Begins what the editor writes when nobody said anything.
const UNSAID: &str = "Rowl: ";
const IGNORED: &str = "/.rowl/\n.rowl-tmp-*\n.DS_Store\nThumbs.db\ndesktop.ini\n";
/// More is never told at once.
const MANY: usize = 1000;

/// How far it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Looks at the files here.
    Looks(usize),
    /// Gets so many of so many things.
    Takes(u64, u64),
    /// Sends so many of so many bytes.
    Sends(u64, u64),
}

/// Somebody who asks for something, and what they want to hear meanwhile.
#[derive(Clone)]
pub struct Journey {
    /// What the others see.
    pub who: String,
    /// How the common place knows them.
    pub login: Option<Login>,
    /// Ends it from another thread.
    pub stop: Arc<AtomicBool>,
    /// Is told how far it is.
    pub told: Arc<dyn Fn(Told) + Send + Sync>,
}

impl fmt::Debug for Journey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Journey").finish_non_exhaustive()
    }
}

impl Journey {
    fn goes_on(&self) -> bool {
        !self.stop.load(Ordering::SeqCst)
    }

    fn trip(&self, shared: &Shared) -> Arc<Trip> {
        let told = Arc::clone(&self.told);
        let told = move |done, all| told(Told::Sends(done, all));
        Arc::new(Trip::new(
            self.login.clone(),
            Arc::clone(&self.stop),
            Arc::new(told),
            shared.repo.path().to_owned(),
            shared.address().unwrap_or_default(),
        ))
    }

    fn signature(&self) -> Result<Signature<'static>, ShareError> {
        let known = |c: &char| !c.is_control() && !matches!(c, '<' | '>');
        let who: String = self.who.chars().filter(known).collect();
        let who = Some(who.trim()).filter(|who| !who.is_empty());
        Signature::now(who.unwrap_or("?"), MAIL).git()
    }
}

/// Something that somebody gave to the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Exchange {
    /// Who.
    pub who: String,
    /// When, in seconds since 1970.
    pub when: i64,
    /// What they said about it; may be empty.
    pub note: String,
    /// How many files it changed.
    pub files: usize,
    /// Whether the others can have it already.
    pub is_sent: bool,
}

/// What came of [`Shared::take`].
#[derive(Debug, Default)]
pub struct Taken {
    /// What has to be decided first; then nothing else happened.
    pub conflicts: Vec<Conflict>,
    /// The content of the other side for each conflict about a file that is no text.
    pub others: BTreeMap<String, Vec<u8>>,
    /// What to write into the project; `None` takes a file away.
    pub writes: BTreeMap<String, Option<Vec<u8>>>,
    /// Who did that, or what the conflicts are about.
    pub from: Vec<String>,
    then: Option<Oid>,
}

/// A project with a common place.
pub struct Shared {
    repo: Repository,
    folder: PathBuf,
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared").finish_non_exhaustive()
    }
}

/// What people copy out of a browser or get told, as an address that can be asked.
pub fn address_of(text: &str) -> Result<String, ShareError> {
    let text = text.trim().trim_matches('"');
    let bad = || ShareError::Address(text.to_owned());
    if text.chars().any(char::is_control) {
        return Err(bad());
    }
    if Path::new(text).is_absolute() {
        return Ok(text.to_owned());
    }
    let other = text.strip_prefix("ssh://git@");
    let other = other.or_else(|| text.strip_prefix("git@"));
    let text = match (other, text.split_once("://")) {
        (Some(other), _) => {
            let (host, path) = other.split_once([':', '/']).ok_or_else(bad)?;
            format!("https://{host}/{path}")
        }
        (None, Some(_)) => text.to_owned(),
        (None, None) if text.contains('.') && text.contains('/') => format!("https://{text}"),
        (None, None) => return Err(bad()),
    };
    let (scheme, rest) = text.split_once("://").ok_or_else(bad)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/').ok_or_else(bad)?;
    // A secret in an address would be written into the project.
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let path = path.trim_matches('/');
    let path = match host {
        // Whatever page of the project it was.
        "github.com" => path.splitn(3, '/').take(2).collect::<Vec<_>>().join("/"),
        _ => path.split("/-/").next().unwrap_or(path).to_owned(),
    };
    let address = format!("{scheme}://{host}/{path}");
    match !path.is_empty() && is_safe(&address) {
        true => Ok(address),
        false => Err(bad()),
    }
}

/// A folder that several people get to is a common place, too.
fn set_up(place: &Path) -> Result<(), ShareError> {
    let bad = || ShareError::Address(place.to_string_lossy().into_owned());
    if let Ok(repo) = Repository::open(place) {
        // Nobody can send into the folder that somebody else works in.
        return repo.is_bare().then_some(()).ok_or_else(bad);
    }
    if fs::read_dir(place).map_err(|_| bad())?.next().is_some() {
        return Err(bad());
    }
    let mut options = RepositoryInitOptions::new();
    options
        .bare(true)
        .external_template(false)
        .initial_head("main")
        .git()?;
    Repository::init_opts(place, &options).git()?;
    Ok(())
}

fn begin(folder: &Path, address: &str) -> Result<Repository, ShareError> {
    let mut options = RepositoryInitOptions::new();
    options
        .external_template(false)
        .no_reinit(true)
        .initial_head("main")
        .git()?;
    let repo = Repository::init_opts(folder, &options).git()?;
    repo.remote(REMOTE, address).git()?;
    Ok(repo)
}

fn ignore(folder: &Path) -> Result<(), ShareError> {
    let file = folder.join(".gitignore");
    match fs::exists(&file)? {
        true => Ok(()),
        false => Ok(fs::write(file, IGNORED)?),
    }
}

/// `None` if there is none.
fn found<T>(result: Result<T, git2::Error>) -> Result<Option<T>, ShareError> {
    match result {
        Ok(one) => Ok(Some(one)),
        Err(error) if matches!(error.code(), ErrorCode::NotFound | ErrorCode::UnbornBranch) => {
            Ok(None)
        }
        Err(error) => Err(error).git(),
    }
}

fn project_id(repo: &Repository, state: &State) -> Result<Option<(String, String)>, ShareError> {
    let Some(id) = state.files.get(PROJECT) else {
        return Ok(None);
    };
    let bytes = read(repo, *id)?;
    understood(PROJECT, &bytes)?;
    let json: Json = serde_json::from_slice(&bytes).unwrap_or_default();
    let text = |name: &str| json[name].as_str().unwrap_or_default().to_owned();
    Ok(Some((text("id"), text("name"))))
}

impl Shared {
    /// The project in this folder, if it has a repository.
    pub fn open(folder: &Path) -> Result<Option<Self>, ShareError> {
        wire::begin()?;
        let none: [&Path; 0] = [];
        let repo = Repository::open_ext(folder, RepositoryOpenFlags::NO_SEARCH, none);
        Ok(found(repo)?.map(|repo| Self {
            repo,
            folder: folder.to_owned(),
        }))
    }

    /// Says where the common place of a project is. Nothing is sent yet.
    pub fn begin(folder: &Path, address: &str) -> Result<Self, ShareError> {
        let address = address_of(address)?;
        let shared = Self::open(folder)?;
        if Path::new(&address).is_absolute() {
            set_up(Path::new(&address))?;
        }
        let repo = match shared {
            Some(shared) => {
                match found(shared.repo.find_remote(REMOTE))? {
                    Some(_) => shared.repo.remote_set_url(REMOTE, &address).git()?,
                    None => drop(shared.repo.remote(REMOTE, &address).git()?),
                }
                // A project may come with settings of its own.
                found(shared.repo.remote_set_pushurl(REMOTE, None))?;
                // What is known of another place is not true of this one.
                for known in shared
                    .repo
                    .references_glob(&format!("refs/remotes/{REMOTE}/*"))
                    .git()?
                {
                    known.git()?.delete().git()?;
                }
                shared.repo
            }
            None => {
                if let Some(other) = is_inside(folder) {
                    return Err(ShareError::Inside(other));
                }
                begin(folder, &address)?
            }
        };
        ignore(folder)?;
        Ok(Self {
            repo,
            folder: folder.to_owned(),
        })
    }

    /// Where the common place is.
    pub fn address(&self) -> Option<String> {
        let remote = self.repo.find_remote(REMOTE).ok()?;
        remote.url().ok().map(str::to_owned)
    }

    /// Forgets the common place. Nothing is lost here or there.
    pub fn end(&self) -> Result<(), ShareError> {
        found(self.repo.remote_delete(REMOTE)).map(|_| ())
    }

    fn branch(&self) -> String {
        let head = self.repo.find_reference("HEAD").ok();
        let name = head.and_then(|head| Some(head.symbolic_target().ok()??.to_owned()));
        let name = name.and_then(|name| Some(name.strip_prefix("refs/heads/")?.to_owned()));
        name.unwrap_or_else(|| "main".to_owned())
    }

    fn head(&self) -> Result<Option<Oid>, ShareError> {
        if self.repo.head_detached().git()? {
            let why = "somebody looks at an old state with git (detached HEAD)";
            return Err(ShareError::Git(why.to_owned()));
        }
        found(self.repo.refname_to_id("HEAD"))
    }

    fn theirs(&self) -> Result<Option<Oid>, ShareError> {
        let name = format!("refs/remotes/{REMOTE}/{}", self.branch());
        found(self.repo.refname_to_id(&name))
    }

    fn state(&self, commit: Option<Oid>) -> Result<State, ShareError> {
        commit.map_or_else(|| Ok(State::default()), |one| State::of(&self.repo, one))
    }

    fn look(&self, before: &State, journey: Option<&Journey>) -> Result<State, ShareError> {
        let count = RefCell::new(0);
        let goes_on = |_: &str| {
            *count.borrow_mut() += 1;
            journey.is_none_or(|journey| {
                (journey.told)(Told::Looks(*count.borrow()));
                journey.goes_on()
            })
        };
        State::on_disk(&self.repo, &self.folder, before, &goes_on)
    }

    /// Reads what is new in the folder, so that [`Shared::take`] is quick afterwards.
    pub fn prepare(&self, journey: &Journey) -> Result<(), ShareError> {
        let before = self.state(self.head()?)?;
        let now = self.look(&before, Some(journey))?;
        now.keep(&self.repo)
    }

    /// How many files are not as they were at the last exchange, and how many exchanges the
    /// others did not get yet.
    pub fn waiting(&self) -> Result<(usize, usize), ShareError> {
        let head = self.head()?;
        let before = self.state(head)?;
        let now = self.look(&before, None)?;
        now.keep(&self.repo)?;
        let files = before.files.keys().chain(now.files.keys());
        let files: BTreeSet<_> = files
            .filter(|path| before.files.get(*path) != now.files.get(*path))
            .collect();
        let sent = match (head, self.theirs()?) {
            (None, _) => 0,
            (Some(head), Some(theirs)) => self.repo.graph_ahead_behind(head, theirs).git()?.0,
            (Some(head), None) => {
                let mut walk = self.repo.revwalk().git()?;
                walk.push(head).git()?;
                walk.count()
            }
        };
        Ok((files.len(), sent))
    }

    fn remote(&self) -> Result<Remote<'_>, ShareError> {
        found(self.repo.find_remote(REMOTE))?.ok_or(ShareError::NoPlace)
    }

    /// Gets what the others sent. The project is not changed by that.
    pub fn fetch(&self, journey: &Journey) -> Result<(), ShareError> {
        let mut remote = self.remote()?;
        let trip = journey.trip(self);
        wire::on(&trip, || remote.connect(Direction::Fetch))?;
        let own = self.branch();
        let mut there = BTreeSet::new();
        for one in remote.list().git()? {
            let name = one.name();
            there.extend(name.strip_prefix("refs/heads/").map(str::to_owned));
        }
        let usual = remote.default_branch().ok();
        let usual = usual.and_then(|name| name.as_str().ok().map(str::to_owned));
        let usual = usual.and_then(|name| name.strip_prefix("refs/heads/").map(str::to_owned));
        let branch = match (
            there.contains(&own),
            usual.or_else(|| there.first().cloned()),
        ) {
            (false, Some(usual)) => usual,
            _ => own.clone(),
        };
        if branch != own {
            let name = format!("refs/heads/{branch}");
            let head = self.head()?;
            // What somebody else wrote there with git is not ours to drop.
            if let Some(other) = found(self.repo.refname_to_id(&name))? {
                let is_ours = match head {
                    Some(head) => {
                        other == head || self.repo.graph_descendant_of(head, other).git()?
                    }
                    None => false,
                };
                if !is_ours {
                    return Err(ShareError::Git(format!("{branch} is used otherwise here")));
                }
            }
            if let Some(head) = head {
                self.repo
                    .reference(&name, head, true, "the branch of the others")
                    .git()?;
            }
            self.repo.set_head(&name).git()?;
        }
        if !there.contains(&branch) {
            return Ok(());
        }
        let mut callbacks = RemoteCallbacks::new();
        callbacks.transfer_progress(|now| {
            let done = (now.received_objects() + now.indexed_deltas()) as u64;
            let all = (now.total_objects() + now.total_deltas()) as u64;
            (journey.told)(Told::Takes(done, all));
            journey.goes_on()
        });
        let mut options = FetchOptions::new();
        options
            .remote_callbacks(callbacks)
            .download_tags(AutotagOption::None);
        let what = format!("+refs/heads/{branch}:refs/remotes/{REMOTE}/{branch}");
        wire::on(&trip, || remote.fetch(&[&what], Some(&mut options), None))
    }

    fn commit(
        &self,
        journey: &Journey,
        note: &str,
        state: &State,
        parents: &[Oid],
    ) -> Result<Oid, ShareError> {
        let tree = self.repo.find_tree(state.write(&self.repo)?).git()?;
        let parents = parents.iter().map(|one| self.repo.find_commit(*one));
        let parents = parents.collect::<Result<Vec<_>, _>>().git()?;
        let who = journey.signature()?;
        let all: Vec<_> = parents.iter().collect();
        self.repo.commit(None, &who, &who, note, &tree, &all).git()
    }

    /// Who took something first has what they did written down already, but without a word. Now
    /// they said what it was, and nobody else has it yet.
    fn say(&self, head: Option<Oid>, note: &str) -> Result<Option<Oid>, ShareError> {
        let Some(at) = head.filter(|_| !note.is_empty()) else {
            return Ok(head);
        };
        let is_unsaid = |one: &Commit<'_>| one.message_bytes().starts_with(UNSAID.as_bytes());
        // Below what only brought both together, as often as somebody took something.
        let mut own = self.repo.find_commit(at).git()?;
        let mut above = Vec::new();
        while own.parent_count() == 2 && is_unsaid(&own) {
            let below = own.parent(0).git()?;
            above.push(std::mem::replace(&mut own, below));
        }
        let is_sent = match self.theirs()? {
            Some(theirs) => {
                theirs == own.id() || self.repo.graph_descendant_of(theirs, own.id()).git()?
            }
            None => false,
        };
        if is_sent || own.parent_count() > 1 || !is_unsaid(&own) {
            return Ok(head);
        }
        let mut now = own.amend(None, None, None, None, Some(note), None).git()?;
        for one in above.iter().rev() {
            let (first, second) = (self.repo.find_commit(now).git()?, one.parent(1).git()?);
            let (author, by) = (one.author(), one.committer());
            let said = one.message().unwrap_or(UNSAID);
            now = self
                .repo
                .commit(
                    None,
                    &author,
                    &by,
                    said,
                    &one.tree().git()?,
                    &[&first, &second],
                )
                .git()?;
        }
        self.go_to(now)?;
        Ok(Some(now))
    }

    fn go_to(&self, commit: Oid) -> Result<(), ShareError> {
        let name = format!("refs/heads/{}", self.branch());
        self.repo.reference(&name, commit, true, "rowl").git()?;
        // Somebody else may have looked at something else.
        self.repo.set_head(&name).git()?;
        Ok(())
    }

    /// Writes down what is here and brings it together with what [`Shared::fetch`] got. Nobody
    /// may write into the project meanwhile. After `writes` is written, [`Shared::settle`] ends it.
    pub fn take(
        &self,
        journey: &Journey,
        note: &str,
        answers: &Answers,
    ) -> Result<Taken, ShareError> {
        let head = self.head()?;
        let before = self.state(head)?;
        let mine = self.look(&before, Some(journey))?;
        let head = match mine == before {
            true => self.say(head, note.trim())?,
            false => {
                let files = before
                    .files
                    .iter()
                    .filter(|(path, id)| mine.files.get(*path) != Some(id));
                let files = files.count()
                    + mine
                        .files
                        .keys()
                        .filter(|path| !before.files.contains_key(*path))
                        .count();
                let note = match note.trim() {
                    "" => format!("{UNSAID}{files} files"),
                    note => note.to_owned(),
                };
                let parents: Vec<_> = head.into_iter().collect();
                let commit = self.commit(journey, &note, &mine, &parents)?;
                self.go_to(commit)?;
                Some(commit)
            }
        };
        mine.keep(&self.repo)?;
        let Some(theirs_at) = self.theirs()? else {
            return Ok(Taken::default());
        };
        let is_known = |head| {
            Ok::<_, ShareError>(
                head == theirs_at || self.repo.graph_descendant_of(head, theirs_at).git()?,
            )
        };
        if head.map(is_known).transpose()? == Some(true) {
            return Ok(Taken::default());
        }
        let theirs = State::of(&self.repo, theirs_at)?;
        let base_at = head.map(|head| found(self.repo.merge_base(head, theirs_at)));
        let base_at = base_at.transpose()?.flatten();
        if base_at.is_none() {
            let there = project_id(&self.repo, &theirs)?;
            let here = project_id(&self.repo, &mine)?;
            if let (Some(there), Some(here)) = (there, here)
                && there.0 != here.0
            {
                return Err(ShareError::Other(there.1));
            }
        }
        let base = self.state(base_at)?;
        let Together {
            state,
            conflicts,
            others,
        } = together(&self.repo, &base, &mine, &theirs, answers)?;
        if !conflicts.is_empty() {
            let mut data = BTreeMap::new();
            for one in conflicts.iter().filter(|one| one.is_data) {
                if let Some(id) = others.get(&one.key) {
                    data.insert(one.key.clone(), read(&self.repo, *id)?);
                }
            }
            return Ok(Taken {
                conflicts,
                others: data,
                from: self.names(theirs_at, head)?,
                ..Taken::default()
            });
        }
        let mut writes = BTreeMap::new();
        for path in mine.files.keys().chain(state.files.keys()) {
            let [before, after] = [&mine, &state].map(|side| side.files.get(path));
            if before != after {
                writes.insert(
                    path.clone(),
                    after.map(|id| read(&self.repo, *id)).transpose()?,
                );
            }
        }
        for (path, bytes) in &writes {
            understood(path, bytes.as_deref().unwrap_or_default())?;
        }
        let then = match head {
            Some(head) if base_at != Some(head) => self.commit(
                journey,
                &format!("{UNSAID}together"),
                &state,
                &[head, theirs_at],
            )?,
            _ => theirs_at,
        };
        Ok(Taken {
            writes,
            from: self.names(theirs_at, head)?,
            then: Some(then),
            ..Taken::default()
        })
    }

    /// Who did what is in `there` and not in `here`.
    fn names(&self, there: Oid, here: Option<Oid>) -> Result<Vec<String>, ShareError> {
        let mut walk = self.repo.revwalk().git()?;
        walk.push(there).git()?;
        if let Some(here) = here {
            walk.hide(here).git()?;
        }
        let mut names = BTreeSet::new();
        for id in walk.take(MANY) {
            let commit = self.repo.find_commit(id.git()?).git()?;
            if commit.parent_count() < 2 {
                names.insert(String::from_utf8_lossy(commit.author().name_bytes()).into_owned());
            }
        }
        Ok(names.into_iter().collect())
    }

    /// What [`Shared::take`] gave is in the project now.
    pub fn settle(&self, taken: &Taken) -> Result<(), ShareError> {
        let Some(then) = taken.then else {
            return Ok(());
        };
        self.go_to(then)?;
        State::of(&self.repo, then)?.keep(&self.repo)
    }

    /// Gives the others what is written down here; `false` if somebody else was faster and that
    /// has to be taken first.
    pub fn send(&self, journey: &Journey) -> Result<bool, ShareError> {
        let mut remote = self.remote()?;
        let Some(head) = self.head()? else {
            return Err(ShareError::NoProject);
        };
        if self.theirs()? == Some(head) {
            return Ok(true);
        }
        let branch = self.branch();
        let trip = journey.trip(self);
        let (refused, said) = (RefCell::new(None), RefCell::new(String::new()));
        let mut callbacks = RemoteCallbacks::new();
        callbacks.push_update_reference(|_, status| {
            *refused.borrow_mut() = status.map(str::to_owned);
            Ok(())
        });
        callbacks.sideband_progress(|text| {
            let mut said = said.borrow_mut();
            if said.len() < MANY * 10 {
                said.push_str(&String::from_utf8_lossy(text));
            }
            journey.goes_on()
        });
        let mut options = PushOptions::new();
        options.remote_callbacks(callbacks);
        let what = format!("refs/heads/{branch}:refs/heads/{branch}");
        let done = wire::on(&trip, || match remote.push(&[&what], Some(&mut options)) {
            Err(error) if error.code() == ErrorCode::NotFastForward => Ok(false),
            done => done.map(|()| true),
        });
        drop(options);
        if !done? {
            return Ok(false);
        }
        if let Some(why) = refused.into_inner() {
            let late = ["fast-forward", "fetch first", "lock", "stale"];
            if late.iter().any(|one| why.contains(one)) {
                return Ok(false);
            }
            let said = said.into_inner();
            let said = said.lines().map(str::trim).filter(|line| !line.is_empty());
            let said: Vec<_> = said.take(20).collect();
            return Err(ShareError::Rejected(match said.is_empty() {
                true => why,
                false => format!("{why}\n{}", said.join("\n")),
            }));
        }
        let name = format!("refs/remotes/{REMOTE}/{branch}");
        self.repo.reference(&name, head, true, "sent").git()?;
        Ok(true)
    }

    /// The last exchanges, newest first.
    pub fn exchanges(&self, count: usize) -> Result<Vec<Exchange>, ShareError> {
        self.between(self.head()?, None, count)
    }

    /// What the others sent, as [`Shared::fetch`] got it, and is not here yet; newest first.
    pub fn coming(&self, count: usize) -> Result<Vec<Exchange>, ShareError> {
        self.between(self.theirs()?, self.head()?, count)
    }

    /// The exchanges up to `last` that are not a part of `known`.
    fn between(
        &self,
        last: Option<Oid>,
        known: Option<Oid>,
        count: usize,
    ) -> Result<Vec<Exchange>, ShareError> {
        let Some(last) = last else {
            return Ok(Vec::new());
        };
        let mut walk = self.repo.revwalk().git()?;
        walk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL).git()?;
        walk.push(last).git()?;
        if let Some(known) = known {
            walk.hide(known).git()?;
        }
        let theirs = self.theirs()?;
        let mut all = Vec::new();
        for id in walk {
            let id = id.git()?;
            let commit = self.repo.find_commit(id).git()?;
            // Bringing together is not something that somebody did.
            if commit.parent_count() > 1 {
                continue;
            }
            let before = commit
                .parents()
                .next()
                .map(|one| one.tree())
                .transpose()
                .git()?;
            let now = commit.tree().git()?;
            let files = self
                .repo
                .diff_tree_to_tree(before.as_ref(), Some(&now), None)
                .git()?;
            let note = String::from_utf8_lossy(commit.message_bytes())
                .trim()
                .to_owned();
            let is_sent = match theirs {
                Some(theirs) => theirs == id || self.repo.graph_descendant_of(theirs, id).git()?,
                None => false,
            };
            all.push(Exchange {
                who: String::from_utf8_lossy(commit.author().name_bytes()).into_owned(),
                when: commit.time().seconds(),
                note: if note.starts_with(UNSAID) {
                    String::new()
                } else {
                    note
                },
                files: files.deltas().len(),
                is_sent,
            });
            if all.len() == count {
                break;
            }
        }
        Ok(all)
    }
}

/// The folder of a repository that this one is a part of.
fn is_inside(folder: &Path) -> Option<String> {
    let folder = folder.canonicalize().ok()?;
    let above = Repository::discover(folder.parent()?).ok()?;
    let root = above.workdir()?.canonicalize().ok()?;
    let part = folder.strip_prefix(&root).ok()?;
    let tree = above.head().ok()?.peel_to_tree().ok()?;
    // Somebody may keep all of their home in one, but not this.
    tree.get_path(part).ok()?;
    Some(root.to_string_lossy().into_owned())
}

/// Brings a project from a common place into a folder that is empty or not there yet.
pub fn get(address: &str, folder: &Path, journey: &Journey) -> Result<(), ShareError> {
    wire::begin()?;
    let address = address_of(address)?;
    let full = || ShareError::Full(folder.to_string_lossy().into_owned());
    match fs::read_dir(folder) {
        Ok(mut inside) => {
            if inside.next().is_some() {
                return Err(full());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(full()),
    }
    let above = folder.parent().ok_or_else(full)?;
    fs::create_dir_all(above)?;
    let waiting = above.join(format!(".rowl-tmp-get-{}", std::process::id()));
    fs::create_dir(&waiting)?;
    let done = fill(&address, &waiting, journey).and_then(|()| {
        if fs::exists(folder)? {
            fs::remove_dir(folder)?;
        }
        Ok(fs::rename(&waiting, folder)?)
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(&waiting);
    }
    done
}

fn fill(address: &str, folder: &Path, journey: &Journey) -> Result<(), ShareError> {
    let shared = Shared {
        repo: begin(folder, address)?,
        folder: folder.to_owned(),
    };
    shared.fetch(journey)?;
    let theirs = shared.theirs()?.ok_or(ShareError::NoProject)?;
    let state = State::of(&shared.repo, theirs)?;
    project_id(&shared.repo, &state)?.ok_or(ShareError::NoProject)?;
    for (path, id) in &state.files {
        if !journey.goes_on() {
            return Err(ShareError::Stopped);
        }
        let file = folder.join(path);
        if let Some(inside) = file.parent() {
            fs::create_dir_all(inside)?;
        }
        fs::write(file, shared.repo.find_blob(*id).git()?.content())?;
    }
    shared.go_to(theirs)?;
    ignore(folder)?;
    state.keep(&shared.repo)
}

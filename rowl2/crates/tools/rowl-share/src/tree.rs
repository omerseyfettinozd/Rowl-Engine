//! All files of a project at one moment.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File, Metadata};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use git2::{FileMode, Index, IndexEntry, IndexTime, ObjectType, Oid, Repository, TreeWalkMode};
use rowl_platform::RelPath;
use rowl_schema::{DocError, ProjectFile, kind_of_path};

use crate::ShareError;
use crate::error::Git;
use crate::merge::{Answers, Conflict, bring, own_id};

pub(crate) const PROJECT: &str = "project.rowl.json";

#[derive(Clone, Debug, Default)]
pub(crate) struct State {
    /// What the project is made of.
    pub files: BTreeMap<String, Oid>,
    /// What only git users have, such as links: it stays as it is.
    rest: BTreeMap<String, (Oid, u32)>,
    /// The time and the size that a file had before it was read. Who writes meanwhile is read again.
    seen: BTreeMap<String, (IndexTime, u32)>,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        self.files == other.files && self.rest == other.rest
    }
}

/// Whether the editor may write this and gives it to others.
fn is_ours(path: &str) -> bool {
    let junk = ["Thumbs.db", ".DS_Store", "desktop.ini"];
    // On many devices `.ROWL` is the same folder.
    let lower = path.to_ascii_lowercase();
    let is_other =
        |part: &str| part == ".git" || part.starts_with("git~") || part.starts_with(".rowl-tmp-");
    RelPath::new(path).is_ok()
        && lower.split('/').next() != Some(".rowl")
        && !lower.split('/').any(is_other)
        && !path.split('/').any(|part| junk.contains(&part))
}

fn time_of(about: &Metadata) -> IndexTime {
    let since = about.modified().ok();
    let since = since.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    // Something that was written just now may be written once more within the same moment.
    let old = |since: &Duration| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        now.is_ok_and(|now| now.saturating_sub(*since) > Duration::from_secs(3))
    };
    let since = since.filter(old).unwrap_or_default();
    IndexTime::new(since.as_secs() as i32, since.subsec_nanos())
}

fn size_of(about: &Metadata) -> u32 {
    about.len() as u32
}

/// What was read of the disk before, by path: its time, its size and its content.
type Known = BTreeMap<Vec<u8>, (IndexTime, u32, Oid)>;

fn known(repo: &Repository) -> Known {
    let Ok(index) = repo.index() else {
        return Known::new();
    };
    let entries = index.iter().filter(|entry| entry.mtime.seconds() != 0);
    entries
        .map(|entry| (entry.path, (entry.mtime, entry.file_size, entry.id)))
        .collect()
}

fn entry(path: &str, id: Oid, mode: u32) -> IndexEntry {
    IndexEntry {
        ctime: IndexTime::new(0, 0),
        mtime: IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: 0,
        id,
        flags: 0,
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    }
}

impl State {
    pub fn of(repo: &Repository, commit: Oid) -> Result<Self, ShareError> {
        let mut state = Self::default();
        let tree = repo.find_commit(commit).git()?.tree().git()?;
        tree.walk(TreeWalkMode::PreOrder, |folder, entry| {
            if entry.kind() == Some(ObjectType::Tree) {
                return 0;
            }
            let Ok(name) = entry.name() else {
                return 0;
            };
            let path = format!("{folder}{name}");
            let mode = entry.filemode();
            let is_file =
                entry.kind() == Some(ObjectType::Blob) && mode != i32::from(FileMode::Link);
            match is_file && is_ours(&path) {
                true => drop(state.files.insert(path, entry.id())),
                false => drop(state.rest.insert(path, (entry.id(), mode as u32))),
            }
            0
        })
        .git()?;
        Ok(state)
    }

    /// Reads the folder. What did not change since the last time is only looked at.
    pub fn on_disk(
        repo: &Repository,
        folder: &Path,
        before: &Self,
        goes_on: &dyn Fn(&str) -> bool,
    ) -> Result<Self, ShareError> {
        let known = known(repo);
        let mut state = Self {
            files: BTreeMap::new(),
            rest: before.rest.clone(),
            seen: BTreeMap::new(),
        };
        let mut folders = vec![String::new()];
        while let Some(inside) = folders.pop() {
            for one in fs::read_dir(folder.join(&inside))? {
                let one = one?;
                // What has another name is nothing that the editor knows.
                let Ok(name) = one.file_name().into_string() else {
                    continue;
                };
                let path = match inside.is_empty() {
                    true => name,
                    false => format!("{inside}/{name}"),
                };
                let kind = one.file_type()?;
                if !is_ours(&path) || kind.is_symlink() {
                    continue;
                }
                // What the others have already is not gone because somebody ignores it now.
                let is_known = before.files.contains_key(&path) || has_inside(&before.files, &path);
                if !is_known && repo.is_path_ignored(&path).git()? {
                    continue;
                }
                if kind.is_dir() {
                    // The project of somebody else in this one is a matter of git.
                    let mode = state.rest.get(&path).map(|one| one.1);
                    if mode != Some(u32::from(FileMode::Commit)) {
                        state.rest.remove(&path);
                        folders.push(path);
                    }
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                if !goes_on(&path) {
                    return Err(ShareError::Stopped);
                }
                let about = match one.metadata() {
                    Ok(about) => about,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(error.into()),
                };
                let seen = (time_of(&about), size_of(&about));
                let same = known.get(path.as_bytes()).filter(|(time, size, id)| {
                    (*time, *size) == seen && repo.odb().is_ok_and(|odb| odb.exists(*id))
                });
                let id = match same {
                    Some((_, _, id)) => *id,
                    None => {
                        let mut from = match File::open(one.path()) {
                            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                            from => from?,
                        };
                        let mut to = repo.blob_writer(None).git()?;
                        io::copy(&mut from, &mut to)?;
                        to.commit().git()?
                    }
                };
                state.rest.remove(&path);
                state.seen.insert(path.clone(), seen);
                state.files.insert(path, id);
            }
        }
        Ok(state)
    }

    pub fn write(&self, repo: &Repository) -> Result<Oid, ShareError> {
        let mut index = Index::new().git()?;
        for entry in self.entries() {
            index.add(&entry).git()?;
        }
        index.write_tree_to(repo).git()
    }

    fn entries(&self) -> impl Iterator<Item = IndexEntry> + '_ {
        let mode = u32::from(FileMode::Blob);
        let files = self
            .files
            .iter()
            .map(move |(path, id)| entry(path, *id, mode));
        let rest = self.rest.iter();
        files.chain(rest.map(|(path, (id, mode))| entry(path, *id, *mode)))
    }

    /// Tells git and the next [`State::on_disk`] what is on the disk.
    pub fn keep(&self, repo: &Repository) -> Result<(), ShareError> {
        let known = known(repo);
        let mut index = repo.index().git()?;
        index.clear().git()?;
        for mut entry in self.entries() {
            let path = str::from_utf8(&entry.path).unwrap_or_default();
            let before = known.get(&entry.path).filter(|one| one.2 == entry.id);
            let seen = self.seen.get(path).copied();
            if let Some(seen) = seen.or_else(|| before.map(|one| (one.0, one.1))) {
                (entry.mtime, entry.file_size) = seen;
            }
            index.add(&entry).git()?;
        }
        index.write().git()
    }
}

pub(crate) fn read(repo: &Repository, id: Oid) -> Result<Vec<u8>, ShareError> {
    Ok(repo.find_blob(id).git()?.content().to_vec())
}

/// Whether what somebody else wrote is understood here.
pub(crate) fn understood(path: &str, bytes: &[u8]) -> Result<(), ShareError> {
    let read = kind_of_path(path).map(|kind| ProjectFile::from_json(kind, bytes));
    match read {
        Some(Err(DocError::NewerVersion { .. })) => Err(ShareError::Newer(path.to_owned())),
        _ => Ok(()),
    }
}

#[derive(Debug)]
pub(crate) struct Together {
    pub state: State,
    pub conflicts: Vec<Conflict>,
    /// The content of the other side for each conflict about a whole file.
    pub others: BTreeMap<String, Oid>,
}

/// Whether this is a folder with files.
fn has_inside(files: &BTreeMap<String, Oid>, path: &str) -> bool {
    let inside = format!("{path}/");
    let mut next = files.range(inside.clone()..);
    next.next().is_some_and(|(one, _)| one.starts_with(&inside))
}

fn is_used(files: &BTreeMap<String, Oid>, path: &str) -> bool {
    files.contains_key(path) || has_inside(files, path)
}

/// A name that nobody uses: `chapters/a/hill.scene.json` becomes `chapters/a/hill-2.scene.json`.
fn free(path: &str, used: &BTreeMap<String, Oid>) -> String {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, end) = name.split_once('.').unwrap_or((name, ""));
    let dot = if end.is_empty() { "" } else { "." };
    let slash = if folder.is_empty() { "" } else { "/" };
    let names = (2..).map(|number| format!("{folder}{slash}{stem}-{number}{dot}{end}"));
    let mut names = names.filter(|name| !is_used(used, name));
    names.next().unwrap_or_else(|| path.to_owned())
}

fn of_three<T: Clone + PartialEq>(base: &T, mine: &T, theirs: &T) -> T {
    match base == mine {
        true => theirs.clone(),
        false => mine.clone(),
    }
}

/// What one side has of the things that are not the same everywhere, with the name of the file.
type Things = BTreeMap<String, (String, Oid)>;

/// The id that each file of a side tells, if it does.
type Ids = Vec<(Option<String>, String, Oid)>;

fn ids(repo: &Repository, side: &State, paths: &BTreeSet<&String>) -> Result<Ids, ShareError> {
    let mut all = Vec::new();
    for path in paths {
        let Some(id) = side.files.get(*path) else {
            continue;
        };
        let own = match kind_of_path(path) {
            // Files begin with a slash in `Things`.
            Some(_) => own_id(path, &read(repo, *id)?).filter(|own| !own.starts_with('/')),
            None => None,
        };
        all.push((own, (*path).clone(), *id));
    }
    Ok(all)
}

/// Somebody who copies a file has the same id twice. Then its files are what they are called, for
/// everybody.
fn things(sides: [Ids; 3]) -> [Things; 3] {
    let mut twice = HashSet::new();
    for side in &sides {
        let mut once = HashSet::new();
        let own = side.iter().filter_map(|one| one.0.as_ref());
        twice.extend(own.filter(|own| !once.insert(*own)).cloned());
    }
    sides.map(|side| {
        let named = side.into_iter().map(|(own, path, id)| {
            let own = own.filter(|own| !twice.contains(own));
            (own.unwrap_or_else(|| format!("/{path}")), (path, id))
        });
        named.collect()
    })
}

/// Brings two sides together that came from `base`.
pub(crate) fn together(
    repo: &Repository,
    base: &State,
    mine: &State,
    theirs: &State,
    answers: &Answers,
) -> Result<Together, ShareError> {
    let sides = [base, mine, theirs];
    let all = sides.iter().flat_map(|side| side.files.keys());
    let same = |path: &&String| {
        let [base, mine, theirs] = sides.map(|side| side.files.get(*path));
        base == mine && mine == theirs
    };
    let paths: BTreeSet<&String> = all.filter(|path| !same(path)).collect();
    let mut state = State {
        files: mine.files.clone(),
        ..State::default()
    };
    state.files.retain(|path, _| !paths.contains(path));

    let [old, here, there] = sides.map(|side| ids(repo, side, &paths));
    let [old, here, there] = things([old?, here?, there?]);
    let names: BTreeSet<&String> = [&old, &here, &there]
        .iter()
        .flat_map(|side| side.keys())
        .collect();
    let (mut conflicts, mut others) = (Vec::new(), BTreeMap::new());
    let (mut done, mut asked) = (Vec::new(), BTreeMap::new());
    for name in names {
        let three = [&old, &here, &there].map(|side| side.get(name));
        let [base, mine, theirs] = three.map(|one| one.map(|one| &one.0));
        let Some(path) = of_three(&base, &mine, &theirs).or(mine).or(theirs) else {
            continue;
        };
        let [base_id, mine_id, theirs_id] = three.map(|one| one.map(|one| one.1));
        let id = if base_id == theirs_id || mine_id == theirs_id {
            mine_id
        } else if base_id == mine_id {
            theirs_id
        } else {
            // Two things may want the same name, but what is decided is about one of them.
            let path = &match is_used(&asked, path) {
                true => free(path, &asked),
                false => path.clone(),
            };
            asked.insert(path.clone(), Oid::ZERO_SHA1);
            let mut bytes = [None, None, None];
            for (to, id) in bytes.iter_mut().zip([base_id, mine_id, theirs_id]) {
                *to = id.map(|id| read(repo, id)).transpose()?;
            }
            let [base, mine, theirs] = &bytes;
            if let Some(theirs) = theirs {
                understood(path, theirs)?;
            }
            let brought = bring(
                path,
                [base.as_deref(), mine.as_deref(), theirs.as_deref()],
                answers,
            )?;
            if let (Some(asked), Some(theirs)) = (brought.conflicts.first(), theirs_id)
                && asked.path.is_empty()
            {
                others.insert(asked.key.clone(), theirs);
            }
            conflicts.extend(brought.conflicts);
            brought
                .bytes
                .map(|bytes| repo.blob(&bytes))
                .transpose()
                .git()?
        };
        if let Some(id) = id {
            done.push((mine != Some(path), path, id));
        }
    }
    // What is here already keeps its name.
    done.sort();
    for (_, path, id) in done {
        let path = match is_used(&state.files, path) {
            true => free(path, &state.files),
            false => path.clone(),
        };
        // One has a file where the other has a folder.
        for (at, _) in path.match_indices('/') {
            if let Some(id) = state.files.remove(&path[..at]) {
                let mut used = state.files.clone();
                used.insert(path.clone(), id);
                state.files.insert(free(&path[..at], &used), id);
            }
        }
        state.files.insert(path, id);
    }
    let rest = sides.iter().flat_map(|side| side.rest.keys());
    for path in rest.collect::<BTreeSet<_>>() {
        let [base, mine, theirs] = sides.map(|side| side.rest.get(path));
        if let Some(what) = of_three(&base, &mine, &theirs)
            && !is_used(&state.files, path)
            && !path
                .match_indices('/')
                .any(|(at, _)| state.files.contains_key(&path[..at]))
        {
            state.rest.insert(path.clone(), *what);
        }
    }
    Ok(Together {
        state,
        conflicts,
        others,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_others_get() {
        for ours in [
            PROJECT,
            "assets/a b.png",
            ".gitignore",
            ".rowl-editor/layout.json",
            "chapters/ü/ş.scene.json",
        ] {
            assert!(is_ours(ours), "{ours}");
        }
        for other in [
            ".rowl",
            ".rowl/history/1",
            ".ROWL/history/1",
            ".git/config",
            ".git./config",
            "assets/.GIT/hooks/x",
            "GIT~1/x",
            "a/.rowl-tmp-1",
            "a/.Rowl-Tmp-1",
            "Thumbs.db",
            "assets/.DS_Store",
            "../x",
            "/x",
        ] {
            assert!(!is_ours(other), "{other}");
        }
    }

    #[test]
    fn a_free_name() {
        let used = ["a/b.scene.json", "a/b-2.scene.json", "c"];
        let used = used.map(|path| (path.to_owned(), Oid::ZERO_SHA1));
        let used = BTreeMap::from(used);
        assert_eq!(free("a/b.scene.json", &used), "a/b-3.scene.json");
        assert_eq!(free("c", &used), "c-2");
    }
}

//! What an author can expect of the history of a project.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rowl_history::{Act, Found, History, HistoryError, Kind, Texts, Writes};
use rowl_platform::{
    Claim, DirStorage, Entry, FileError, FileErrorKind, MemoryStorage, RelPath, Storage,
};

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

/// A project whose power can go off, with a clock.
#[derive(Default)]
struct Project {
    files: MemoryStorage,
    /// So many more changes come to the disk.
    power: AtomicUsize,
    time: AtomicU64,
    /// What begins like this cannot be read, listed or taken away.
    broken: Mutex<Option<&'static str>>,
}

impl Project {
    fn new() -> Arc<Self> {
        let project = Self::default();
        project.power.store(usize::MAX, Ordering::Relaxed);
        project.time.store(1_000 * DAY, Ordering::Relaxed);
        Arc::new(project)
    }

    fn put(&self, name: &str, text: impl AsRef<[u8]>) {
        self.files.write(&path(name), text.as_ref()).unwrap();
    }

    fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.files.read(&path(name), u64::MAX).ok()
    }

    fn text(&self, name: &str) -> String {
        String::from_utf8(self.get(name).unwrap_or_else(|| b"-".to_vec())).unwrap()
    }

    /// All files of the project itself.
    fn all(&self) -> Texts {
        let mut all = Texts::new();
        for entry in self.files.list(None).unwrap() {
            if !entry.is_dir {
                all.insert(entry.name.clone(), self.get(&entry.name).unwrap());
            }
        }
        all
    }

    fn open(self: &Arc<Self>) -> (History, Found) {
        let clock = Arc::clone(self);
        let clock = Box::new(move || clock.time.load(Ordering::Relaxed));
        let mut texts = self.all();
        texts.retain(|name, _| !name.ends_with(".png"));
        History::open(Arc::clone(self) as Arc<dyn Storage>, &texts, clock).unwrap()
    }

    fn wait(&self, time: u64) {
        self.time.fetch_add(time, Ordering::Relaxed);
    }

    fn spend(&self, path: &RelPath) -> Result<(), FileError> {
        let less = |left: usize| left.checked_sub(1);
        let left = self
            .power
            .try_update(Ordering::Relaxed, Ordering::Relaxed, less);
        match left {
            Ok(_) => Ok(()),
            Err(_) => Err(some_error(path)),
        }
    }

    fn whole(&self, path: &RelPath) -> Result<(), FileError> {
        match *self.broken.lock().unwrap() {
            Some(broken) if path.as_str().starts_with(broken) => Err(some_error(path)),
            _ => Ok(()),
        }
    }

    fn try_open(self: &Arc<Self>) -> Result<(History, Found), HistoryError> {
        let storage = Arc::clone(self) as Arc<dyn Storage>;
        History::open(storage, &Texts::new(), Box::new(|| 5))
    }
}

/// Any error that does not say that nothing is there.
fn some_error(path: &RelPath) -> FileError {
    let error = MemoryStorage::with_limit(0).write(path, b"x").unwrap_err();
    assert_eq!(error.kind(), FileErrorKind::NoSpace);
    error
}

impl Storage for Project {
    fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, FileError> {
        self.whole(path)?;
        self.files.read(path, max_len)
    }

    fn write(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        self.spend(path)?;
        self.files.write(path, data)
    }

    fn append(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        self.spend(path)?;
        self.files.append(path, data)
    }

    fn claim(&self, path: &RelPath) -> Result<Option<Claim>, FileError> {
        self.files.claim(path)
    }

    fn remove(&self, path: &RelPath) -> Result<(), FileError> {
        self.whole(path)?;
        self.spend(path)?;
        self.files.remove(path)
    }

    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError> {
        path.map_or(Ok(()), |path| self.whole(path))?;
        self.files.list(path)
    }
}

fn path(name: &str) -> RelPath {
    RelPath::new(name).unwrap()
}

fn act(label: &str) -> Act<'_> {
    Act {
        label,
        about: label,
        join: false,
    }
}

fn writes<const N: usize>(files: [(&str, Option<&str>); N]) -> Writes {
    let files = files.into_iter();
    files
        .map(|(name, text)| (name.to_owned(), text.map(|text| text.as_bytes().to_vec())))
        .collect()
}

fn set(history: &mut History, name: &str, text: &str) {
    let done = history.run(act(text), &writes([(name, Some(text))]));
    assert!(done.unwrap());
}

const JOURNAL: &str = ".rowl/history/1.journal";

#[test]
fn a_step_over_several_files_is_taken_back_and_done_again_as_one() {
    let project = Project::new();
    project.put("a", "one");
    project.put("b", "two");
    let (mut history, found) = project.open();
    assert_eq!(found, Found::default());
    let changed = history.run(
        act("move"),
        &writes([("a", None), ("b", Some("two!")), ("c", Some("one"))]),
    );
    assert!(changed.unwrap());
    let after = [project.text("a"), project.text("b"), project.text("c")];
    assert_eq!(after, ["-", "two!", "one"]);
    assert_eq!(history.steps(), [1, 0]);

    let turned = history.undo().unwrap().unwrap();
    assert_eq!((&*turned.label, &*turned.about), ("move", "move"));
    assert_eq!(turned.files, ["a", "b", "c"]);
    let before = [project.text("a"), project.text("b"), project.text("c")];
    assert_eq!(before, ["one", "two", "-"]);
    assert_eq!(history.steps(), [0, 1]);
    assert_eq!(history.undo().unwrap(), None);

    assert_eq!(history.redo().unwrap().unwrap().about, "move");
    assert_eq!(project.text("c"), "one");
    assert_eq!(history.redo().unwrap(), None);
    // What is so already is no step.
    let same = history.run(act("same"), &writes([("a", None), ("b", Some("two!"))]));
    assert!(!same.unwrap());
    assert_eq!(history.steps(), [1, 0]);
}

#[test]
fn it_goes_on_after_the_editor_was_closed() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    for text in ["1", "2", "3"] {
        set(&mut history, "a", text);
    }
    history.undo().unwrap();
    drop(history);

    let (mut history, found) = project.open();
    assert_eq!(found, Found::default());
    assert_eq!(history.steps(), [2, 1]);
    assert_eq!(history.redo().unwrap().unwrap().about, "3");
    for text in ["2", "1", "0"] {
        history.undo().unwrap();
        assert_eq!(project.text("a"), text);
    }
    // Something new takes the place of what was taken back.
    set(&mut history, "a", "new");
    let (history, _) = project.open();
    assert_eq!(history.steps(), [1, 0]);
}

#[test]
fn letters_of_a_word_are_one_step() {
    let project = Project::new();
    project.put("a", "");
    let (mut history, _) = project.open();
    let write = |history: &mut History, about: &str, text: &str| {
        let act = Act {
            label: "write",
            about,
            join: true,
        };
        history.run(act, &writes([("a", Some(text))])).unwrap();
    };
    for text in ["h", "he", "hey"] {
        write(&mut history, "name", text);
    }
    write(&mut history, "title", "hey you");
    assert_eq!(history.steps(), [2, 0]);
    let (mut history, _) = project.open();
    assert_eq!(history.steps(), [2, 0]);
    history.undo().unwrap();
    assert_eq!(project.text("a"), "hey");
    // After a step back a new one begins.
    write(&mut history, "name", "hey!");
    assert_eq!(history.steps(), [2, 0]);
    history.undo().unwrap();
    history.undo().unwrap();
    assert_eq!(project.text("a"), "");
    history.redo().unwrap();
    assert_eq!(project.text("a"), "hey");
}

#[test]
fn pictures_come_back_too() {
    let project = Project::new();
    let (one, two) = ([0xff, 1], [0xff, 2]);
    project.put("p.png", one);
    let (mut history, _) = project.open();
    let change = |history: &mut History, bytes: Option<&[u8]>| {
        let files = Writes::from([("p.png".to_owned(), bytes.map(<[u8]>::to_vec))]);
        assert!(history.run(act("picture"), &files).unwrap());
    };
    change(&mut history, Some(&two));
    change(&mut history, None);
    let (mut history, found) = project.open();
    assert_eq!(found, Found::default());
    history.undo().unwrap();
    assert_eq!(project.get("p.png").unwrap(), two);
    history.undo().unwrap();
    assert_eq!(project.get("p.png").unwrap(), one);
    history.redo().unwrap();
    history.redo().unwrap();
    assert_eq!(project.get("p.png"), None);
}

#[test]
fn a_picture_that_another_program_took_away_does_not_stop_it() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    let files = Writes::from([("p.png".to_owned(), Some(vec![0xff]))]);
    history.run(act("picture"), &files).unwrap();
    project.files.remove(&path("p.png")).unwrap();
    let (mut history, found) = project.open();
    assert_eq!(found.outside, ["p.png"]);
    assert_eq!(history.steps(), [3, 0]);
    for _ in 0..3 {
        assert!(history.undo().unwrap().is_some());
        assert_eq!(project.get("p.png"), None);
    }
    assert_eq!(project.text("a"), "0");
    let (mut history, found) = project.open();
    assert_eq!((found, history.steps()), (Found::default(), [0, 3]));
    history.redo().unwrap();
    assert_eq!(project.text("a"), "1");
}

#[test]
fn a_text_that_was_not_told_of_is_known_from_its_first_change_on() {
    let project = Project::new();
    project.put("a", "0");
    let clock = Box::new(|| 5);
    let storage = || Arc::clone(&project) as Arc<dyn Storage>;
    let (mut history, _) = History::open(storage(), &Texts::new(), clock.clone()).unwrap();
    set(&mut history, "a", "1");
    set(&mut history, "a", "2");
    let (mut history, found) = History::open(storage(), &Texts::new(), clock).unwrap();
    assert_eq!(found, Found::default());
    history.undo().unwrap();
    history.undo().unwrap();
    assert_eq!(project.text("a"), "0");
}

#[test]
fn changes_from_outside_are_a_step_and_are_never_written_over() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    project.put("a", "outside");
    let refused = history.run(act("x"), &writes([("a", Some("2"))]));
    assert!(matches!(refused, Err(HistoryError::Changed(name)) if name == "a"));
    assert!(matches!(history.undo(), Err(HistoryError::Changed(_))));
    assert_eq!(project.text("a"), "outside");
    let told = history.outside(&writes([("a", Some("outside"))]));
    told.unwrap();
    assert_eq!(history.steps(), [2, 0]);
    history.undo().unwrap();
    assert_eq!(project.text("a"), "1");

    // The same while the editor is closed, also with a new file.
    drop(history);
    project.put("a", "again");
    project.put("n", "new");
    let (mut history, found) = project.open();
    assert_eq!(found.outside, ["a", "n"]);
    let kinds: Vec<Kind> = history.moments().map(|moment| moment.kind).collect();
    use Kind::{Change, Outside, Undo};
    assert_eq!(kinds, [Outside, Undo, Outside, Change]);
    history.undo().unwrap();
    assert_eq!([project.text("a"), project.text("n")], ["1", "-"]);
}

#[test]
fn the_power_may_go_off_at_any_moment() {
    for steps in 0.. {
        let project = Project::new();
        project.put("a", "1");
        project.put("b", "1");
        for picture in ["p.png", "q.png"] {
            project.put(picture, [0xff, 1]);
        }
        let (mut history, _) = project.open();
        project.power.store(steps, Ordering::Relaxed);
        let mut files = writes([("a", Some("2")), ("b", Some("2")), ("n", Some("2"))]);
        for picture in ["p.png", "q.png"] {
            files.insert(picture.to_owned(), Some(vec![0xff, 2]));
        }
        let done = history.run(act("both"), &files);
        project.power.store(usize::MAX, Ordering::Relaxed);
        drop(history);

        let (mut history, _) = project.open();
        let now = [project.text("a"), project.text("b")];
        assert!(now == ["1", "1"] || now == ["2", "2"], "{steps}: {now:?}");
        for picture in ["p.png", "q.png"] {
            let picture = project.get(picture).unwrap()[1];
            assert_eq!(picture.to_string(), now[0], "{steps}");
        }
        assert_eq!(project.get("n").is_some(), now[0] == "2", "{steps}");
        while history.undo().unwrap().is_some() {}
        assert_eq!([project.text("a"), project.text("b")], ["1", "1"]);
        assert_eq!(project.get("p.png").unwrap(), [0xff, 1]);
        assert_eq!(project.open().1, Found::default());
        if done.is_ok() {
            assert!(steps > 5);
            return;
        }
    }
}

#[test]
fn a_file_that_cannot_be_written_leaves_all_as_it_was() {
    let project = Project::new();
    project.put("a", "1");
    project.put("folder/x", "1");
    let (mut history, _) = project.open();
    set(&mut history, "a", "2");
    // `folder` is there already, as a folder.
    let failed = history.run(act("x"), &writes([("a", None), ("folder", Some("2"))]));
    assert!(matches!(failed, Err(HistoryError::File(_))));
    assert_eq!(project.text("a"), "2");
    assert_eq!(history.steps(), [1, 0]);
    assert_eq!(history.moments().count(), 1);
    let (mut history, found) = project.open();
    assert_eq!((found.outside.len(), history.steps()), (0, [1, 0]));
    history.undo().unwrap();
    assert_eq!(project.text("a"), "1");
    let name = history.run(act("x"), &writes([("../a", None)]));
    assert!(matches!(name, Err(HistoryError::Name(_))));
}

#[test]
fn half_a_line_at_the_end_is_forgotten_and_damage_is_told() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    let whole = project.text(JOURNAL);
    project.put(JOURNAL, format!("{whole}{{\"number\":2"));
    let (mut history, found) = project.open();
    assert_eq!((found, history.steps()), (Found::default(), [1, 0]));
    set(&mut history, "a", "2");
    let (history, _) = project.open();
    assert_eq!(history.steps(), [2, 0]);

    for broken in [
        format!("nonsense\n{whole}"),
        whole.replace("\"0\"", "\"9\""),
    ] {
        project.put(JOURNAL, &broken);
        let (mut history, found) = project.open();
        assert!(found.damaged, "{broken}");
        assert_eq!(project.text(JOURNAL), broken);
        assert_eq!(history.steps(), [0, 0]);
        set(&mut history, "a", "3");
        let (mut history, found) = project.open();
        assert_eq!((found, history.steps()), (Found::default(), [1, 0]));
        history.undo().unwrap();
        for file in ["2.journal", "2.base"] {
            let file = path(&format!(".rowl/history/{file}"));
            project.files.remove(&file).unwrap();
        }
    }
    project.put(".rowl/history/1.base", "x");
    assert!(project.open().1.damaged);
}

#[test]
fn any_moment_can_be_looked_at_and_gone_back_to() {
    let project = Project::new();
    project.put("a", "0");
    project.put("b", "0");
    project.put("p.png", [0xff]);
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    assert_eq!(history.text("a"), Some("1"));
    assert_eq!([history.text("p.png"), history.text("q")], [None; 2]);
    let point = history.point("good").unwrap();
    set(&mut history, "a", "2");
    set(&mut history, "b", "2");
    history
        .run(act("gone"), &writes([("p.png", None), ("c", Some("2"))]))
        .unwrap();

    let then = history.texts_at(point).unwrap();
    let text = |name: &str| then.get(name).map(Vec::as_slice);
    assert_eq!(
        [text("a"), text("b"), text("c")],
        [Some(&b"1"[..]), Some(b"0"), None]
    );
    let newest = history.moments().next().unwrap();
    assert_eq!((&*newest.label, newest.files.len()), ("gone", 2));
    let mut now = project.all();
    now.remove("p.png");
    assert_eq!(history.texts_at(newest.number).unwrap(), now);
    assert!(matches!(
        history.texts_at(99),
        Err(HistoryError::NoMoment(99))
    ));

    assert!(history.back_to(point, Some("b"), act("one")).unwrap());
    assert_eq!([project.text("a"), project.text("b")], ["2", "0"]);
    assert!(history.back_to(point, None, act("all")).unwrap());
    assert_eq!([project.text("a"), project.text("c")], ["1", "-"]);
    assert_eq!(project.get("p.png").unwrap(), [0xff]);
    assert!(!history.back_to(point, None, act("all")).unwrap());
    // Nothing is lost by going back.
    history.undo().unwrap();
    history.undo().unwrap();
    assert_eq!(
        [project.text("a"), project.text("b"), project.text("c")],
        ["2", "2", "2"]
    );
}

#[test]
fn old_changes_become_fewer_but_named_ones_stay() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    assert!(!history.thin().unwrap());
    set(&mut history, "a", "1");
    let point = history.point("first draft").unwrap();
    for text in ["2", "3"] {
        set(&mut history, "a", text);
        project.wait(HOUR / 4);
    }
    project.wait(HOUR);
    set(&mut history, "a", "4");
    assert!(!history.thin().unwrap(), "nothing is a day old");

    project.wait(DAY);
    set(&mut history, "a", "5");
    assert!(history.thin().unwrap());
    assert!(!history.thin().unwrap(), "it is done");
    let seen = |history: &History| {
        let moments = history.moments();
        moments
            .map(|moment| (moment.kind, moment.label))
            .collect::<Vec<_>>()
    };
    let thinned = (Kind::Thinned, String::new());
    let named = (Kind::Point, "first draft".to_owned());
    let last = (Kind::Change, "5".to_owned());
    // One for each hour, and what was before the point stays apart from what came after it.
    let expected = [&last, &thinned, &thinned, &named, &thinned].map(Clone::clone);
    assert_eq!(seen(&history), expected);
    assert_eq!(
        project
            .files
            .list(Some(&path(".rowl/history")))
            .unwrap()
            .len(),
        3
    );

    let (mut history, found) = project.open();
    assert_eq!(found, Found::default());
    assert_eq!(seen(&history), expected);
    for text in ["4", "3", "1", "0", "0"] {
        history.undo().unwrap();
        assert_eq!(project.text("a"), text);
    }
    while history.redo().unwrap().is_some() {}
    assert_eq!(project.text("a"), "5");

    project.wait(60 * DAY);
    assert!(history.thin().unwrap());
    assert!(!history.thin().unwrap());
    // What was before the point is in the base now.
    assert_eq!(seen(&history), [thinned, named]);
    assert_eq!(history.texts_at(point).unwrap()["a"], b"1");
    assert_eq!(project.text("a"), "5");
    let (mut history, found) = project.open();
    assert_eq!(found, Found::default());
    history.undo().unwrap();
    assert_eq!(project.text("a"), "1");
}

#[test]
fn pictures_that_no_step_needs_are_thrown_away() {
    let project = Project::new();
    let (mut history, _) = project.open();
    for byte in 1..4 {
        let files = Writes::from([("p.png".to_owned(), Some(vec![0xff, byte]))]);
        history.run(act("picture"), &files).unwrap();
    }
    let objects = || project.files.list(Some(&path(".rowl/history/objects")));
    assert_eq!(objects().unwrap().len(), 2);
    project.wait(2 * DAY);
    assert!(history.thin().unwrap());
    assert!(objects().is_err());
    let (mut history, _) = project.open();
    history.undo().unwrap();
    assert_eq!(project.get("p.png"), None);
    history.redo().unwrap();
    assert_eq!(project.get("p.png").unwrap(), [0xff, 3]);
}

#[test]
fn a_second_editor_keeps_its_steps_to_itself() {
    let folder = std::env::temp_dir().join(format!("rowl-history-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a"), "0").unwrap();
    std::fs::write(folder.join("p.png"), [0xff]).unwrap();
    let open = || {
        let texts = Texts::from([("a".to_owned(), std::fs::read(folder.join("a")).unwrap())]);
        let storage = Arc::new(DirStorage::open(&folder).unwrap());
        History::open(storage, &texts, Box::new(|| 7)).unwrap()
    };
    let (mut first, found) = open();
    assert!(!found.shared);
    set(&mut first, "a", "1");
    let (mut second, found) = open();
    assert!(found.shared);
    second
        .run(act("x"), &writes([("a", Some("2")), ("p.png", None)]))
        .unwrap();
    second.undo().unwrap();
    assert_eq!(std::fs::read(folder.join("p.png")).unwrap(), [0xff]);
    assert!(!second.thin().unwrap());
    drop((first, second));
    let (mut again, found) = open();
    assert_eq!(found, Found::default());
    again.undo().unwrap();
    assert_eq!(std::fs::read(folder.join("a")).unwrap(), b"0");
    drop(again);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Random work against a list of all states that there ever were.
#[test]
fn whatever_an_author_does_every_step_leads_where_it_should() {
    for seed in 1..60_u64 {
        let mut random = seed;
        let mut next = |below: u64| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            random % below
        };
        let project = Project::new();
        for name in ["a", "b", "c"] {
            project.put(name, "zero");
        }
        let (mut history, _) = project.open();
        // What there was before and after every step, and which of them is now.
        let mut states = vec![project.all()];
        let mut at = 0;
        let mut points: BTreeMap<u64, Texts> = BTreeMap::new();
        for _ in 0..120 {
            match next(12) {
                0..=4 => {
                    let mut files = Writes::new();
                    for _ in 0..=next(2) {
                        let name = ["a", "b", "c", "p.png"][next(4) as usize];
                        let content = (next(5) > 0).then(|| {
                            let word = ["é", "è", "abc", "ab", "x"][next(5) as usize];
                            let mut text = word.repeat(next(4) as usize).into_bytes();
                            if name == "p.png" {
                                text.insert(0, 0xff);
                            }
                            text
                        });
                        files.insert(name.to_owned(), content);
                    }
                    if history.run(act("x"), &files).unwrap() {
                        states.truncate(at + 1);
                        states.push(project.all());
                        at += 1;
                    }
                }
                5 | 6 => {
                    let back = history.undo().unwrap().is_some();
                    assert_eq!(back, at > 0, "{seed}");
                    at -= usize::from(back);
                }
                7 => {
                    let again = history.redo().unwrap().is_some();
                    assert_eq!(again, at + 1 < states.len(), "{seed}");
                    at += usize::from(again);
                }
                8 => {
                    let point = history.point("p").unwrap();
                    points.insert(point, project.all());
                }
                9 => {
                    drop(history);
                    let found;
                    (history, found) = project.open();
                    assert_eq!(found, Found::default(), "{seed}");
                }
                10 => project.wait(next(15) * HOUR),
                _ => {
                    let old = history.steps();
                    history.thin().unwrap();
                    if history.steps() != old {
                        // Steps were put together, so only some of the states are left.
                        states = vec![project.all()];
                        at = 0;
                        while history.undo().unwrap().is_some() {
                            states.insert(0, project.all());
                            at += 1;
                        }
                        for state in &states[1..] {
                            history.redo().unwrap();
                            assert_eq!(project.all(), *state, "{seed}");
                        }
                        // Together with what could be done again.
                        while history.redo().unwrap().is_some() {
                            states.push(project.all());
                            at += 1;
                        }
                    }
                }
            }
            assert_eq!(project.all(), states[at], "{seed}");
        }
        for (point, mut state) in points {
            state.remove("p.png");
            assert_eq!(history.texts_at(point).unwrap(), state, "{seed}");
        }
    }
}

#[test]
fn an_error_says_what_is_wrong() {
    let error = MemoryStorage::default().read(&path("a"), 1).unwrap_err();
    assert_eq!(error.kind(), FileErrorKind::NotFound);
    let source = |error: &HistoryError| std::error::Error::source(error).is_some();
    assert!(source(&HistoryError::from(
        MemoryStorage::default().read(&path("a"), 1).unwrap_err()
    )));
    assert!(!source(&HistoryError::NoMoment(3)));
    let (history, _) = Project::new().open();
    let words = "History { entries: 0, undo: 0, redo: 0, .. }";
    assert_eq!(format!("{history:?}"), words);
    for (error, text) in [
        (HistoryError::from(error), "NotFound error at `a`"),
        (
            HistoryError::Changed("a".into()),
            "another program changed a",
        ),
        (
            HistoryError::Damaged("a".into()),
            "the history is damaged: a",
        ),
        (
            HistoryError::Name("..".into()),
            "\"..\" is no name for a file",
        ),
        (HistoryError::NoMoment(3), "the history has no moment 3"),
    ] {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn what_cannot_be_read_is_not_taken_for_missing() {
    let project = Project::new();
    project.put("a", "0");
    let picture = |byte| Writes::from([("p.png".to_owned(), Some(vec![0xff, byte]))]);
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    history.run(act("p"), &picture(1)).unwrap();
    history.run(act("p"), &picture(2)).unwrap();
    let breaks = |what| *project.broken.lock().unwrap() = what;
    let is_file = |error: HistoryError| matches!(error, HistoryError::File(_));

    breaks(Some("a"));
    assert!(is_file(history.undo().map(|_| ()).err().unwrap_or_else(
        || {
            // The picture is taken back; the text is what cannot be read.
            history.undo().unwrap();
            history.undo().unwrap_err()
        }
    )));
    breaks(None);
    while history.redo().unwrap().is_some() {}
    breaks(Some(".rowl/history/objects"));
    assert!(is_file(history.undo().unwrap_err()));
    assert_eq!(project.get("p.png").unwrap(), [0xff, 2]);
    project.wait(3 * DAY);
    assert!(is_file(history.thin().unwrap_err()));
    breaks(None);
    drop(history);
    for broken in [".rowl/history", ".rowl/history/2.base", "a"] {
        breaks(Some(broken));
        assert!(is_file(project.try_open().unwrap_err()), "{broken}");
    }
    breaks(None);
    // A base that is missing is damage.
    let base = project.get(".rowl/history/2.base").unwrap();
    project.files.remove(&path(".rowl/history/2.base")).unwrap();
    assert!(project.open().1.damaged);
    assert!(!base.is_empty());
}

#[test]
fn a_picture_that_was_kept_wrong_does_not_come_back() {
    let project = Project::new();
    project.put("p.png", [0xff, 1]);
    let (mut history, _) = project.open();
    history
        .run(act("gone"), &writes([("p.png", None)]))
        .unwrap();
    // The base does not know it, and nothing is wrong with that.
    let (mut again, found) = project.open();
    assert_eq!((found, again.steps()), (Found::default(), [1, 0]));
    let folder = path(".rowl/history/objects");
    let kept = project.files.list(Some(&folder)).unwrap();
    project.put(&format!("{folder}/{}", kept[0].name), [0xff, 9]);
    assert!(matches!(again.undo(), Err(HistoryError::Damaged(_))));
    assert_eq!(project.get("p.png"), None);
}

#[test]
fn a_chain_of_pictures_that_does_not_fit_is_damage() {
    let project = Project::new();
    let (mut history, _) = project.open();
    for byte in 1..4 {
        let files = Writes::from([("p.png".to_owned(), Some(vec![0xff, byte]))]);
        history.run(act("p"), &files).unwrap();
    }
    let journal = project.text(JOURNAL);
    let lines: Vec<&str> = journal.lines().collect();
    project.put(JOURNAL, format!("{}\n{}\n", lines[0], lines[2]));
    assert!(project.open().1.damaged);
}

#[test]
fn what_is_no_text_may_have_been_there_all_the_time() {
    let project = Project::new();
    project.put("a", "0");
    project.put("odd.json", [0xff]);
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    // Nothing has to be written for looking at it.
    project.power.store(0, Ordering::Relaxed);
    let (_, found) = project.open();
    assert_eq!(found, Found::default());
}

#[test]
fn a_folder_may_take_the_place_of_a_file() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    project.files.remove(&path("a")).unwrap();
    project.put("a/x", "2");
    let (history, found) = project.try_open().unwrap();
    assert_eq!(found.outside, ["a"]);
    assert_eq!(history.steps(), [2, 0]);
}

#[test]
fn an_older_state_from_outside_stays() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    project.put("a", "0");
    let (mut history, found) = project.open();
    assert_eq!(
        (found.outside, project.text("a")),
        (vec!["a".to_owned()], "0".into())
    );

    // Half of a change is brought to its end.
    let both = writes([("a", Some("2")), ("b", Some("2"))]);
    history.run(act("both"), &both).unwrap();
    project.put("a", "0");
    let (mut history, found) = project.open();
    assert_eq!(
        (found.finished, project.text("a")),
        (vec!["a".to_owned()], "2".into())
    );

    // But a picture that is missing went away later.
    let mut files = writes([("a", Some("3"))]);
    files.insert("p.png".to_owned(), Some(vec![0xff]));
    history.run(act("picture"), &files).unwrap();
    project.files.remove(&path("p.png")).unwrap();
    let (_, found) = project.open();
    assert_eq!(
        (found.outside, project.text("a")),
        (vec!["p.png".to_owned()], "3".into())
    );
}

#[test]
fn a_file_that_cannot_be_taken_away_is_told() {
    let project = Project::new();
    project.put("a", "0");
    project.put("b", "0");
    let (mut history, _) = project.open();
    set(&mut history, "b", "1");
    *project.broken.lock().unwrap() = Some("a");
    // It can be read as far as this knows; only taking it away does not work.
    let failed = history.run(act("x"), &writes([("a", None)]));
    assert!(matches!(failed, Err(HistoryError::File(_))));
    *project.broken.lock().unwrap() = None;
    // The journal still works, and the first removal does not.
    project.power.store(1, Ordering::Relaxed);
    let failed = history.run(act("x"), &writes([("a", None)]));
    assert!(matches!(failed, Err(HistoryError::File(_))));
    assert_eq!(project.text("a"), "0");
}

#[test]
fn a_change_of_an_unknown_text_is_written_whole_only_once() {
    let project = Project::new();
    let long = "word ".repeat(200);
    project.put("a", &long);
    let (mut history, _) = project.try_open().unwrap();
    // Nothing at all has changed.
    assert!(
        !history
            .run(act("same"), &writes([("a", Some(&long))]))
            .unwrap()
    );
    let more = writes([("a", Some(&format!("{long}!")))]);
    history.run(act("x"), &more).unwrap();
    let first = project.text(JOURNAL).len();
    assert!(first > 2 * long.len());
    let more = writes([("a", Some(&format!("{long}!!")))]);
    history.run(act("x"), &more).unwrap();
    let more = writes([("b", Some("new"))]);
    history.run(act("x"), &more).unwrap();
    let second = project.text(JOURNAL).len();
    assert!(second < first + 1_000, "{first} {second}");
}

#[test]
fn a_step_that_was_put_together_is_not_taken_back_twice() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    for text in ["1", "2", "3"] {
        set(&mut history, "a", text);
    }
    project.wait(3 * DAY);
    history.undo().unwrap();
    history.undo().unwrap();
    assert_eq!(project.text("a"), "1");
    // It needs the steps that it took back, so only the first one is old.
    history.thin().unwrap();
    let mut history = project.open().0;
    assert_eq!(history.steps(), [1, 2]);
    history.undo().unwrap();
    assert_eq!(project.text("a"), "0");
    while history.redo().unwrap().is_some() {}
    assert_eq!((project.text("a"), history.steps()), ("3".into(), [3, 0]));
}

#[test]
fn what_never_came_to_an_end_stays_together_with_its_end() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    set(&mut history, "a", "1");
    let mut files = writes([("a", Some("2")), ("b", Some("2"))]);
    for picture in ["p.png", "q.png"] {
        files.insert(picture.to_owned(), Some(vec![0xff]));
    }
    // The journal has it, and one of the pictures arrives before the power goes.
    project.power.store(2, Ordering::Relaxed);
    assert!(history.run(act("both"), &files).is_err());
    project.power.store(usize::MAX, Ordering::Relaxed);
    project.wait(3 * DAY);
    let (mut history, _) = project.open();
    assert_eq!((project.text("a"), history.steps()), ("1".into(), [1, 0]));
    history.thin().unwrap();
    let (mut history, found) = project.open();
    assert_eq!((found, history.steps()), (Found::default(), [1, 0]));
    history.undo().unwrap();
    assert_eq!(project.text("a"), "0");
}

#[test]
fn hours_become_days_after_a_week() {
    let project = Project::new();
    project.put("a", "0");
    let (mut history, _) = project.open();
    for text in ["1", "2", "3"] {
        set(&mut history, "a", text);
        project.wait(HOUR);
    }
    project.wait(2 * DAY);
    assert!(history.thin().unwrap());
    assert_eq!(history.moments().count(), 3);
    project.wait(6 * DAY);
    assert!(history.thin().unwrap());
    assert_eq!(history.moments().count(), 1);
    history.undo().unwrap();
    assert_eq!(project.text("a"), "0");
}

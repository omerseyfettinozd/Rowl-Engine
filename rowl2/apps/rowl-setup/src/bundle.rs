//! What lies behind the program: a zip file with `setup.json` and the game.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// The name of [`Info`] in the zip file.
const INFO: &str = "setup.json";
/// Before the names of the files of the game.
const FILES: &str = "files/";
/// Takes the game away again.
pub const UNINSTALL: &str = "rowl-uninstall.exe";
/// Holds the files of a new version until all of them are there.
const NEW: &str = "rowl-new";
/// Holds the files of the older version until the new ones are in their place.
const OLD: &str = "rowl-old";

/// What there is to say about a game.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Info {
    /// Never changes, whatever the game is called.
    pub id: String,
    /// As people read it.
    pub name: String,
    pub version: String,
    /// The name of its folder.
    pub folder: String,
    /// The program that is the game.
    pub program: String,
    /// All files, by their names in the folder.
    pub files: Vec<String>,
    /// Files and folders that the program makes beside itself. They go away with it, and also
    /// when a new version is installed.
    #[serde(default)]
    pub own: Vec<String>,
    /// How large they are together.
    pub size: u64,
    /// By language, what to say. The first language is that of the author.
    pub words: Vec<(String, BTreeMap<String, String>)>,
}

impl Info {
    /// A word in the best language there is.
    pub fn word(&self, name: &str, wanted: &[String]) -> String {
        let first = |tag: &str| tag.split(['-', '_']).next().unwrap_or(tag).to_lowercase();
        let of = |same: &dyn Fn(&str) -> bool| {
            let mut all = self.words.iter();
            all.find(|(language, words)| same(language) && words.contains_key(name))
        };
        let exact = wanted.iter().find_map(|want| {
            of(&|language| language.eq_ignore_ascii_case(want))
                .or_else(|| of(&|language| first(language) == first(want)))
        });
        let found = exact.or_else(|| of(&|_| true));
        found.map_or_else(|| name.to_owned(), |(_, words)| words[name].clone())
    }
}

/// Why nothing was installed.
#[derive(Debug)]
pub enum Trouble {
    /// The game is running, so its files cannot be changed.
    Running,
    /// Somebody did not want to wait.
    Stopped,
    Other(String),
}

impl<E: std::error::Error> From<E> for Trouble {
    fn from(error: E) -> Self {
        Self::Other(error.to_string())
    }
}

/// This program with what is behind it.
#[derive(Debug)]
pub struct Bundle {
    zip: ZipArchive<BufReader<File>>,
    pub info: Info,
}

/// Names of files that stay in the folder. The zip file may come from anywhere.
fn inside(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    !name.is_empty()
        && !name.contains([':', '\\'])
        && parts.all(|part| matches!(part, Component::Normal(_)))
}

impl Bundle {
    pub fn open(program: &Path) -> Result<Self, Trouble> {
        let mut zip = ZipArchive::new(BufReader::new(File::open(program)?))?;
        let info: Info = serde_json::from_reader(zip.by_name(INFO)?)?;
        let one = |name: &String| inside(name) && !name.contains('/');
        let names = [&info.folder, &info.program];
        let plain = |sign: char| sign.is_ascii_alphanumeric() || sign == '-';
        // Windows takes a large letter for the same as a small one.
        let mut files: Vec<_> = info.files.iter().map(|name| name.to_lowercase()).collect();
        files.push(UNINSTALL.to_owned());
        files.sort();
        // A file, or the folder of one.
        let taken = |own: &str| files.iter().any(|file| file.split('/').next() == Some(own));
        let twice = files.windows(2).any(|two| two[0] == two[1]);
        if !names.into_iter().all(one)
            || !info.files.iter().all(|name| inside(name))
            || !info
                .own
                .iter()
                .all(|name| one(name) && !name.starts_with('.'))
            || info.own.iter().any(|name| taken(&name.to_lowercase()))
            || !info.files.contains(&info.program)
            || twice
            || info.id.is_empty()
            || !info.id.chars().all(plain)
        {
            return Err(Trouble::Other(format!("{INFO} is damaged")));
        }
        Ok(Self { zip, info })
    }

    /// Whether this installs a game, and does not take it away.
    pub fn installs(&self) -> bool {
        self.zip
            .file_names()
            .any(|name| name.is_ok_and(|name| name.starts_with(FILES)))
    }

    /// Puts the game into the folder, in place of an older one. `told` hears how many bytes are
    /// done, and says whether to go on. Until everything is there the older one stays as it is.
    pub fn install(
        &mut self,
        folder: &Path,
        mut told: impl FnMut(u64) -> bool,
    ) -> Result<(), Trouble> {
        let new = folder.join(NEW);
        let _ = fs::remove_dir_all(&new);
        put_back(folder, &folder.join(OLD));
        let made = self.unpack(&new, &mut told);
        let made = made.and_then(|()| self.take_place(&new, folder));
        let _ = fs::remove_dir_all(&new);
        if made.is_err() {
            // Goes away only if it is empty, so only if there was no older one.
            let _ = fs::remove_dir(folder);
        }
        made
    }

    fn unpack(&mut self, new: &Path, told: &mut impl FnMut(u64) -> bool) -> Result<(), Trouble> {
        fs::create_dir_all(new)?;
        let (mut part, mut done) = (vec![0; 1 << 20], 0);
        for name in self.info.files.clone() {
            let mut from = self.zip.by_name(&format!("{FILES}{name}"))?;
            let path = new.join(&name);
            fs::create_dir_all(path.parent().unwrap_or(new))?;
            let mut to = File::create(path)?;
            loop {
                if !told(done) {
                    return Err(Trouble::Stopped);
                }
                let read = from.read(&mut part)?;
                if read == 0 {
                    break;
                }
                to.write_all(&part[..read])?;
                done += read as u64;
            }
            to.sync_all()?;
        }
        self.uninstaller(&new.join(UNINSTALL))
    }

    /// This program without the game.
    fn uninstaller(&mut self, path: &Path) -> Result<(), Trouble> {
        let mut out = File::create(path)?;
        // The zip file begins where its first file does.
        let length = self.zip.by_index(0)?.header_start();
        let mut own = File::open(std::env::current_exe()?)?;
        own.seek(SeekFrom::Start(0))?;
        io::copy(&mut own.take(length), &mut out)?;
        let mut zip = ZipWriter::new(out);
        zip.start_file(INFO, SimpleFileOptions::default())?;
        serde_json::to_writer(&mut zip, &self.info)?;
        zip.finish()?.sync_all()?;
        Ok(())
    }

    /// The names of everything that is installed: the program first, since one that runs cannot be
    /// moved, and the one that takes the game away last.
    fn installed(&self) -> impl Iterator<Item = &str> {
        let program = &self.info.program;
        let others = self.info.files.iter().filter(move |name| *name != program);
        let all = [program].into_iter().chain(others);
        all.map(String::as_str).chain([UNINSTALL])
    }

    fn take_place(&self, new: &Path, folder: &Path) -> Result<(), Trouble> {
        // The older one may have had files that are not needed any more.
        let before = Self::open(&folder.join(UNINSTALL)).ok();
        let gone = before.iter().flat_map(Self::installed);
        let all: Vec<&str> = self.installed().collect();
        let gone: Vec<&str> = gone.filter(|name| !all.contains(name)).collect();
        let mut placed = Vec::new();
        let made = aside(folder, all.iter().chain(&gone).copied()).and_then(|()| {
            for name in &all {
                let to = folder.join(name);
                fs::create_dir_all(to.parent().unwrap_or(folder))?;
                fs::rename(new.join(name), &to)?;
                placed.push(to);
            }
            Ok(())
        });
        if made.is_err() {
            for path in placed {
                let _ = fs::remove_file(path);
            }
            put_back(folder, &folder.join(OLD));
        }
        let _ = fs::remove_dir_all(folder.join(OLD));
        if made.is_ok() {
            self.forget(folder);
        }
        clear(folder, all.into_iter().chain(gone));
        made
    }

    /// Takes away what the program made beside itself.
    fn forget(&self, folder: &Path) {
        for path in self.info.own.iter().map(|name| folder.join(name)) {
            let _ = match path.is_dir() {
                true => fs::remove_dir_all(path),
                false => fs::remove_file(path),
            };
        }
    }

    /// Takes away what was installed, and nothing else that is there.
    pub fn remove(&self, folder: &Path) -> Result<(), Trouble> {
        let old = folder.join(OLD);
        put_back(folder, &old);
        if let Err(trouble) = aside(folder, self.installed()) {
            put_back(folder, &old);
            return Err(trouble);
        }
        let _ = fs::remove_dir_all(old);
        let _ = fs::remove_dir_all(folder.join(NEW));
        self.forget(folder);
        clear(folder, self.installed());
        let _ = fs::remove_dir(folder);
        Ok(())
    }
}

/// Moves those of the files that are there out of the way, but not for long.
fn aside<'a>(folder: &Path, names: impl Iterator<Item = &'a str>) -> Result<(), Trouble> {
    let old = folder.join(OLD);
    let busy = |error: io::Error| match error.kind() {
        io::ErrorKind::PermissionDenied
        | io::ErrorKind::ResourceBusy
        | io::ErrorKind::ExecutableFileBusy => Trouble::Running,
        _ if error.raw_os_error() == Some(SHARED) => Trouble::Running,
        _ => error.into(),
    };
    let names: Vec<_> = names.collect();
    // A program that runs can be moved, but nobody can write to it.
    for path in names.iter().map(|name| folder.join(name)) {
        if path.is_file() {
            File::options().write(true).open(path).map_err(busy)?;
        }
    }
    for name in names {
        let (from, to) = (folder.join(name), old.join(name));
        if !from.is_file() {
            continue;
        }
        fs::create_dir_all(to.parent().unwrap_or(&old))?;
        fs::rename(from, to).map_err(busy)?;
    }
    Ok(())
}

/// The other way round, with everything that is there. Also for a computer that was switched off
/// in between.
fn put_back(folder: &Path, old: &Path) {
    for entry in fs::read_dir(old).into_iter().flatten().flatten() {
        let to = folder.join(entry.file_name());
        if entry.path().is_dir() {
            let _ = fs::create_dir_all(&to);
            put_back(&to, &entry.path());
        } else {
            let _ = fs::rename(entry.path(), to);
        }
    }
    let _ = fs::remove_dir(old);
}

/// Takes away the folders of these files that are empty. Whatever else somebody put there stays.
fn clear<'a>(folder: &Path, names: impl Iterator<Item = &'a str>) {
    let paths: Vec<PathBuf> = names.map(|name| folder.join(name)).collect();
    let above = paths.iter().flat_map(|path| path.ancestors().skip(1));
    let mut folders: Vec<_> = above
        .filter(|at| at.starts_with(folder) && *at != folder)
        .collect();
    folders.sort_by_key(|at| std::cmp::Reverse(at.components().count()));
    for at in folders {
        let _ = fs::remove_dir(at);
    }
}

/// `ERROR_SHARING_VIOLATION`: another program has the file.
const SHARED: i32 = 32;

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("rowl-setup-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn info() -> Info {
        let words = |install: &str| BTreeMap::from([("install".to_owned(), install.to_owned())]);
        Info {
            id: "id".to_owned(),
            name: "A: Game".to_owned(),
            version: "1".to_owned(),
            folder: "A_ Game".to_owned(),
            program: "game.exe".to_owned(),
            files: ["more/icon.png", "game.exe"].map(str::to_owned).into(),
            own: ["b", "slots.json"].map(str::to_owned).into(),
            size: 7,
            words: vec![
                ("tr".to_owned(), words("Kur")),
                ("pt-BR".to_owned(), words("Instalar")),
                ("en".to_owned(), words("Install")),
            ],
        }
    }

    fn bundle(folder: &Folder, info: &Info, game: &str) -> Bundle {
        let path = folder.0.join("setup.exe");
        let mut file = File::create(&path).unwrap();
        file.write_all(b"MZ a program").unwrap();
        let mut zip = ZipWriter::new(file);
        zip.start_file(INFO, SimpleFileOptions::default()).unwrap();
        serde_json::to_writer(&mut zip, info).unwrap();
        for name in &info.files {
            let place = format!("{FILES}{name}");
            zip.start_file(place, SimpleFileOptions::default()).unwrap();
            zip.write_all(game.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        Bundle::open(&path).unwrap()
    }

    fn there(folder: &Path) -> Vec<String> {
        let mut all = Vec::new();
        let mut open = vec![folder.to_path_buf()];
        while let Some(at) = open.pop() {
            for entry in fs::read_dir(at).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    open.push(path);
                } else {
                    let name = path.strip_prefix(folder).unwrap();
                    all.push(name.to_str().unwrap().replace('\\', "/"));
                }
            }
        }
        all.sort();
        all
    }

    #[test]
    fn a_game_comes_and_goes() {
        let folder = Folder::new("comes");
        let to = folder.0.join("game");
        let mut one = bundle(&folder, &info(), "one");
        assert!(one.installs());
        let mut last = 0;
        one.install(&to, |done| {
            assert!(done >= last);
            last = done;
            true
        })
        .unwrap();
        assert_eq!(last, 6);
        assert_eq!(there(&to), ["game.exe", "more/icon.png", UNINSTALL]);

        // A newer one takes its place, and what somebody else put there stays.
        fs::write(to.join("notes.txt"), "mine").unwrap();
        let own = |made| {
            if made {
                fs::create_dir(to.join("b")).unwrap();
                fs::write(to.join("b/file"), "").unwrap();
                fs::write(to.join("slots.json"), "").unwrap();
            }
            to.join("b").exists() || to.join("slots.json").exists()
        };
        assert!(own(true));
        bundle(&folder, &info(), "two")
            .install(&to, |_| true)
            .unwrap();
        assert_eq!(fs::read(to.join("game.exe")).unwrap(), b"two");
        assert!(!own(false) && own(true));

        // It is a program of its own, and not one with half a game behind it.
        let own = fs::read(std::env::current_exe().unwrap()).unwrap();
        let made = fs::read(to.join(UNINSTALL)).unwrap();
        assert_eq!(made[..12], own[..12]);
        assert_eq!(made[12..16], *b"PK\x03\x04");
        let away = Bundle::open(&to.join(UNINSTALL)).unwrap();
        assert!(!away.installs());
        assert_eq!(away.info.name, "A: Game");
        away.remove(&to).unwrap();
        assert_eq!(there(&to), ["notes.txt"]);
        assert!(!to.join("more").exists());
        fs::remove_file(to.join("notes.txt")).unwrap();
        away.remove(&to).unwrap();
        assert!(!to.exists());
    }

    #[test]
    fn who_does_not_want_to_wait_keeps_what_was_there() {
        let folder = Folder::new("waits");
        let to = folder.0.join("game");
        let mut one = bundle(&folder, &info(), "one");
        assert!(matches!(one.install(&to, |_| false), Err(Trouble::Stopped)));
        assert!(!to.exists());
        one.install(&to, |_| true).unwrap();
        let stopped = bundle(&folder, &info(), "two").install(&to, |done| done < 3);
        assert!(matches!(stopped, Err(Trouble::Stopped)));
        assert_eq!(fs::read(to.join("game.exe")).unwrap(), b"one");
        assert_eq!(there(&to), ["game.exe", "more/icon.png", UNINSTALL]);
    }

    #[test]
    fn an_update_that_fails_leaves_the_older_one_whole() {
        let folder = Folder::new("fails");
        let to = folder.0.join("game");
        let mut before = info();
        before.files.push("older/only.txt".to_owned());
        bundle(&folder, &before, "one")
            .install(&to, |_| true)
            .unwrap();
        let old = there(&to);
        assert!(old.contains(&"older/only.txt".to_owned()));

        // The new one wants a file where there is a folder with something of the player.
        fs::create_dir(to.join("notes")).unwrap();
        fs::write(to.join("notes/mine.txt"), "mine").unwrap();
        let mut after = info();
        after.files.push("notes".to_owned());
        let failed = bundle(&folder, &after, "two").install(&to, |_| true);
        assert!(matches!(failed, Err(Trouble::Other(_))), "{failed:?}");
        assert_eq!(fs::read(to.join("game.exe")).unwrap(), b"one");
        fs::remove_file(to.join("notes/mine.txt")).unwrap();
        fs::remove_dir(to.join("notes")).unwrap();
        assert_eq!(there(&to), old);

        // Switched off in between: the next one begins with what was there.
        fs::create_dir(to.join(OLD)).unwrap();
        fs::rename(to.join("game.exe"), to.join(OLD).join("game.exe")).unwrap();
        let stopped = bundle(&folder, &info(), "two").install(&to, |_| false);
        assert!(matches!(stopped, Err(Trouble::Stopped)));
        assert_eq!(there(&to), old);

        // One that runs is left alone.
        #[cfg(target_os = "linux")]
        {
            fs::copy("/usr/bin/sleep", to.join("game.exe")).unwrap();
            let mut game = std::process::Command::new(to.join("game.exe"));
            let mut game = game.arg("60").spawn().unwrap();
            let mut two = bundle(&folder, &info(), "two");
            let busy = two.install(&to, |_| true);
            let kept = there(&to);
            let stays = two.remove(&to);
            game.kill().unwrap();
            game.wait().unwrap();
            assert!(matches!(busy, Err(Trouble::Running)), "{busy:?}");
            assert!(matches!(stays, Err(Trouble::Running)), "{stays:?}");
            assert_eq!(kept, old);
            assert_eq!(there(&to), old);
        }

        // What the new one has no use for goes away with the older one.
        bundle(&folder, &info(), "two")
            .install(&to, |_| true)
            .unwrap();
        assert_eq!(there(&to), ["game.exe", "more/icon.png", UNINSTALL]);
        assert!(!to.join("older").exists());
    }

    #[test]
    fn nothing_leaves_the_folder() {
        for bad in ["../a", "/a", "a/../../b", "", "C:a", "a\\b"] {
            assert!(!inside(bad), "{bad}");
        }
        assert!(inside("a/b.c"));
        let folder = Folder::new("leaves");
        let path = folder.0.join("bad.exe");
        for change in [
            |info: &mut Info| info.folder = "..".to_owned(),
            |info: &mut Info| info.program = "a/b".to_owned(),
            |info: &mut Info| info.files.push("../b".to_owned()),
            |info: &mut Info| info.files.push("GAME.exe".to_owned()),
            |info: &mut Info| info.files.push("Rowl-Uninstall.exe".to_owned()),
            |info: &mut Info| info.files.retain(|name| name != "game.exe"),
            |info: &mut Info| info.id = "a\\b".to_owned(),
            |info: &mut Info| info.id.clear(),
            |info: &mut Info| info.own.push("Game.exe".to_owned()),
            |info: &mut Info| info.own.push("more".to_owned()),
            |info: &mut Info| info.own.push("../more".to_owned()),
            |info: &mut Info| info.own.push(String::new()),
        ] {
            let mut info = info();
            change(&mut info);
            let mut zip = ZipWriter::new(File::create(&path).unwrap());
            zip.start_file(INFO, SimpleFileOptions::default()).unwrap();
            serde_json::to_writer(&mut zip, &info).unwrap();
            zip.finish().unwrap();
            assert!(matches!(Bundle::open(&path), Err(Trouble::Other(_))));
        }
    }

    #[test]
    fn words_are_in_the_best_language() {
        let word = |wanted: &[&str]| {
            let wanted: Vec<_> = wanted.iter().map(|&want| want.to_owned()).collect();
            info().word("install", &wanted)
        };
        assert_eq!(word(&["en-US"]), "Install");
        assert_eq!(word(&["pt-br", "en"]), "Instalar");
        assert_eq!(word(&["fr-FR", "en-GB"]), "Install");
        assert_eq!(word(&["fr"]), "Kur");
        assert_eq!(info().word("other", &[]), "other");
    }
}

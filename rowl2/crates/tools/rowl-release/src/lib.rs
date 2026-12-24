//! Makes of a finished editor what people download: a folder to unpack or an installer, the whole
//! version as an update, and a small one for those who have an older version.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rowl_pack::{AuthorKey, Installed, installer};
use rowl_platform::{FileSource, RelPath};
use rowl_start::{Home, Release, install};
use rowl_vfs::{Content, Package, Trust, Update, write_package, write_update};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// What to make.
#[derive(Clone, Debug)]
pub struct Order {
    /// The finished editor.
    pub editor: PathBuf,
    pub version: String,
    /// Its program.
    pub program: String,
    /// `rowl-start` for the same system.
    pub start: PathBuf,
    /// `rowl-setup.exe`; for Windows only.
    pub setup: Option<PathBuf>,
    /// The first part of the names of all files.
    pub name: String,
    /// Whole updates to older versions.
    pub older: Vec<PathBuf>,
    /// The file with the secret of whoever makes the editor.
    pub key: PathBuf,
    pub out: PathBuf,
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The files of a folder, by the names that they have in there.
fn files(folder: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let mut open = vec![(folder.to_owned(), String::new())];
    while let Some((folder, before)) = open.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().into_string();
            let name = name.map_err(|name| format!("{} is no text", name.display()))?;
            let name = format!("{before}{name}");
            // What a link leads to is not known on another computer.
            let kind = entry.file_type()?;
            if kind.is_dir() {
                open.push((entry.path(), format!("{name}/")));
            } else if kind.is_file() {
                found.push(name);
            } else {
                return Err(format!("{name} is no file").into());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// A file that is only there under its name once it is whole.
fn whole(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let half = path.with_extension("part");
    let mut file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&half)?;
    let made = write(&mut file).and_then(|()| Ok(file.sync_all()?));
    drop(file);
    match made {
        Ok(()) => Ok(fs::rename(half, path)?),
        Err(error) => {
            let _ = fs::remove_file(half);
            Err(error)
        }
    }
}

fn source(path: &Path) -> io::Result<FileSource> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    Ok(FileSource::part(file, 0, len))
}

/// What each file becomes when it is compressed, if that is smaller.
fn squeezed(
    names: &[String],
    read: &(impl Fn(&str) -> io::Result<Vec<u8>> + Sync),
) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut made = Vec::new();
        while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
            let data = read(name)?;
            // The reader takes no larger window than that of this level.
            let packed = zstd::bulk::compress(&data, 19)?;
            if packed.len() < data.len() {
                made.push((name.clone(), packed));
            }
        }
        Ok(made)
    };
    let count = std::thread::available_parallelism().map_or(1, |all| all.get().div_ceil(2));
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..count).map(|_| scope.spawn(work)).collect();
        let mut all = BTreeMap::new();
        for worker in workers {
            let made: io::Result<Vec<_>> = worker
                .join()
                .unwrap_or_else(|broken| std::panic::resume_unwind(broken));
            all.extend(made?);
        }
        Ok(all)
    })
}

/// The editor as one signed package.
fn package(order: &Order, file: &mut File) -> Result<()> {
    let release = Release {
        version: order.version.clone(),
        program: order.program.clone(),
    };
    let release = serde_json::to_vec(&release)?;
    let mut names = files(&order.editor)?;
    if !names.contains(&order.program) {
        return Err(format!("there is no {}", order.program).into());
    }
    names.retain(|name| name != Release::FILE);
    names.push(Release::FILE.to_owned());
    let paths = names.iter().map(|name| RelPath::new(name));
    let paths = paths.collect::<std::result::Result<_, _>>()?;
    let key = AuthorKey::open(&order.key)?.package();
    let read = |name: &str| match name {
        Release::FILE => Ok(release.clone()),
        name => fs::read(order.editor.join(name)),
    };
    let packed = squeezed(&names, &read)?;
    let mut out = BufWriter::new(file);
    write_package(&mut out, &key, paths, |path| {
        let data = read(path.as_str())?;
        let zstd = packed.get(path.as_str()).cloned();
        Ok(Content { data, zstd })
    })?;
    Ok(out.flush()?)
}

/// Makes everything, and tells the files.
pub fn release(order: &Order) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(&order.out)?;
    let name = format!("{}-{}", order.name, order.version);
    let place = |ending: &str| order.out.join(format!("{name}{ending}"));
    let work = place(".work");
    if work.exists() {
        fs::remove_dir_all(&work)?;
    }
    fs::create_dir(&work)?;
    let made = make(order, &work, &place);
    let _ = fs::remove_dir_all(&work);
    made
}

fn make(order: &Order, work: &Path, place: &dyn Fn(&str) -> PathBuf) -> Result<Vec<PathBuf>> {
    let packed = work.join("editor.rowlpkg");
    whole(&packed, |file| package(order, file))?;
    let new = Package::open(source(&packed)?, &Trust::AnySigner)?;
    let trust = Trust::Keys(vec![*new.signer()]);
    let update = place(".rowlupdate");
    whole(&update, |file| {
        Ok(write_update(&new, &[], &mut BufWriter::new(file)).map(drop)?)
    })?;
    let mut made = vec![update.clone()];
    let older = order.older.iter();
    let older: Vec<Update> = older
        .map(|path| Ok(Update::open(source(path)?, &trust)?))
        .collect::<Result<_>>()?;
    if !older.is_empty() {
        let older: Vec<_> = older.iter().map(Update::entries).collect();
        let small = place("-small.rowlupdate");
        whole(&small, |file| {
            Ok(write_update(&new, &older, &mut BufWriter::new(file)).map(drop)?)
        })?;
        made.push(small);
    }

    let folder = work.join("Rowl");
    fs::create_dir(&folder)?;
    install(&Home::new(&folder), &update)?;
    let start = match order.setup {
        Some(_) => "rowl.exe",
        None => "rowl",
    };
    fs::copy(&order.start, folder.join(start))?;
    let last = match &order.setup {
        Some(setup) => {
            let last = place("-setup.exe");
            whole(&last, |file| windows(order, setup, &folder, start, file))?;
            last
        }
        None => {
            let last = place(".zip");
            whole(&last, |file| zipped(&folder, file))?;
            last
        }
    };
    made.push(last);
    Ok(made)
}

fn zipped(folder: &Path, file: &mut File) -> Result<()> {
    let mut zip = ZipWriter::new(BufWriter::new(file));
    for name in files(folder)? {
        let mut from = File::open(folder.join(&name))?;
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(rights(&from)?);
        zip.start_file(format!("Rowl/{name}"), options)?;
        io::copy(&mut from, &mut zip)?;
    }
    Ok(zip.finish()?.flush()?)
}

#[cfg(unix)]
fn rights(file: &File) -> io::Result<u32> {
    use std::os::unix::fs::PermissionsExt;
    Ok(match file.metadata()?.permissions().mode() & 0o111 {
        0 => 0o644,
        _ => 0o755,
    })
}

#[cfg(not(unix))]
fn rights(_: &File) -> io::Result<u32> {
    Ok(0o755)
}

/// What the installer says; that of games speaks of a game.
fn words() -> Vec<(String, BTreeMap<String, String>)> {
    const EN: [(&str, &str); 7] = [
        ("setup_ask", "Rowl will be installed here:"),
        (
            "setup_done",
            "Rowl is installed. You can also find it in the start menu.",
        ),
        ("setup_play", "Open"),
        ("setup_remove_ask", "Uninstall Rowl?"),
        ("setup_removed", "Rowl is uninstalled."),
        ("setup_running", "Rowl is open. Close it and try again."),
        ("setup_saves", "Your projects stay."),
    ];
    const TR: [(&str, &str); 7] = [
        ("setup_ask", "Rowl şuraya kurulacak:"),
        (
            "setup_done",
            "Rowl kuruldu. Başlat menüsünde de bulabilirsin.",
        ),
        ("setup_play", "Aç"),
        ("setup_remove_ask", "Rowl kaldırılsın mı?"),
        ("setup_removed", "Rowl kaldırıldı."),
        ("setup_running", "Rowl şu an açık. Kapatıp yeniden dene."),
        ("setup_saves", "Projelerin silinmez."),
    ];
    let all = rowl_l10n::own().into_iter().map(|own| {
        let mut words = own.words;
        words.retain(|name, _| name.starts_with("setup_"));
        let of_editor = if own.locale == "tr" { TR } else { EN };
        words.extend(of_editor.map(|(name, word)| (name.to_owned(), word.to_owned())));
        (own.locale, words)
    });
    all.collect()
}

fn windows(
    order: &Order,
    setup: &Path,
    folder: &Path,
    program: &str,
    file: &mut File,
) -> Result<()> {
    let files = files(folder)?;
    let mut size = 0;
    for name in &files {
        size += fs::metadata(folder.join(name))?.len();
    }
    let info = Installed {
        id: "editor".to_owned(),
        name: "Rowl".to_owned(),
        version: order.version.clone(),
        folder: "Rowl".to_owned(),
        program: program.to_owned(),
        files,
        // Without `slots.json` the first slot counts, so it goes first.
        own: [
            "slots.json",
            "slots.json.new",
            "b",
            "slots.lock",
            "a.lock",
            "b.lock",
            "good",
        ]
        .map(str::to_owned)
        .into(),
        size,
        words: words(),
    };
    installer(&fs::read(setup)?, &info, file, |name| {
        Ok(Box::new(File::open(folder.join(name))?))
    })?;
    Ok(())
}

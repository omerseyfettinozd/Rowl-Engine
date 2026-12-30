//! Makes of a project what players get: a game that runs by itself.
//!
//! The players for all systems were built together with the engine and lie in one folder, so a game
//! for a phone can be made on any computer, without the tools of that system:
//!
//! ```text
//! linux-x86_64/rowl-player
//! windows-x86_64/rowl-player.exe and rowl-setup.exe
//! android/player.apk and play.zip
//! web/index.html and what belongs to it
//! macos/rowl-player and ios/rowl-player, if somebody made them on a Mac
//! NOTICES.txt
//! ```

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use image::RgbaImage;
use rowl_platform::{RelPath, Storage};
use rowl_schema::{Project, ProjectSet};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::apple::apple;
use crate::bundle::bundle;
use crate::manifest::{Manifest, manifest};
use crate::names::{app_id, file_name, is_app_id, version_number};
use crate::web::web;
use crate::{
    AuthorKey, GoesOn, MAX_FILE, Making, Modding, PackError, icon, is_mod, pack, pack_mod, refresh,
    sign, windows,
};

/// The game beside or inside of its player.
pub const GAME: &str = "game.rowlpkg";
/// The icon beside a game, for its window.
const ICON: &str = "icon.png";
const WINDOWS: &str = "windows-x86_64/rowl-player.exe";
pub(crate) const SETUP: &str = "windows-x86_64/rowl-setup.exe";
const PLAY: &str = "android/play.zip";
pub(crate) const PAGE_OF_WEB: &str = "web/index.html";
pub(crate) const NOTICES: &str = "NOTICES.txt";

/// Where a game shall run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A computer with Linux; a zip file.
    Linux,
    /// A computer with Windows; a zip file.
    Windows,
    /// The same as one program that installs the game.
    Setup,
    /// A phone or tablet with Android; an APK.
    Android,
    /// The same for Google Play, which makes APKs of it.
    Play,
    /// A browser; a zip file with a page.
    Web,
    /// A Mac; a zip file with a program. Nobody has tried it on one yet.
    Mac,
    /// An iPhone or iPad; an IPA that still has to be signed. Nobody has tried it on one yet.
    Ios,
    /// For those who have an older version on a computer; what is new in this one.
    Update,
    /// What a project adds to its game; see [`Modding`].
    Mod,
}

impl Target {
    /// All of them.
    pub const ALL: [Self; 10] = [
        Self::Linux,
        Self::Windows,
        Self::Setup,
        Self::Android,
        Self::Play,
        Self::Web,
        Self::Mac,
        Self::Ios,
        Self::Update,
        Self::Mod,
    ];

    /// `linux`, `windows`, `setup`, `android`, `play`, `web`, `macos`, `ios`, `update` or
    /// `mod`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Windows => "windows",
            Self::Setup => "setup",
            Self::Android => "android",
            Self::Play => "play",
            Self::Web => "web",
            Self::Mac => "macos",
            Self::Ios => "ios",
            Self::Update => "update",
            Self::Mod => "mod",
        }
    }

    /// The one with this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|target| target.name() == name)
    }

    /// What this is made of, in the folder with the players. An update and a mod bring no
    /// player.
    fn player(self) -> Option<&'static str> {
        Some(match self {
            Self::Update | Self::Mod => return None,
            Self::Linux => "linux-x86_64/rowl-player",
            Self::Windows => WINDOWS,
            Self::Setup => SETUP,
            Self::Android => "android/player.apk",
            Self::Play => PLAY,
            Self::Web => PAGE_OF_WEB,
            Self::Mac => "macos/rowl-player",
            Self::Ios => "ios/rowl-player",
        })
    }

    /// Whether the folder has what is needed for this one.
    pub fn is_there(self, players: &Path) -> bool {
        self.player()
            .is_none_or(|player| players.join(player).is_file())
            && (self.base() == self || self.base().is_there(players))
    }

    /// Whether the player is known to be of another version of the engine: `players.sh` leaves
    /// beside each what the engine could do then.
    fn is_old(self, players: &Path) -> bool {
        let system = self.player().and_then(|player| player.split('/').next());
        let then =
            system.and_then(|system| fs::read(players.join(format!("{system}.api.json"))).ok());
        then.is_some_and(|then| then != API)
    }

    /// The one whose player this brings to somebody.
    fn base(self) -> Self {
        match self {
            Self::Setup => Self::Windows,
            Self::Play => Self::Android,
            other => other,
        }
    }
}

/// What this engine can do; a file for people, but one that changes with the engine.
const API: &[u8] = include_bytes!("../../../../api/rowl-api.json");

/// Why no game was made.
#[derive(Debug)]
pub enum ExportError {
    /// See there.
    Pack(PackError),
    /// `project.rowl.json` is missing or damaged.
    NoProject,
    /// The engine was put together without the player for this system.
    NoPlayer(Target),
    /// The player was made by another version of the engine, and would leave out what it does not
    /// know.
    OldPlayer(Target),
    /// The player is not what the engine makes.
    BadPlayer(Target),
    /// Phones do not take this name for a program.
    AppId(String),
    /// The page that the author made says nowhere where the game is.
    Page,
    /// The icon is no picture; why.
    Icon(String),
    /// Windows starts no program of this size, and Google Play takes no such game.
    TooLarge(Target),
    /// Only a mod can be made of a mod, and of nothing else.
    NoSuch(Target),
    /// The mod does not say what it is, and why it cannot be read.
    Mod(String),
    /// The mod changes nothing.
    NothingNew,
    /// There is no older version that an update could be for.
    NoOlder,
    /// The game cannot be written.
    Write(io::Error),
    /// Somebody did not want to wait.
    Stopped,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pack(error) => write!(f, "{error}"),
            Self::NoProject => write!(f, "there is no project that can be read"),
            Self::NoPlayer(target) => write!(f, "there is no player for {}", target.name()),
            Self::OldPlayer(target) => write!(
                f,
                "the player for {} is not of this version of the engine",
                target.name()
            ),
            Self::BadPlayer(target) => write!(f, "the player for {} is damaged", target.name()),
            Self::AppId(id) => write!(f, "`{id}` is no name such as com.example.game"),
            Self::Page => write!(f, "web/index.html has no {{{{engine}}}} or no {{{{game}}}}"),
            Self::Icon(why) => write!(f, "the icon cannot be used: {why}"),
            Self::TooLarge(target) => write!(f, "the game is too large for {}", target.name()),
            Self::NoSuch(target) => write!(f, "this project is not for {}", target.name()),
            Self::Mod(why) => write!(f, "{why}"),
            Self::NothingNew => write!(f, "the mod does not change anything"),
            Self::NoOlder => write!(f, "there is no older version of the game in the folder"),
            Self::Write(error) => write!(f, "{error}"),
            Self::Stopped => write!(f, "stopped"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<io::Error> for ExportError {
    fn from(error: io::Error) -> Self {
        Self::Write(error)
    }
}

impl From<PackError> for ExportError {
    fn from(error: PackError) -> Self {
        match error {
            PackError::Stopped => Self::Stopped,
            error => Self::Pack(error),
        }
    }
}

/// A file that is not done yet; it goes away with this unless it got its name before.
pub(crate) struct Half(pub(crate) PathBuf);

impl Half {
    /// In the folder of the file that it shall become. Nobody else has the same one.
    pub(crate) fn beside(target: &Path) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let mut name = OsString::from(".");
        name.push(target.file_name().unwrap_or_default());
        name.push(format!(".{}-{count}.part", std::process::id()));
        Self(target.with_file_name(name))
    }
}

impl Drop for Half {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Copies everything, but not for somebody who does not want to wait.
pub(crate) fn copy(
    from: &mut impl Read,
    to: &mut impl Write,
    goes_on: GoesOn<'_>,
) -> Result<(), ExportError> {
    let mut part = vec![0; 1 << 20];
    loop {
        if !goes_on() {
            return Err(ExportError::Stopped);
        }
        match from.read(&mut part)? {
            0 => return Ok(()),
            read => to.write_all(&part[..read])?,
        }
    }
}

/// What the project says about itself.
fn about(project: &Arc<dyn Storage>) -> Option<Project> {
    const NAME: &str = "project.rowl.json";
    let bytes = project.read(&RelPath::new(NAME).ok()?, MAX_FILE).ok()?;
    let set = ProjectSet::load([(NAME, &*bytes)].into_iter());
    set.project().cloned()
}

/// Whether there is all that a game for this system is made of. Ask before a key is made for it.
pub fn ready(project: &Arc<dyn Storage>, to: Target, players: &Path) -> Result<(), ExportError> {
    about(project).ok_or(ExportError::NoProject)?;
    if is_mod(&**project) != (to == Target::Mod) {
        return Err(ExportError::NoSuch(to));
    }
    if !to.is_there(players) {
        return Err(ExportError::NoPlayer(to));
    }
    if to.is_old(players) || to.base().is_old(players) {
        return Err(ExportError::OldPlayer(to));
    }
    Ok(())
}

/// Makes a game of the project in the folder `out`, and tells its file. `players` is the folder
/// described above. `told` hears of each picture that takes a while. An older game of the same
/// version is replaced, but only by a whole one.
pub fn export(
    project: &Arc<dyn Storage>,
    to: Target,
    players: &Path,
    key: &AuthorKey,
    out: &Path,
    told: impl FnMut(Making<'_>),
    goes_on: GoesOn<'_>,
) -> Result<PathBuf, ExportError> {
    if to == Target::Mod {
        return export_mod(project, key, out, told, goes_on);
    }
    if is_mod(&**project) {
        return Err(ExportError::NoSuch(to));
    }
    let about = about(project).ok_or(ExportError::NoProject)?;
    let part = |player: &str| {
        File::open(players.join(player)).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => ExportError::NoPlayer(to),
            _ => ExportError::Write(error),
        })
    };
    let player = to.base().player().map(part).transpose()?;
    let name = file_name(&about.name);
    let version = file_name(&about.version);
    let ending = match to {
        Target::Linux => "-linux.zip",
        Target::Windows => "-windows.zip",
        Target::Setup => "-setup.exe",
        Target::Android => ".apk",
        Target::Play => ".aab",
        Target::Web => "-web.zip",
        Target::Mac => "-macos.zip",
        Target::Ios => "-ios-unsigned.ipa",
        Target::Update => ".rowlupdate",
        Target::Mod => ".rowlmod",
    };
    fs::create_dir_all(out)?;
    let target = out.join(format!("{name}-{version}{ending}"));
    let (game, half) = (Half::beside(&target), Half::beside(&target));
    let mut packed = BufWriter::new(File::create_new(&game.0)?);
    pack(project, &key.package(), &mut packed, told, goes_on)?;
    drop(
        packed
            .into_inner()
            .map_err(io::IntoInnerError::into_error)?,
    );
    let packed = File::open(&game.0)?;
    let file = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&half.0)?;
    let notices = match fs::read(players.join(NOTICES)) {
        Ok(notices) => notices,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let file = match (to, player) {
        (Target::Android | Target::Play, Some(player)) => {
            let open = |file: File| {
                ZipArchive::new(BufReader::new(file)).map_err(|_| ExportError::BadPlayer(to))
            };
            let base = open(player)?;
            let app_id = app_id(&about);
            if !is_app_id(&app_id) {
                return Err(ExportError::AppId(app_id));
            }
            // Phones end a text at the first sign that is none, and show no more than a few words.
            let words = |text: &str| -> String {
                let seen = text.chars().filter(|sign| !sign.is_control());
                seen.take(200).collect()
            };
            let info = Manifest {
                app_id: &app_id,
                name: &words(&about.name),
                version: &words(&about.version),
                number: version_number(&about.version),
                upright: about.resolution[1] > about.resolution[0],
            };
            let icon = icon_of(&about, project)?;
            let icon = icon.as_ref().map(icon::phone).transpose();
            let icon = icon.map_err(ExportError::Icon)?;
            let icon = icon.as_deref();
            if to == Target::Play {
                let forms = open(part(PLAY)?)?;
                let key = key.play().map_err(io::Error::other)?;
                bundle(
                    base, forms, packed, &notices, &info, icon, &key, file, goes_on,
                )?
            } else {
                let mut file = phone(base, packed, &notices, &info, icon, file, goes_on)?;
                sign::sign_apk(&mut file, &key.phone())?;
                file
            }
        }
        (Target::Update, _) => {
            refresh::refresh(packed, about.id, &key.package(), out, file, goes_on)?
        }
        (Target::Web, _) => web(players, packed, &notices, &about, project, file, goes_on)?,
        (_, None) => return Err(ExportError::NoPlayer(to)),
        (_, Some(player)) => {
            let picture = icon_of(&about, project)?;
            let small = picture.as_ref().map(icon::png).transpose();
            let small = small.map_err(ExportError::Icon)?;
            let icon = picture.as_ref().zip(small.as_deref());
            let mut program = Vec::new();
            copy(&mut &player, &mut program, goes_on)?;
            if matches!(to, Target::Windows | Target::Setup) {
                let dressed = windows::dressed(&program, &about, picture.as_ref(), None);
                program = dressed.map_err(|_| ExportError::BadPlayer(to))?;
            }
            let parts = Parts {
                program: &program,
                game: packed,
                icon,
                notices: &notices,
            };
            match to {
                Target::Setup => windows::setup(players, parts, &about, project, file, goes_on)?,
                Target::Mac | Target::Ios => apple(to, parts, &about, &name, file, goes_on)?,
                _ => computer(to, parts, &name, file, goes_on)?,
            }
        }
    };
    file.sync_all()?;
    if !goes_on() {
        return Err(ExportError::Stopped);
    }
    drop(file);
    fs::rename(&half.0, &target)?;
    Ok(target)
}

fn export_mod(
    project: &Arc<dyn Storage>,
    key: &AuthorKey,
    out: &Path,
    told: impl FnMut(Making<'_>),
    goes_on: GoesOn<'_>,
) -> Result<PathBuf, ExportError> {
    let modding = Modding::look(project)?.ok_or(ExportError::NoSuch(Target::Mod))?;
    let manifest = modding.manifest().map_err(|wrong| {
        let wrong: Vec<_> = wrong.iter().map(ToString::to_string).collect();
        ExportError::Mod(wrong.join("; "))
    })?;
    if modding.changed.is_empty() {
        return Err(ExportError::NothingNew);
    }
    fs::create_dir_all(out)?;
    let name = file_name(manifest.title(&[]));
    let version = file_name(&manifest.version.to_string());
    let target = out.join(format!("{name}-{version}.rowlmod"));
    let half = Half::beside(&target);
    let mut file = BufWriter::new(File::create_new(&half.0)?);
    pack_mod(project, &modding, &key.package(), &mut file, told, goes_on)?;
    file.into_inner()
        .map_err(io::IntoInnerError::into_error)?
        .sync_all()?;
    fs::rename(&half.0, &target)?;
    Ok(target)
}

/// What a game on a computer is made of.
pub(crate) struct Parts<'a> {
    pub(crate) program: &'a [u8],
    pub(crate) game: File,
    /// As a picture and as a file.
    pub(crate) icon: Option<(&'a RgbaImage, &'a [u8])>,
    pub(crate) notices: &'a [u8],
}

impl Parts<'_> {
    /// The files beside the program and the game.
    pub(crate) fn small(&self) -> impl Iterator<Item = (&str, &[u8])> {
        let icon = self.icon.map(|(_, file)| (ICON, file));
        let notices = (!self.notices.is_empty()).then_some((NOTICES, self.notices));
        icon.into_iter().chain(notices)
    }
}

/// The icon of the game, if it has one: the middle of its picture.
pub(crate) fn icon_of(
    about: &Project,
    project: &Arc<dyn Storage>,
) -> Result<Option<RgbaImage>, ExportError> {
    let Some(name) = &about.icon else {
        return Ok(None);
    };
    let path = name.strip_prefix("asset:").unwrap_or(name);
    let path = RelPath::new(&format!("assets/{path}"));
    let path = path.map_err(|error| ExportError::Icon(error.to_string()))?;
    let file = project.read(&path, MAX_FILE);
    let file = file.map_err(|error| ExportError::Icon(error.to_string()))?;
    icon::square(&file).map(Some).map_err(ExportError::Icon)
}

pub(crate) fn plain() -> SimpleFileOptions {
    // The same project gives the same file, whatever the time.
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default())
}

pub(crate) fn failed(error: zip::result::ZipError) -> ExportError {
    ExportError::Write(error.into())
}

/// Puts the game into the menu, for whoever finds it before `--install`.
const INSTALL: &str = "#!/bin/sh
# Puts the game into the menu of this computer; with --uninstall takes it out again.
cd \"$(dirname \"$0\")\" && exec ./{name} \"${1:---install}\"
";

/// A name as a shell reads it.
fn quoted(name: &str) -> String {
    format!("'{}'", name.replace('\'', "'\\''"))
}

fn computer(
    to: Target,
    mut parts: Parts<'_>,
    name: &str,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let small = plain().compression_method(CompressionMethod::Deflated);
    let ending = if to == Target::Windows { ".exe" } else { "" };
    // Without the right to run it the game would only be a file on Linux.
    let runs = small.unix_permissions(0o755);
    zip.start_file(format!("{name}/{name}{ending}"), runs)
        .map_err(failed)?;
    copy(&mut parts.program, &mut zip, goes_on)?;
    for (file, mut data) in parts.small() {
        zip.start_file(format!("{name}/{file}"), small)
            .map_err(failed)?;
        copy(&mut data, &mut zip, goes_on)?;
    }
    if to == Target::Linux {
        zip.start_file(format!("{name}/install.sh"), runs)
            .map_err(failed)?;
        zip.write_all(INSTALL.replace("{name}", &quoted(name)).as_bytes())?;
    }
    let large = parts.game.metadata()?.len() >= u64::from(u32::MAX);
    zip.start_file(format!("{name}/{GAME}"), plain().large_file(large))
        .map_err(failed)?;
    copy(&mut parts.game, &mut zip, goes_on)?;
    let file = zip.finish().map_err(failed)?;
    Ok(file.into_inner().map_err(io::IntoInnerError::into_error)?)
}

/// Android reads libraries and the game where they lie in the file; libraries have to begin at a
/// page of the memory, which has 16 KB on new phones.
const PAGE: u16 = 16384;

fn phone(
    mut base: ZipArchive<BufReader<File>>,
    mut game: File,
    notices: &[u8],
    about: &Manifest<'_>,
    icon: Option<&[u8]>,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    let bad = |_| ExportError::BadPlayer(Target::Android);
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let small = plain().compression_method(CompressionMethod::Deflated);
    for index in 0..base.len() {
        let mut entry = base.by_index(index).map_err(bad)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(bad)?.into_owned();
        let library = name.ends_with(".so");
        let options = match () {
            () if library => plain().with_alignment(PAGE),
            // Android 11 and newer read this one where it lies, too.
            () if name == "resources.arsc" => plain().with_alignment(4),
            () => small,
        };
        zip.start_file(&*name, options).map_err(failed)?;
        if name == "AndroidManifest.xml" {
            let mut made = Vec::new();
            entry.read_to_end(&mut made)?;
            let own = manifest(&made, about);
            zip.write_all(&own.ok_or(ExportError::BadPlayer(Target::Android))?)?;
        } else if let Some(icon) = icon.filter(|_| name.ends_with("/icon.png")) {
            zip.write_all(icon)?;
        } else {
            copy(&mut entry, &mut zip, goes_on)?;
        }
    }
    let place = plain().with_alignment(4);
    zip.start_file(format!("assets/{GAME}"), place)
        .map_err(failed)?;
    copy(&mut game, &mut zip, goes_on)?;
    if !notices.is_empty() {
        zip.start_file(format!("assets/{NOTICES}"), small)
            .map_err(failed)?;
        zip.write_all(notices)?;
    }
    let file = zip.finish().map_err(failed)?;
    let mut file = file.into_inner().map_err(io::IntoInnerError::into_error)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

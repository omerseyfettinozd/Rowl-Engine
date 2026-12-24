//! Programs for Windows: how they look there, and the one that installs a game.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::Arc;

use editpe::types::{FixedFileInfo, VersionU16, VersionU32};
use editpe::{Image, ResourceDirectory, VersionInfo, VersionStringTable};
use rowl_l10n::Languages;
use rowl_platform::{RelPath, Storage};
use rowl_schema::{Project, ProjectSet};
use serde::Serialize;
use zip::{CompressionMethod, ZipWriter};

use crate::export::{ExportError, GAME, Parts, SETUP, Target, copy, failed, plain};
use crate::names::file_name;
use crate::{GoesOn, MAX_FILE};

/// Behind the installer; see `apps/rowl-setup`.
const INFO: &str = "setup.json";
/// The words for it begin with this.
const WORDS: &str = "setup_";
/// Windows starts no program that is larger.
const LARGEST: u64 = (1 << 32) - (1 << 20);

/// The new buttons and letters that are sharp, and no question for the rights of an administrator,
/// which Windows asks for whatever is called a setup and does not say so.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>
"#;

/// The first four numbers of a version.
fn version(text: &str) -> VersionU32 {
    let mut parts = text.split(|sign: char| !sign.is_ascii_digit());
    let mut part = || {
        parts
            .next()
            .and_then(|part| part.parse().ok())
            .unwrap_or(0_u16)
    };
    let [first, second, third, fourth] = [part(), part(), part(), part()];
    let both = |high: u16, low: u16| u32::from(high) << 16 | u32::from(low);
    VersionU32 {
        major: both(first, second),
        minor: both(third, fourth),
    }
}

/// Gives a program the name, the version and the icon of the game.
pub(crate) fn dressed(
    program: &[u8],
    about: &Project,
    icon: Option<&image::RgbaImage>,
    manifest: Option<&str>,
) -> Result<Vec<u8>, String> {
    let error = |error: &dyn std::fmt::Display| error.to_string();
    let mut whole = Image::parse(program).map_err(|e| error(&e))?;
    let own = whole.resource_directory().cloned();
    let mut resources: ResourceDirectory = own.unwrap_or_default();
    if let Some(icon) = icon {
        let icon = image::DynamicImage::ImageRgba8(icon.clone());
        // There may be none so far.
        let _ = resources.remove_main_icon();
        resources.set_main_icon(&icon).map_err(|e| error(&e))?;
    }
    if let Some(manifest) = manifest {
        resources.set_manifest(manifest).map_err(|e| error(&e))?;
    }
    // Longer ones have no room.
    let words = |text: &str| text.chars().take(200).collect::<String>();
    let (name, number) = (words(&about.name), words(&about.version));
    let strings = [
        ("FileDescription", &name),
        ("ProductName", &name),
        ("FileVersion", &number),
        ("ProductVersion", &number),
    ];
    let strings = strings.map(|(key, text)| (key.to_owned(), text.clone()));
    let info = VersionInfo {
        info: FixedFileInfo {
            file_version: version(&about.version),
            product_version: version(&about.version),
            ..FixedFileInfo::default()
        },
        // American English in Unicode, which Windows looks for in the end.
        strings: vec![VersionStringTable {
            key: "040904b0".to_owned(),
            strings: strings.into_iter().collect(),
        }],
        vars: vec![VersionU16 {
            major: 0x0409,
            minor: 0x04b0,
        }],
    };
    resources.set_version_info(&info).map_err(|e| error(&e))?;
    whole
        .set_resource_directory(resources)
        .map_err(|e| error(&e))?;
    Ok(whole.data().to_vec())
}

/// What the installer knows of a program.
#[derive(Debug, Default, Serialize)]
pub struct Installed {
    /// Letters, digits and `-`.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The name of its folder.
    pub folder: String,
    /// The one of `files` that is started.
    pub program: String,
    /// Where each file goes in the folder.
    pub files: Vec<String>,
    /// What it makes there itself.
    pub own: Vec<String>,
    /// Of all files.
    pub size: u64,
    /// `setup_…` by language, the first is for everybody else.
    pub words: Vec<(String, BTreeMap<String, String>)>,
}

/// Makes a program that installs another one. `setup` is the bare installer, and `open` gives the
/// content of each file.
pub fn installer(
    setup: &[u8],
    info: &Installed,
    out: impl Write + std::io::Seek,
    mut open: impl FnMut(&str) -> std::io::Result<Box<dyn std::io::Read>>,
) -> std::io::Result<()> {
    let about = Project {
        version: info.version.clone(),
        ..Project::new(&info.name)
    };
    let own = dressed(setup, &about, None, Some(MANIFEST)).map_err(std::io::Error::other)?;
    if info.size + own.len() as u64 > LARGEST {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    let mut out = BufWriter::new(out);
    out.write_all(&own)?;
    let mut zip = ZipWriter::new(out);
    let packed = plain().compression_method(CompressionMethod::Deflated);
    zip.start_file(INFO, packed)?;
    zip.write_all(&serde_json::to_vec(info)?)?;
    for name in &info.files {
        zip.start_file(format!("files/{name}"), packed)?;
        std::io::copy(&mut open(name)?, &mut zip)?;
    }
    zip.finish()?.flush()
}

/// What the installer says, in every language that the game or the engine has words in.
fn words(project: &Arc<dyn Storage>) -> Vec<(String, BTreeMap<String, String>)> {
    let folder = RelPath::new("locales").ok();
    let mut files = Vec::new();
    for entry in project.list(folder.as_ref()).unwrap_or_default() {
        let name = format!("locales/{}", entry.name);
        let path = RelPath::new(&name).ok().filter(|_| !entry.is_dir);
        if let Some(data) = path.and_then(|path| project.read(&path, MAX_FILE).ok()) {
            files.push((name, data));
        }
    }
    let info = RelPath::new("project.rowl.json").ok();
    let info = info.and_then(|path| Some((path.to_string(), project.read(&path, MAX_FILE).ok()?)));
    files.extend(info);
    let set = ProjectSet::load(files.iter().map(|(name, data)| (&**name, &**data)));
    let own = rowl_l10n::own();
    let languages = Languages::new(&set, &own);
    // Those of the engine that the game is not translated to: this is not the game yet.
    let others = own.iter().map(|own| own.locale.clone());
    let mut tags: Vec<String> = languages.all().map(|(tag, _)| tag.to_owned()).collect();
    let others: Vec<_> = others.filter(|tag| !tags.contains(tag)).collect();
    tags.extend(others);
    let of = |tag: String| {
        let catalog = languages.catalog(&tag);
        let words = catalog.words().into_iter();
        let words = words.filter(|(name, _)| name.starts_with(WORDS));
        let words = words.map(|(name, word)| (name.to_owned(), word.to_owned()));
        (tag, words.collect())
    };
    tags.into_iter().map(of).collect()
}

/// One program that puts the game on a computer.
pub(crate) fn setup(
    players: &Path,
    mut parts: Parts<'_>,
    about: &Project,
    project: &Arc<dyn Storage>,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    let own = std::fs::read(players.join(SETUP))?;
    let picture = parts.icon.map(|(picture, _)| picture);
    let own = dressed(&own, about, picture, Some(MANIFEST));
    let own = own.map_err(|_| ExportError::BadPlayer(Target::Setup))?;
    let name = file_name(&about.name);
    let mut program_name = format!("{name}.exe");
    // The installer brings one of this name itself.
    if program_name.eq_ignore_ascii_case("rowl-uninstall.exe") {
        program_name.insert(0, '_');
    }
    let mut small = vec![(&*program_name, parts.program)];
    small.extend(parts.small());
    let length = parts.game.metadata()?.len();
    let size = length + small.iter().map(|(_, data)| data.len() as u64).sum::<u64>();
    if size + own.len() as u64 > LARGEST {
        return Err(ExportError::TooLarge(Target::Setup));
    }
    let info = Installed {
        id: about.id.to_string(),
        name: about.name.clone(),
        version: about.version.clone(),
        own: Vec::new(),
        folder: name,
        program: program_name.clone(),
        files: small
            .iter()
            .map(|(name, _)| *name)
            .chain([GAME])
            .map(str::to_owned)
            .collect(),
        size,
        words: words(project),
    };
    let mut out = BufWriter::new(file);
    out.write_all(&own)?;
    let mut zip = ZipWriter::new(out);
    let packed = plain().compression_method(CompressionMethod::Deflated);
    zip.start_file(INFO, packed).map_err(failed)?;
    zip.write_all(&serde_json::to_vec(&info).map_err(std::io::Error::other)?)?;
    for (name, mut data) in small {
        zip.start_file(format!("files/{name}"), packed)
            .map_err(failed)?;
        copy(&mut data, &mut zip, goes_on)?;
    }
    zip.start_file(format!("files/{GAME}"), plain())
        .map_err(failed)?;
    copy(&mut parts.game, &mut zip, goes_on)?;
    let file = zip.finish().map_err(failed)?;
    Ok(file
        .into_inner()
        .map_err(std::io::IntoInnerError::into_error)?)
}

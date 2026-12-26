//! The file system side: reading a project folder and writing the new one in one step.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use crate::assets::safe_path;
use crate::error::ConvertError;
use crate::project::convert;
use crate::report::{Report, ReportLine};

/// The report inside the new project; the engine ignores files it does not know.
pub const REPORT_FILE: &str = "convert-report.txt";
/// The whole project is held in memory.
const MAX_BYTES: u64 = 2 << 30;
const MAX_FILES: usize = 100_000;
const MAX_DEPTH: usize = 32;

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> ConvertError {
    let path = path.display().to_string();
    move |error| ConvertError::Io {
        path,
        reason: error.to_string(),
    }
}

#[derive(Default)]
struct Reader {
    files: BTreeMap<String, Vec<u8>>,
    bytes: u64,
    report: Report,
}

impl Reader {
    fn folder(&mut self, folder: &Path, prefix: &str, depth: usize) -> Result<(), ConvertError> {
        let mut entries = fs::read_dir(folder)
            .and_then(Iterator::collect::<io::Result<Vec<_>>>)
            .map_err(io_error(folder))?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                let shown = format!("{prefix}{}", name.to_string_lossy());
                self.report
                    .warn(&shown, "", "name is not UTF-8, not copied");
                continue;
            };
            let relative = format!("{prefix}{name}");
            // `file_type` does not follow links.
            let kind = entry.file_type().map_err(io_error(&path))?;
            if kind.is_symlink() {
                self.report
                    .warn(&relative, "", "symbolic link, not followed or copied");
            } else if name == ".gitkeep" {
                // It only keeps a folder that is empty.
            } else if name == ".recovery" {
                let message = "copies that the old editor made for a crash, not needed, not copied";
                self.report.info(&relative, "", message);
            } else if name.starts_with('.') {
                self.report.warn(&relative, "", "hidden entry, not copied");
            } else if kind.is_dir() {
                if depth == MAX_DEPTH {
                    return Err(ConvertError::invalid(
                        &relative,
                        "folders nested too deeply",
                    ));
                }
                self.folder(&path, &format!("{relative}/"), depth + 1)?;
            } else if kind.is_file() {
                let size = entry.metadata().map_err(io_error(&path))?.len();
                self.bytes = self.bytes.saturating_add(size);
                if self.bytes > MAX_BYTES || self.files.len() == MAX_FILES {
                    return Err(ConvertError::invalid(&relative, "the project is too large"));
                }
                let content = fs::read(&path).map_err(io_error(&path))?;
                self.files.insert(relative, content);
            } else {
                self.report
                    .warn(&relative, "", "not a regular file, not copied");
            }
        }
        Ok(())
    }
}

/// The absolute path without links, also for a path that does not exist yet.
fn real_path(path: &Path) -> Result<PathBuf, ConvertError> {
    let absolute = std::path::absolute(path).map_err(io_error(path))?;
    if absolute.components().any(|c| c == Component::ParentDir) {
        let reason = format!("{} contains `..`", path.display());
        return Err(ConvertError::Target(reason));
    }
    let mut existing = absolute.as_path();
    let mut missing = Vec::new();
    while existing.symlink_metadata().is_err() {
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            break;
        };
        missing.push(name);
        existing = parent;
    }
    let mut real = existing.canonicalize().map_err(io_error(existing))?;
    real.extend(missing.into_iter().rev());
    Ok(real)
}

/// Refuses a target that holds anything.
fn check_target(target: &Path) -> Result<(), ConvertError> {
    let Ok(metadata) = target.symlink_metadata() else {
        return Ok(());
    };
    let empty = metadata.is_dir()
        && fs::read_dir(target)
            .map_err(io_error(target))?
            .next()
            .is_none();
    if empty {
        Ok(())
    } else {
        let reason = format!("{} exists and is not an empty folder", target.display());
        Err(ConvertError::Target(reason))
    }
}

/// Writes `files` as the new folder `target`, which must be missing or empty.
///
/// They go into a temporary folder next to it first, so that a failure leaves nothing behind.
pub fn write_project(files: &BTreeMap<String, Vec<u8>>, target: &Path) -> Result<(), ConvertError> {
    check_target(target)?;
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(ConvertError::Target(format!("{}", target.display())));
    };
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(parent).map_err(io_error(parent))?;
    let temporary = parent.join(format!(
        ".{}.rowl-convert-{}",
        name.to_string_lossy(),
        std::process::id()
    ));
    // Fails if it exists, so only a folder made here is ever removed.
    fs::create_dir(&temporary).map_err(io_error(&temporary))?;
    let written = write_files(files, &temporary).and_then(|()| {
        if target.symlink_metadata().is_ok() {
            // Removes only an empty folder.
            fs::remove_dir(target).map_err(io_error(target))?;
        }
        fs::rename(&temporary, target).map_err(io_error(target))
    });
    if written.is_err() {
        // The first error is the one worth reporting.
        let _ = fs::remove_dir_all(&temporary);
    }
    written
}

fn write_files(files: &BTreeMap<String, Vec<u8>>, folder: &Path) -> Result<(), ConvertError> {
    for (name, content) in files {
        if !safe_path(name) {
            return Err(ConvertError::invalid(name, "unsafe file name"));
        }
        let path = folder.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(io_error(parent))?;
        }
        fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(content))
            .map_err(io_error(&path))?;
    }
    Ok(())
}

/// Converts the project in `source` into the new folder `target` and returns the report, which is
/// also written there as [`REPORT_FILE`]. `source` is only read.
pub fn convert_folder(source: &Path, target: &Path) -> Result<Vec<ReportLine>, ConvertError> {
    let real_source = source.canonicalize().map_err(io_error(source))?;
    check_target(target)?;
    let real_target = real_path(target)?;
    if real_target.starts_with(&real_source) || real_source.starts_with(&real_target) {
        let reason = "it and the source folder contain one another".to_owned();
        return Err(ConvertError::Target(reason));
    }
    let mut reader = Reader::default();
    reader.folder(&real_source, "", 0)?;
    let mut conversion = convert(&reader.files)?;
    let mut report = reader.report.0;
    report.append(&mut conversion.report);
    let text: String = report.iter().map(|line| format!("{line}\n")).collect();
    if conversion
        .files
        .insert(REPORT_FILE.to_owned(), text.clone().into_bytes())
        .is_some()
    {
        let mut all = Report(report);
        all.warn(REPORT_FILE, "", "replaced by the report of this conversion");
        report = all.0;
        let text: String = report.iter().map(|line| format!("{line}\n")).collect();
        conversion
            .files
            .insert(REPORT_FILE.to_owned(), text.into_bytes());
    }
    write_project(&conversion.files, &real_target)?;
    Ok(report)
}

use std::error::Error;
use std::fmt;

/// A validated, portable, relative path using `/` separators.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RelPath {
    inner: String,
}

/// An error returned for a rejected relative path.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct PathError {
    path: String,
}

impl PathError {
    /// Returns the rejected path text.
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid relative path: {:?}", self.path)
    }
}

impl Error for PathError {}

impl RelPath {
    /// Creates a validated relative path.
    pub fn new(path: &str) -> Result<Self, PathError> {
        validate(path)?;
        Ok(Self {
            inner: path.to_owned(),
        })
    }

    /// Returns the path as a string slice.
    pub fn as_str(&self) -> &str {
        &self.inner
    }

    /// Joins another relative path to this path.
    pub fn join(&self, other: &str) -> Result<Self, PathError> {
        Self::new(&format!("{}/{other}", self.inner))
    }

    /// Returns the parent path, if this path has more than one part.
    pub fn parent(&self) -> Option<Self> {
        let index = self.inner.rfind('/')?;
        let parent = self.inner.get(..index)?;
        Some(Self {
            inner: parent.to_owned(),
        })
    }

    /// Returns the final part of this path.
    pub fn file_name(&self) -> &str {
        self.inner.rsplit('/').next().unwrap_or(&self.inner)
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.inner)
    }
}

fn validate(path: &str) -> Result<(), PathError> {
    let make_error = || PathError {
        path: path.to_owned(),
    };
    if path.is_empty() || path.len() > 4096 || path.starts_with('/') || path.ends_with('/') {
        return Err(make_error());
    }
    let has_forbidden = path.chars().any(|ch| {
        let value = ch as u32;
        (value <= 0x1f || value == 0x7f)
            || matches!(ch, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    });
    if has_forbidden {
        return Err(make_error());
    }
    for part in path.split('/') {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.len() > 255
            || part.ends_with('.')
            || part.ends_with(' ')
        {
            return Err(make_error());
        }
        // Windows ignores spaces before the extension: `nul .txt` is the device too.
        let stem = part.split('.').next().unwrap_or(part).trim_end_matches(' ');
        if is_windows_device_name(stem) {
            return Err(make_error());
        }
    }
    Ok(())
}

fn is_windows_device_name(stem: &str) -> bool {
    [
        "CON",
        "PRN",
        "AUX",
        "NUL",
        "COM1",
        "COM2",
        "COM3",
        "COM4",
        "COM5",
        "COM6",
        "COM7",
        "COM8",
        "COM9",
        "LPT1",
        "LPT2",
        "LPT3",
        "LPT4",
        "LPT5",
        "LPT6",
        "LPT7",
        "LPT8",
        "LPT9",
        "CONIN$",
        "CONOUT$",
        "COM\u{b9}",
        "COM\u{b2}",
        "COM\u{b3}",
        "LPT\u{b9}",
        "LPT\u{b2}",
        "LPT\u{b3}",
    ]
    .iter()
    .any(|name| stem.eq_ignore_ascii_case(name))
}

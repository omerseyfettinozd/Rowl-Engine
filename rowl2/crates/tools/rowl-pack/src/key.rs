//! The secret of the author, by which updates of a game are known to be theirs.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use rowl_vfs::SigningKey;

use crate::export::Half;

/// Why there is no key.
#[derive(Debug)]
pub enum KeyError {
    /// The file cannot be read or written.
    File(io::Error),
    /// The file holds something else.
    NoKey,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(f, "{error}"),
            Self::NoKey => write!(f, "the file is no key"),
        }
    }
}

impl std::error::Error for KeyError {}

/// One secret for all systems, so that there is only one file to keep.
#[derive(Clone)]
pub struct AuthorKey([u8; 32]);

impl fmt::Debug for AuthorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthorKey")
    }
}

impl AuthorKey {
    /// The key made of these secret bytes.
    pub fn new(seed: [u8; 32]) -> Self {
        Self(seed)
    }

    /// Reads the key; makes one if there is no such file.
    pub fn open(path: &Path) -> Result<Self, KeyError> {
        let read = || match fs::read(path) {
            Ok(bytes) => bytes
                .try_into()
                .map(|seed| Some(Self(seed)))
                .map_err(|_| KeyError::NoKey),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(KeyError::File(error)),
        };
        if let Some(key) = read()? {
            return Ok(key);
        }
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).map_err(|error| KeyError::File(io::Error::other(error)))?;
        let folder = path.parent().filter(|folder| *folder != Path::new(""));
        if let Some(folder) = folder {
            fs::create_dir_all(folder).map_err(KeyError::File)?;
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let write = |mut file: fs::File| {
            file.write_all(&seed)?;
            file.sync_all()
        };
        // Half a key would be no key for ever, and two at once must end up with the same one.
        let half = Half::beside(path);
        options
            .open(&half.0)
            .and_then(write)
            .map_err(KeyError::File)?;
        let done = match fs::hard_link(&half.0, path) {
            // Not every disk can give a file two names.
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists && !path.exists() => {
                fs::rename(&half.0, path)
            }
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
            _ => Ok(()),
        };
        done.map_err(KeyError::File)?;
        read()?.ok_or(KeyError::NoKey)
    }

    /// What signs the package of the game.
    pub fn package(&self) -> SigningKey {
        SigningKey::from_bytes(&self.0)
    }

    /// What signs games for phones.
    pub(crate) fn phone(&self) -> p256::ecdsa::SigningKey {
        let mut seed = blake3::derive_key("rowl 2026-12 games for Android", &self.0);
        loop {
            // Hardly any 32 bytes are no key.
            if let Ok(key) = p256::ecdsa::SigningKey::from_slice(&seed) {
                return key;
            }
            seed = *blake3::hash(&seed).as_bytes();
        }
    }
}

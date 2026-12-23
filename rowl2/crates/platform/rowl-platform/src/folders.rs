//! Folders the system has for programs.

use std::env;
use std::path::PathBuf;

fn from(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env::var_os(variable)?);
    // The rules of these variables say to ignore relative paths.
    path.is_absolute().then_some(path)
}

/// Where a program of this user keeps what must not get lost, such as saves. Phones and
/// browsers have no such folder for all; there the program gets its place from the system.
pub fn user_data() -> Option<PathBuf> {
    if cfg!(windows) {
        from("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(from("HOME")?.join("Library/Application Support"))
    } else if cfg!(any(
        target_os = "android",
        target_os = "ios",
        target_arch = "wasm32"
    )) {
        None
    } else {
        from("XDG_DATA_HOME").or_else(|| Some(from("HOME")?.join(".local/share")))
    }
}

/// Where a program keeps what belongs to this one computer and is not copied to others.
pub fn user_state() -> Option<PathBuf> {
    if cfg!(windows) {
        from("LOCALAPPDATA")
    } else if cfg!(target_os = "linux") {
        from("XDG_STATE_HOME").or_else(|| Some(from("HOME")?.join(".local/state")))
    } else {
        user_data()
    }
}

use std::fmt::{self, Write as _};
use std::io::Write as _;

use tracing::field::{Field, Visit};

pub(crate) fn escape(out: &mut Vec<u8>, text: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = text.as_bytes();
    let mut clean_from = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte >= 0x20 && byte != b'"' && byte != b'\\' {
            continue;
        }
        out.extend_from_slice(&bytes[clean_from..index]);
        clean_from = index + 1;
        match byte {
            b'"' | b'\\' => out.extend_from_slice(&[b'\\', byte]),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            _ => out.extend_from_slice(&[
                b'\\',
                b'u',
                b'0',
                b'0',
                HEX[usize::from(byte >> 4)],
                HEX[usize::from(byte & 15)],
            ]),
        }
    }
    out.extend_from_slice(&bytes[clean_from..]);
}

pub(crate) fn string(out: &mut Vec<u8>, text: &str) {
    out.push(b'"');
    escape(out, text);
    out.push(b'"');
}

pub(crate) fn number(out: &mut Vec<u8>, value: impl fmt::Display) {
    // Writing into a Vec cannot fail.
    let _ = write!(out, "{value}");
}

// Escapes while formatting, so Debug values need no temporary String.
struct Escaped<'a>(&'a mut Vec<u8>);

impl fmt::Write for Escaped<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        escape(self.0, text);
        Ok(())
    }
}

/// Fields whose name begins like this never leave the program: what somebody wrote, for example.
pub(crate) const PRIVATE: &str = "private_";

/// Writes the members of the `data` object.
pub(crate) struct Fields<'a> {
    pub(crate) out: &'a mut Vec<u8>,
    pub(crate) first: bool,
}

impl Fields<'_> {
    /// Whether the value is wanted.
    fn key(&mut self, field: &Field) -> bool {
        if field.name().starts_with(PRIVATE) {
            return false;
        }
        if !self.first {
            self.out.push(b',');
        }
        self.first = false;
        string(self.out, field.name());
        self.out.push(b':');
        true
    }

    fn integer(&mut self, field: &Field, value: impl fmt::Display) {
        if self.key(field) {
            number(self.out, value);
        }
    }
}

impl Visit for Fields<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if !self.key(field) {
            return;
        }
        self.out.push(b'"');
        // A failing Debug impl leaves a shortened but still valid string.
        let _ = write!(Escaped(self.out), "{value:?}");
        self.out.push(b'"');
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if self.key(field) {
            string(self.out, value);
        }
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.integer(field, value);
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.integer(field, value);
    }

    fn record_i128(&mut self, field: &Field, value: i128) {
        self.integer(field, value);
    }

    fn record_u128(&mut self, field: &Field, value: u128) {
        self.integer(field, value);
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.integer(field, value);
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        if !self.key(field) {
            return;
        }
        if value.is_finite() {
            // Debug keeps the ".0", so a float stays a float for readers.
            let _ = write!(self.out, "{value:?}");
        } else {
            // JSON has no such numbers; a string keeps which one it was.
            let _ = write!(self.out, "\"{value}\"");
        }
    }
}

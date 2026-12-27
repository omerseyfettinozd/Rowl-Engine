//! In the place of `av1.rs` when the decoder was left out.

use crate::colors::Planes;

pub(crate) enum Decoder {}

pub(crate) enum Unpacked {}

impl Decoder {
    pub(crate) fn new(_: usize, _: [u32; 2]) -> Result<Self, String> {
        Err("this player was built without videos".to_owned())
    }

    pub(crate) fn feed(&mut self, _: &[u8], _: i64) -> Result<bool, String> {
        match *self {}
    }

    pub(crate) fn take(&mut self) -> Result<Option<Unpacked>, String> {
        match *self {}
    }

    pub(crate) fn flush(&mut self) {
        match *self {}
    }
}

impl Unpacked {
    pub(crate) fn time(&self) -> i64 {
        match *self {}
    }

    pub(crate) fn planes(&self) -> Option<Planes<'_>> {
        match *self {}
    }
}

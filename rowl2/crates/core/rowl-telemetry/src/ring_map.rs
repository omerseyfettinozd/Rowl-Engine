#![allow(unsafe_code)]

use std::fs::File;
use std::io;

use memmap2::{MmapMut, MmapOptions};

#[derive(Debug)]
pub(crate) struct RingMap {
    map: MmapMut,
    // Holds the exclusive lock for as long as the mapping lives.
    file: File,
}

impl RingMap {
    // The caller has locked the file and given it its final length.
    pub(crate) fn new(file: File) -> io::Result<Self> {
        // SAFETY: the exclusive lock keeps other ring owners from changing or truncating the
        // file while it is mapped, and this type never changes its length.
        let map = unsafe { MmapOptions::new().populate().map_mut(&file)? };
        Ok(Self { map, file })
    }

    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }

    pub(crate) fn bytes(&mut self) -> &mut [u8] {
        &mut self.map
    }
}

// Closing alone can leave the lock held by a child between its fork and exec.
impl Drop for RingMap {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

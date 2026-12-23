//! The C++ side. Everything here is told lengths that belong to its pointers.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::sync::Once;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Info {
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub uastc: u32,
    pub flags: u32,
    pub srgb: u32,
}

#[repr(C)]
struct Reader {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn rowl_basis_begin();
    fn rowl_basis_open(file: *const u8, size: u32, info: *mut Info) -> *mut Reader;
    fn rowl_basis_close(reader: *mut Reader);
    fn rowl_basis_level(
        reader: *mut Reader,
        level: u32,
        format: u32,
        out: *mut u8,
        units: u32,
    ) -> bool;
    fn rowl_basis_uastc(reader: *const Reader, level: u32, out: *mut u8, size: usize) -> bool;
    fn rowl_basis_blocks(from: *const u8, to: *mut u8, count: usize, format: u32) -> bool;
    fn rowl_basis_note(reader: *mut Reader, key: *const c_char, size: *mut usize) -> *const u8;
}

/// Everything else may be called only after this.
fn begin() {
    static BEGIN: Once = Once::new();
    // SAFETY: it fills tables, once and before anything reads them.
    BEGIN.call_once(|| unsafe { rowl_basis_begin() });
}

/// Turns UASTC into blocks of another format; only after a file was opened.
pub(crate) fn blocks(from: &[u8], to: &mut [u8], format: u32) -> bool {
    let count = from.len() / 16;
    // SAFETY: both have at least so many blocks of 16 bytes and are not the same memory. The
    // tables that are read were filled when the file was opened and are never changed.
    count <= to.len() / 16
        && unsafe { rowl_basis_blocks(from.as_ptr(), to.as_mut_ptr(), count, format) }
}

/// An open file.
pub(crate) struct File<'a> {
    reader: NonNull<Reader>,
    file: PhantomData<&'a [u8]>,
}

impl<'a> File<'a> {
    pub fn open(file: &'a [u8]) -> Option<(Self, Info)> {
        begin();
        let size = u32::try_from(file.len()).ok()?;
        let mut info = Info::default();
        // SAFETY: pointer and length are of one slice, which outlives `Self` by its lifetime.
        let reader = unsafe { rowl_basis_open(file.as_ptr(), size, &mut info) };
        let reader = NonNull::new(reader)?;
        let file = PhantomData;
        Some((Self { reader, file }, info))
    }

    /// `unit` is the number of bytes of a block or pixel.
    pub fn level(&mut self, level: u32, format: u32, unit: usize, out: &mut [u8]) -> bool {
        let Ok(units) = u32::try_from(out.len() / unit) else {
            return false;
        };
        // SAFETY: the reader is open, and nobody else has it. It checks the level, and that so
        // many blocks or pixels are enough for it.
        unsafe { rowl_basis_level(self.reader.as_ptr(), level, format, out.as_mut_ptr(), units) }
    }

    /// The blocks as they are in the file; only for one in UASTC.
    pub fn uastc(&self, level: u32, out: &mut [u8]) -> bool {
        // SAFETY: the reader is open; it checks the level and writes no more than fits.
        unsafe { rowl_basis_uastc(self.reader.as_ptr(), level, out.as_mut_ptr(), out.len()) }
    }

    pub fn note(&mut self, key: &CStr) -> Option<Vec<u8>> {
        let mut size = 0;
        // SAFETY: the reader is open and the key ends with a zero. The value belongs to the
        // reader and is copied before anything else is done with it.
        unsafe {
            let value = rowl_basis_note(self.reader.as_ptr(), key.as_ptr(), &mut size);
            (!value.is_null()).then(|| std::slice::from_raw_parts(value, size).to_vec())
        }
    }
}

impl Drop for File<'_> {
    fn drop(&mut self) {
        // SAFETY: it came from `rowl_basis_open` and is closed only here.
        unsafe { rowl_basis_close(self.reader.as_ptr()) }
    }
}

#[cfg(feature = "encoder")]
pub(crate) mod encoder {
    use std::ffi::{CStr, c_char};
    use std::sync::Once;

    #[repr(C)]
    struct Level {
        rgba: *const u8,
        width: u32,
        height: u32,
    }

    unsafe extern "C" {
        fn rowl_basis_begin_writing();
        fn rowl_basis_write(
            levels: *const Level,
            count: u32,
            uastc: bool,
            rdo: f32,
            threads: u32,
            key: *const c_char,
            value: *const c_char,
            size: *mut usize,
        ) -> *mut u8;
        fn rowl_basis_free(file: *mut u8);
    }

    /// `None` when a level does not have the bytes for its size, or when it does not work.
    pub fn write(
        levels: &[([u32; 2], Vec<u8>)],
        uastc: bool,
        rdo: f32,
        threads: u32,
        (key, value): (&CStr, &CStr),
    ) -> Option<Vec<u8>> {
        let fits = |([width, height], rgba): &([u32; 2], Vec<u8>)| {
            rgba.len() as u128 == u128::from(*width) * u128::from(*height) * 4
        };
        if levels.is_empty() || !levels.iter().all(fits) {
            return None;
        }
        let pointers = levels.iter().map(|([width, height], rgba)| Level {
            rgba: rgba.as_ptr(),
            width: *width,
            height: *height,
        });
        let pointers: Vec<Level> = pointers.collect();
        static BEGIN: Once = Once::new();
        super::begin();
        // SAFETY: it fills the tables of the encoder, once and before they are read. Those of
        // the reader are there already.
        BEGIN.call_once(|| unsafe { rowl_basis_begin_writing() });
        let mut size = 0;
        // SAFETY: each level has the bytes for its size, as was checked, and all live until the
        // end of the call; so do the two strings, which end with a zero.
        let file = unsafe {
            let count = pointers.len() as u32;
            rowl_basis_write(
                pointers.as_ptr(),
                count,
                uastc,
                rdo,
                threads.max(1),
                key.as_ptr(),
                value.as_ptr(),
                &mut size,
            )
        };
        if file.is_null() {
            return None;
        }
        // SAFETY: there are `size` bytes at `file`; they are copied and then given back once.
        unsafe {
            let bytes = std::slice::from_raw_parts(file, size).to_vec();
            rowl_basis_free(file);
            Some(bytes)
        }
    }
}

//! What Rust and the C++ of Luau and Basis Universal share.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout};
use std::ffi::c_void;

/// What `malloc` gives at least.
const PLAIN: usize = 8;

/// One memory needs one that shares it out, and C++ brings its own.
struct Shared;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn realloc(old: *mut c_void, size: usize) -> *mut c_void;
    fn aligned_alloc(align: usize, size: usize) -> *mut c_void;
    fn free(old: *mut c_void);
    fn __wasm_call_ctors();
}

// SAFETY: every pointer comes from the C library, which keeps the promises of `GlobalAlloc`:
// `malloc`, `calloc` and `realloc` align to `PLAIN`, and `aligned_alloc` to what it is told.
unsafe impl GlobalAlloc for Shared {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size();
        // SAFETY: the size is not 0. `aligned_alloc` wants a multiple of the alignment, which a
        // `Layout` leaves room for.
        let new = unsafe {
            match layout.align() {
                ..=PLAIN => malloc(size),
                align => aligned_alloc(align, size.next_multiple_of(align)),
            }
        };
        new.cast()
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if layout.align() <= PLAIN {
            // SAFETY: the size is not 0.
            return unsafe { calloc(1, layout.size()) }.cast();
        }
        // SAFETY: the caller keeps the promises of `alloc`, and so many bytes are there.
        unsafe {
            let new = self.alloc(layout);
            if !new.is_null() {
                new.write_bytes(0, layout.size());
            }
            new
        }
    }

    unsafe fn realloc(&self, old: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if layout.align() <= PLAIN {
            // SAFETY: `old` came from the C library, and the size is not 0.
            return unsafe { realloc(old.cast(), size) }.cast();
        }
        // SAFETY: the caller promises that `size` fits; both places have the bytes that are copied.
        unsafe {
            let new = self.alloc(Layout::from_size_align_unchecked(size, layout.align()));
            if !new.is_null() {
                new.copy_from_nonoverlapping(old, size.min(layout.size()));
                self.dealloc(old, layout);
            }
            new
        }
    }

    unsafe fn dealloc(&self, old: *mut u8, _: Layout) {
        // SAFETY: `old` came from the C library.
        unsafe { free(old.cast()) };
    }
}

#[global_allocator]
static MEMORY: Shared = Shared;

/// Starts the C++ side.
///
/// That it is called here also keeps the linker from starting it anew with every call from the
/// page, which would never end.
pub(crate) fn start() {
    // SAFETY: the page calls this once, before anything else.
    unsafe { __wasm_call_ctors() };
}

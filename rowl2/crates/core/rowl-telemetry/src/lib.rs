//! Collects tracing events as JSONL through the Sink interface.
#![deny(unsafe_code)]

mod format;
mod layer;
mod recorder;
#[cfg(not(target_family = "wasm"))]
mod ring;
#[cfg(not(target_family = "wasm"))]
mod ring_map;
mod sink;
#[cfg(not(target_family = "wasm"))]
mod sink_file;

/// The `tracing` layer that records events.
pub use layer::TelemetryLayer;
/// Setup, flushing and counters.
pub use recorder::{Builder, Handle, Stats};
/// The crash ring and its recovery.
#[cfg(not(target_family = "wasm"))]
pub use ring::{CrashRing, Recovered, RingError, recover};
/// Record destinations.
pub use sink::{MemorySink, Sink};
/// Rotating JSONL files.
#[cfg(not(target_family = "wasm"))]
pub use sink_file::{FileLimits, JsonlFileSink};

//! Game loop; brings the systems together.
#![deny(unsafe_code)]

mod module;
mod runtime;
mod telemetry;

pub use module::DataModule;
pub use runtime::{BuildError, Runtime, RuntimeBuilder};
pub use telemetry::TelemetryEvents;

//! Converts projects and saves of the old engine.
//!
//! [`convert`] is the pure core over an in-memory project; [`convert_folder`] does the same from
//! one folder into another. Every old field that does not arrive unchanged is named in the report,
//! and all new ids are derived from the old project, so converting twice gives the same bytes.
#![deny(unsafe_code)]
#![deny(missing_docs)]

mod assets;
mod components;
mod error;
mod fields;
mod folder;
mod project;
mod report;
mod save;
mod scene;
mod story;

pub use error::ConvertError;
pub use folder::{REPORT_FILE, convert_folder, write_project};
pub use project::{Conversion, convert};
pub use report::{ReportLine, Severity};
pub use save::convert_save;

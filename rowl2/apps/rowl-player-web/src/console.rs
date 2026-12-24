//! The log goes to the console of the browser.

use std::io::{self, Write};

use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn log(text: &str);
    #[wasm_bindgen(js_namespace = console)]
    fn error(text: &str);
}

/// Collects one entry of the log.
struct Entry(Vec<u8>);

impl Write for Entry {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        log(String::from_utf8_lossy(&self.0).trim_end());
    }
}

pub(crate) fn open() {
    std::panic::set_hook(Box::new(|why| error(&why.to_string())));
    // Every event of the game would be too much to read.
    let told = Targets::new()
        .with_default(tracing::Level::INFO)
        .with_target("rowl_runtime::telemetry", LevelFilter::OFF);
    let text = tracing_subscriber::fmt::layer()
        .with_writer(|| Entry(Vec::new()))
        .without_time()
        .with_ansi(false);
    tracing_subscriber::registry()
        .with(text.with_filter(told))
        .init();
}

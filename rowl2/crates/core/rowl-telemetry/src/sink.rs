use std::io;
use std::sync::{Arc, Mutex, PoisonError};

/// Receives finished JSONL records in order.
pub trait Sink: Send {
    /// Accepts one record (no newline); an error from here or `flush` counts everything unflushed as lost.
    fn write(&mut self, record: &str) -> io::Result<()>;

    /// Makes accepted records durable as far as the sink can.
    fn flush(&mut self) -> io::Result<()>;
}

/// Keeps records in memory; clones share the same storage.
#[derive(Clone, Debug, Default)]
pub struct MemorySink {
    records: Arc<Mutex<Vec<String>>>,
}

impl MemorySink {
    /// Returns a copy of everything received so far.
    pub fn records(&self) -> Vec<String> {
        self.records
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Sink for MemorySink {
    fn write(&mut self, record: &str) -> io::Result<()> {
        self.records
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(record.to_owned());
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

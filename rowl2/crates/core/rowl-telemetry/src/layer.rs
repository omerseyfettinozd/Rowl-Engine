use std::cell::RefCell;
use std::sync::Arc;

use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

use crate::format::Fields;
use crate::recorder::{Core, head, open_tail};

// A buffer that once held a huge event is not kept at that size.
const KEPT_CAPACITY: usize = 64 * 1024;

thread_local! {
    static SCRATCH: RefCell<Vec<u8>> = RefCell::new(Vec::with_capacity(1024));
}

/// Turns `tracing` events into telemetry records.
pub struct TelemetryLayer {
    pub(crate) core: Arc<Core>,
}

impl TelemetryLayer {
    fn record(&self, event: &Event<'_>, buffer: &mut Vec<u8>) {
        let meta = event.metadata();
        // Unnamed events get "event file:line" from tracing; the target says more.
        let kind = if meta.name().starts_with("event ") {
            meta.target()
        } else {
            meta.name()
        };
        buffer.clear();
        head(buffer);
        let split = buffer.len();
        open_tail(buffer, meta.level().as_str(), kind);
        event.record(&mut Fields {
            out: buffer,
            first: true,
        });
        buffer.extend_from_slice(b"}}");
        let (head, tail) = buffer.split_at(split);
        self.core.push(head, tail, kind);
        if buffer.capacity() > KEPT_CAPACITY {
            buffer.clear();
            buffer.shrink_to(KEPT_CAPACITY);
        }
    }
}

impl<S: Subscriber> Layer<S> for TelemetryLayer {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        // The fallback covers events emitted from inside a Debug impl or a thread destructor.
        let done = SCRATCH.try_with(|cell| match cell.try_borrow_mut() {
            Ok(mut buffer) => {
                self.record(event, &mut buffer);
                true
            }
            Err(_) => false,
        });
        if !matches!(done, Ok(true)) {
            self.record(event, &mut Vec::new());
        }
    }
}

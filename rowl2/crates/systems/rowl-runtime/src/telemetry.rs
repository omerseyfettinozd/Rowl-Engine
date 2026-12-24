use rowl_module::{EventRecord, EventSink, EventTypeDesc};

/// Writes the events meant for telemetry as `tracing` events, without their private fields.
#[derive(Clone, Copy, Debug, Default)]
pub struct TelemetryEvents;

impl EventSink for TelemetryEvents {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        if !desc.policy.telemetry || !tracing::enabled!(tracing::Level::INFO) {
            return;
        }
        let mut data = event.data.clone();
        data.retain(|name, _| !desc.private.contains(name));
        tracing::info!(
            name: "event",
            event = desc.name.as_str(),
            seq = event.seq,
            frame = event.frame,
            source = %event.source,
            data = serde_json::to_string(&data).unwrap_or_default().as_str(),
        );
    }
}

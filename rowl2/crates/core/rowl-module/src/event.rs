use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use rowl_schema::{FieldSchema, Value};

use crate::module::ModuleId;
use crate::system::Stage;

/// A registered event type; valid only for the assembly that gave it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EventTypeId(pub(crate) u32);

impl EventTypeId {
    /// Position in registration order.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Who may see an event besides systems.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EventPolicy {
    /// Scripts may listen to it.
    pub scripts: bool,
    /// It is passed to the editor.
    pub editor: bool,
    /// It is written to telemetry in development builds.
    pub telemetry: bool,
}

/// The description of an event type.
#[derive(Clone, Debug, PartialEq)]
pub struct EventTypeDesc {
    /// Full name, such as `author.mod.found`.
    pub name: String,
    /// What the data holds. Missing fields take their default.
    pub fields: Vec<FieldSchema>,
    /// Fields that telemetry leaves out, such as text the player typed.
    pub private: Vec<String>,
    /// Who may see it.
    pub policy: EventPolicy,
}

/// Something that happened.
#[derive(Clone, Debug, PartialEq)]
pub struct EventRecord {
    /// Unique in a session and rising.
    pub seq: u64,
    /// The frame it happened in.
    pub frame: u64,
    /// The stage it happened in; `None` before the first stage.
    pub stage: Option<Stage>,
    /// Its type.
    pub kind: EventTypeId,
    /// The module that emitted it.
    pub source: ModuleId,
    /// Fits the fields of its type.
    pub data: BTreeMap<String, Value>,
}

/// Takes events out of the engine, for telemetry or the editor. Called once per event, in order,
/// at the end of its frame.
pub trait EventSink: Send + 'static {
    /// Must not block.
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord);
}

/// The events of this frame and the one before.
#[derive(Debug)]
pub struct EventBus {
    types: Arc<[EventTypeDesc]>,
    queue: VecDeque<EventRecord>,
    next_seq: u64,
    frame: u64,
}

impl EventBus {
    pub(crate) fn new(types: Arc<[EventTypeDesc]>) -> Self {
        Self {
            types,
            queue: VecDeque::new(),
            next_seq: 0,
            frame: 0,
        }
    }

    /// The description of a type.
    pub fn desc(&self, kind: EventTypeId) -> Option<&EventTypeDesc> {
        self.types.get(kind.index())
    }

    /// Starts a frame; events from before the last one are gone.
    pub fn begin_frame(&mut self, frame: u64) {
        let last = self.frame;
        self.frame = frame;
        while self.queue.front().is_some_and(|event| event.frame < last) {
            self.queue.pop_front();
        }
    }

    /// Adds an event. The error lists what does not fit the type, as `path: reason`.
    pub fn emit(
        &mut self,
        source: &ModuleId,
        stage: Option<Stage>,
        kind: EventTypeId,
        mut data: BTreeMap<String, Value>,
    ) -> Result<(), Vec<String>> {
        let Some(desc) = self.types.get(kind.index()) else {
            return Err(vec!["unknown event type".to_owned()]);
        };
        let mut problems = rowl_schema::check_fields(&desc.fields, &data);
        // Events come from code, so an unknown name is a mistake and not data of a newer version.
        let unknown = |name: &&String| !desc.fields.iter().any(|field| field.name == **name);
        let unknown = data.keys().filter(unknown);
        problems.extend(unknown.map(|name| format!("{name}: unknown field")));
        if !problems.is_empty() {
            return Err(problems);
        }
        rowl_schema::fill_fields(&desc.fields, &mut data);
        self.queue.push_back(EventRecord {
            seq: self.next_seq,
            frame: self.frame,
            stage,
            kind,
            source: source.clone(),
            data,
        });
        self.next_seq += 1;
        Ok(())
    }

    /// Takes the events a system in `stage` has not seen, starting from its `cursor`.
    ///
    /// Events of this frame are visible to later stages only, the others see them in the next
    /// frame. So the order of systems within a stage never decides who sees what.
    pub(crate) fn unseen(
        &self,
        stage: Stage,
        cursor: &mut u64,
    ) -> impl Iterator<Item = &EventRecord> {
        let from = self.queue.partition_point(|event| event.seq < *cursor);
        // Stages run in order, so what is visible is always a run without gaps.
        let to = self
            .queue
            .partition_point(|event| event.frame < self.frame || event.stage < Some(stage));
        if let Some(last) = to.checked_sub(1).and_then(|last| self.queue.get(last)) {
            *cursor = (*cursor).max(last.seq + 1);
        }
        self.queue.range(from.min(to)..to)
    }

    /// Hands this frame's events to the sinks.
    pub fn drain_to(&self, sinks: &mut [Box<dyn EventSink>]) {
        let new = self.queue.iter().filter(|event| event.frame == self.frame);
        for event in new {
            if let Some(desc) = self.desc(event.kind) {
                sinks.iter_mut().for_each(|sink| sink.accept(desc, event));
            }
        }
    }
}

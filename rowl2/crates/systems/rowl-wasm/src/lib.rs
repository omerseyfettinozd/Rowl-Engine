//! Runs the plugins of mods: WebAssembly that computes something for a script (ADR 0010).
//!
//! A plugin sees no file, no net, no clock and no story, and it forgets everything between two
//! calls. So it gives the same answer after loading and going back, and on every machine; what has
//! to stay belongs into the variables of the story.
//!
//! What crosses the border is JSON as UTF-8. A plugin exports
//!
//! - its `memory`,
//! - `rowl_alloc(size: i32) -> i32`, which gives room for the arguments (0: there is none), and
//! - its functions, as `name(at: i32, size: i32) -> i64`: they find a list of the arguments there,
//!   and return where the answer lies, `at << 32 | size`. No answer is `0`.
//!
//! It may import `rowl.fail(at: i32, size: i32)`, which ends the call with a text for the author.
//! `_initialize`, which some compilers export, is called first.
#![deny(unsafe_code)]

use std::fmt;

use rowl_schema::Value;
use wasmi::errors::{ErrorKind, InstantiationError};
use wasmi::{
    Caller, CompilationMode, Config, EnforcedLimits, Engine, Error, Extern, Instance, Linker,
    Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TrapCode,
};

/// Larger files are refused.
pub const MAX_FILE: usize = 8 << 20;
/// Of the arguments and of the answer.
const MAX_TEXT: usize = 1 << 20;
const MAX_ERROR: usize = 1_000;

/// How much a call may take.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Steps, about a nanosecond each on a computer. They are counted and not measured, so a call
    /// ends at the same place everywhere.
    pub steps: u64,
    /// Bytes of its memory.
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            steps: 20_000_000,
            memory: 16 << 20,
        }
    }
}

/// Why a plugin gave no answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PluginError {
    /// It is no WebAssembly, or uses something of it that is not there.
    Broken(String),
    /// It wants something from outside that plugins do not get.
    Import(String),
    /// It has no function of this name, or it takes and returns something else.
    NoFunction(String),
    /// It took more steps than [`Limits::steps`].
    TooLong,
    /// It wanted more than [`Limits::memory`].
    TooMuchMemory,
    /// The arguments or the answer are too large.
    TooLarge,
    /// What it returned is no JSON.
    Answer(String),
    /// It said itself what is wrong.
    Failed(String),
    /// It did something that it cannot do, such as a division by zero.
    Stopped(String),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Broken(why) => write!(f, "the plugin cannot be read: {why}"),
            Self::Import(name) => write!(f, "the plugin wants `{name}`, which plugins do not get"),
            Self::NoFunction(name) => write!(f, "the plugin has no function `{name}`"),
            Self::TooLong => write!(f, "the plugin took too long"),
            Self::TooMuchMemory => write!(f, "the plugin wants too much memory"),
            Self::TooLarge => write!(f, "that is too much for a plugin"),
            Self::Answer(why) => write!(f, "the plugin gave an answer that is no JSON: {why}"),
            Self::Failed(why) => write!(f, "{why}"),
            Self::Stopped(why) => write!(f, "the plugin stopped: {why}"),
        }
    }
}

impl std::error::Error for PluginError {}

struct Call {
    limits: StoreLimits,
    failed: Option<String>,
}

/// A plugin that can be called.
pub struct Plugin {
    module: Module,
    linker: Linker<Call>,
    limits: Limits,
}

impl fmt::Debug for Plugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plugin").finish_non_exhaustive()
    }
}

fn cut(text: &str) -> String {
    let text = text.trim().replace(['\n', '\r'], " ");
    text[..text.floor_char_boundary(MAX_ERROR)].to_owned()
}

/// Tells the author what is wrong, from inside of the plugin.
fn fail(mut caller: Caller<'_, Call>, at: i32, size: i32) -> Result<(), Error> {
    let memory = caller.get_export("memory").and_then(Extern::into_memory);
    // Nobody reads more, and making room for it would cost the plugin nothing.
    let some = |text: &[u8]| text[..text.len().min(4 * MAX_ERROR)].to_vec();
    let text = memory.and_then(|memory| part(memory.data(&caller), at, size).map(some));
    let text = cut(&String::from_utf8_lossy(&text.unwrap_or_default()));
    caller.data_mut().failed = Some(if text.is_empty() {
        "the plugin failed without a text".to_owned()
    } else {
        text
    });
    Err(Error::new("failed"))
}

/// Pointers are unsigned, whatever the type says.
fn part(memory: &[u8], at: i32, size: i32) -> Option<&[u8]> {
    let (at, size) = (at.cast_unsigned() as usize, size.cast_unsigned() as usize);
    memory.get(at..at.checked_add(size)?)
}

impl Plugin {
    /// Reads and checks a plugin. Nothing of it runs yet.
    pub fn new(file: &[u8], limits: Limits) -> Result<Self, PluginError> {
        if file.len() > MAX_FILE {
            return Err(PluginError::TooLarge);
        }
        let mut config = Config::default();
        config
            .consume_fuel(true)
            // The limit is one for each of them.
            .wasm_multi_memory(false)
            // All of it is checked now, and the first call takes no longer than the next.
            .compilation_mode(CompilationMode::Eager)
            .enforced_limits(EnforcedLimits::strict())
            .ignore_custom_sections(true);
        let engine = Engine::new(&config);
        let broken = |error: Error| PluginError::Broken(cut(&error.to_string()));
        let module = Module::new(&engine, file).map_err(broken)?;
        let mut linker = Linker::new(&engine);
        linker
            .func_wrap("rowl", "fail", fail)
            .map_err(|error| broken(error.into()))?;
        for import in module.imports() {
            if (import.module(), import.name()) != ("rowl", "fail") {
                let name = format!("{}.{}", import.module(), import.name());
                return Err(PluginError::Import(cut(&name)));
            }
        }
        Ok(Self {
            module,
            linker,
            limits,
        })
    }

    /// Calls a function.
    pub fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, PluginError> {
        let text = serde_json::to_vec(arguments)
            .map_err(|error| PluginError::Answer(error.to_string()))?;
        let size = i32::try_from(text.len()).ok();
        let size = size.filter(|_| text.len() <= MAX_TEXT);
        let size = size.ok_or(PluginError::TooLarge)?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(self.limits.memory)
            .table_elements(100_000)
            .trap_on_grow_failure(true)
            .build();
        let call = Call {
            limits,
            failed: None,
        };
        let mut store = Store::new(self.module.engine(), call);
        store.limiter(|call| &mut call.limits);
        let done = store.set_fuel(self.limits.steps).and_then(|()| {
            let instance = self
                .linker
                .instantiate_and_start(&mut store, &self.module)?;
            Self::ask(&mut store, &instance, name, &text, size)
        });
        let answer = done.map_err(|error| why(&store, &error))??;
        if answer.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&answer)
            .map_err(|error| PluginError::Answer(cut(&error.to_string())))
    }

    fn ask(
        store: &mut Store<Call>,
        instance: &Instance,
        name: &str,
        text: &[u8],
        size: i32,
    ) -> Result<Result<Vec<u8>, PluginError>, Error> {
        let missing = |name: &str| Ok(Err(PluginError::NoFunction(name.to_owned())));
        let Ok(function) = instance.get_typed_func::<(i32, i32), i64>(&*store, name) else {
            return missing(name);
        };
        let Ok(alloc) = instance.get_typed_func::<i32, i32>(&*store, "rowl_alloc") else {
            return missing("rowl_alloc");
        };
        let memory: Option<Memory> = instance.get_memory(&*store, "memory");
        let Some(memory) = memory else {
            return missing("memory");
        };
        if let Ok(begin) = instance.get_typed_func::<(), ()>(&*store, "_initialize") {
            begin.call(&mut *store, ())?;
        }
        let at = alloc.call(&mut *store, size)?;
        if at == 0 {
            return Ok(Err(PluginError::TooMuchMemory));
        }
        memory.write(&mut *store, at.cast_unsigned() as usize, text)?;
        let answer = function.call(&mut *store, (at, size))?.cast_unsigned();
        #[allow(clippy::cast_possible_truncation, reason = "both halves")]
        let (at, size) = ((answer >> 32) as u32, answer as u32);
        if size as usize > MAX_TEXT {
            return Ok(Err(PluginError::TooLarge));
        }
        let answer = part(memory.data(&*store), at.cast_signed(), size.cast_signed());
        Ok(answer
            .map(<[u8]>::to_vec)
            .ok_or_else(|| PluginError::Answer("it lies outside of the memory".to_owned())))
    }
}

fn why(store: &Store<Call>, error: &Error) -> PluginError {
    if let Some(text) = &store.data().failed {
        return PluginError::Failed(text.clone());
    }
    match (error.as_trap_code(), error.kind()) {
        (Some(TrapCode::OutOfFuel), _) => PluginError::TooLong,
        (Some(TrapCode::GrowthOperationLimited), _)
        | (
            _,
            ErrorKind::Memory(_)
            | ErrorKind::Instantiation(InstantiationError::FailedToInstantiateMemory(_)),
        ) => PluginError::TooMuchMemory,
        _ => PluginError::Stopped(cut(&error.to_string())),
    }
}

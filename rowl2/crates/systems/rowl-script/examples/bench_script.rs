//! `cargo run --release -p rowl-script --example bench_script`: time of a call and of a condition.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::{Duration, Instant};

use rowl_schema::{Value, VarOp};
use rowl_script::{Limits, LuauScripts};
use rowl_story::{Pace, SceneScript, ScriptHost, ScriptMoment, StoryScripts};
use rowl_util::Id;

struct Vars(BTreeMap<String, Value>);

impl ScriptHost for Vars {
    fn get(&self, name: &str) -> Option<Value> {
        self.0.get(name).cloned()
    }

    fn set(&mut self, name: &str, value: &Value) -> Result<(), String> {
        self.0.insert(name.to_owned(), value.clone());
        Ok(())
    }

    fn apply(&mut self, name: &str, _: VarOp, _: &str, value: &Value) -> Result<(), String> {
        self.set(name, value)
    }

    fn scene(&self) -> &str {
        ""
    }

    fn look(&self, _: &str, _: &str) -> Result<Value, String> {
        Ok(Value::Null)
    }

    fn change(&mut self, _: &str, _: &str, _: &Value, _: Pace<'_>) -> Result<(), String> {
        Ok(())
    }

    fn sound(&mut self, _: BTreeMap<String, Value>) {}

    fn dice(&mut self) -> u64 {
        0
    }
}

fn measure(name: &str, count: usize, mut call: impl FnMut(usize)) {
    let mut times: Vec<Duration> = (0..count)
        .map(|n| {
            let start = Instant::now();
            call(n);
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    let at = |part: usize| times[(count * part / 1_000).min(count - 1)];
    println!(
        "{name}: median {:?}, p99 {:?}, max {:?}",
        at(500),
        at(990),
        at(1_000)
    );
}

fn main() -> Result<(), String> {
    let start = Instant::now();
    let engine = LuauScripts::new(Limits::default(), |_| Err("no files".to_owned()))?;
    println!("start: {:?}", start.elapsed());
    let mut vars = Vars(BTreeMap::from([("gold".to_owned(), Value::Int(1))]));
    let code = "function on_enter()
        local gold = tonumber(rowl.var_get('gold')) or 0
        rowl.var_set('gold', string.format('%d', gold + 1))
    end";
    let script = SceneScript {
        component: Id::new_v7(),
        owner: None,
        code: code.to_owned(),
        file: None,
        on_enter: String::new(),
        on_line: String::new(),
        on_exit: String::new(),
    };
    measure("on_enter", 100_000, |_| {
        engine
            .run(&script, ScriptMoment::Enter, &mut vars)
            .unwrap_or_default();
    });
    let get = |name: &str| vars.get(name);
    measure("condition", 100_000, |_| {
        black_box(engine.holds("math.max(gold, 1) >= 10", &get)).unwrap_or_default();
    });
    measure("new condition", 1_000, |n| {
        let source = format!("math.max(gold, {n}) >= 10");
        black_box(engine.holds(&source, &get)).unwrap_or_default();
    });
    Ok(())
}

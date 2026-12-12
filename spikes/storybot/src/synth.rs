//! Deterministic synthetic story generator for scale tests (state explosion, speed).
//! Shape: chapters of branching scenes that re-merge (typical visual novel "branch and bottleneck"),
//! boolean flags set on some branches, a gold counter, conditions on later choices.

use serde_json::{json, Value as J};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Worst case: `k` independent yes/no choices, each setting its own flag, re-merging after every choice,
/// followed by `tail` linear scenes. Only the last `read` flags are ever read (in the final choice).
/// Without pruning the bot sees 2^k states in every tail scene.
pub fn worst(k: usize, tail: usize, read: usize) -> (J, J, Vec<J>) {
    let mut vars = Vec::new();
    for f in 0..k {
        vars.push(json!({"name": format!("f{f}"), "type": "bool", "default": false}));
    }
    let mut scenes = Vec::new();
    let scene = |id: String, comps: Vec<J>, next: Vec<J>| json!({"format": "rowl.scene/1", "id": id, "title": id,
        "objects": [{"id": "o", "active": true, "components": comps}], "flow": {"next": next}});
    for i in 0..k {
        let after = if i + 1 < k { format!("c{}", i + 1) } else { "t0".to_string() };
        scenes.push(scene(format!("c{i}"), vec![json!({"type": "rowl.choice", "data": {"options": [
            {"id": format!("c{i}y"), "label": "evet", "to": format!("y{i}")},
            {"id": format!("c{i}n"), "label": "hayır", "to": after.clone()}]}})], vec![]));
        scenes.push(scene(format!("y{i}"), vec![json!({"type": "rowl.set_variables", "data": {"ops": [{"var": format!("f{i}"), "op": "set", "value": true}]}})],
            vec![json!({"id": "e", "to": after, "when": null})]));
    }
    for t in 0..tail {
        scenes.push(scene(format!("t{t}"), vec![], vec![json!({"id": "e", "to": if t + 1 < tail { format!("t{}", t + 1) } else { "final".into() }, "when": null})]));
    }
    let opts: Vec<J> = (k.saturating_sub(read)..k)
        .map(|f| json!({"id": format!("final{f}"), "label": format!("f{f}"), "to": "end", "when": format!("f{f}")}))
        .chain(std::iter::once(json!({"id": "finalx", "label": "hiçbiri", "to": "end"})))
        .collect();
    scenes.push(scene("final".into(), vec![json!({"type": "rowl.choice", "data": {"options": opts}})], vec![]));
    scenes.push(scene("end".into(), vec![], vec![]));
    (json!({"format": "rowl.project/1", "start_scene": "c0"}), json!({"format": "rowl.variables/1", "variables": vars}), scenes)
}

pub fn generate(n: usize, flags: usize, seed: u64) -> (J, J, Vec<J>) {
    let mut rng = Rng(seed.max(1) * 0x9E3779B97F4A7C15);
    let id = |i: usize| format!("s{i:05}");
    let mut vars = vec![json!({"name": "gold", "type": "int", "default": 0})];
    for f in 0..flags {
        vars.push(json!({"name": format!("f{f}"), "type": "bool", "default": false}));
    }
    vars.push(json!({"name": "seen_end", "type": "bool", "default": false, "scope": "persistent"}));

    let mut scenes = Vec::with_capacity(n);
    for i in 0..n {
        let mut comps = Vec::new();
        let mut ops = Vec::new();
        if rng.below(4) == 0 && flags > 0 {
            ops.push(json!({"var": format!("f{}", rng.below(flags as u64)), "op": "set", "value": true}));
        }
        if rng.below(3) == 0 {
            // Capped so the state space stays bounded the way real stories are (small integer ranges).
            ops.push(json!({"var": "gold", "op": "set", "value": (rng.below(4) * 5) as f64}));
        }
        if !ops.is_empty() {
            comps.push(json!({"type": "rowl.set_variables", "data": {"ops": ops}}));
        }
        let mut next = Vec::new();
        if i + 1 >= n {
            comps.push(json!({"type": "rowl.set_variables", "data": {"ops": [{"var": "seen_end", "op": "set", "value": true}]}}));
        } else if rng.below(3) == 0 {
            // Choice scene: 2–3 options jumping forward 1..=4 scenes.
            let k = 2 + rng.below(2) as usize;
            let mut opts = Vec::new();
            for o in 0..k {
                let to = (i + 1 + rng.below(4) as usize).min(n - 1);
                let when = match rng.below(5) {
                    0 if flags > 0 => J::String(format!("f{}", rng.below(flags as u64))),
                    1 => J::String(format!("gold >= {}", rng.below(4) * 5)),
                    2 if flags > 1 => J::String(format!("f{} and not f{}", rng.below(flags as u64), rng.below(flags as u64))),
                    3 => J::String("seen_end".into()),
                    _ => J::Null,
                };
                opts.push(json!({"id": format!("{}-o{o}", id(i)), "label": format!("{}-{o}", id(i)), "to": id(to), "when": when,
                    "if_false": if rng.below(2) == 0 { "locked" } else { "hidden" }}));
            }
            comps.push(json!({"type": "rowl.choice", "data": {"options": opts}}));
        } else {
            next.push(json!({"id": format!("{}-e", id(i)), "to": id(i + 1), "when": null}));
        }
        scenes.push(json!({
            "format": "rowl.scene/1", "id": id(i), "title": id(i),
            "objects": [{"id": format!("{}-o", id(i)), "active": true, "components": comps}],
            "flow": {"next": next}
        }));
    }
    (json!({"format": "rowl.project/1", "start_scene": id(0)}), json!({"format": "rowl.variables/1", "variables": vars}), scenes)
}

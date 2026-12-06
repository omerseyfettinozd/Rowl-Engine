//! Story bot: breadth-first search over (scene, variable state).
//!
//! Every reachable state is visited once, so every reachable branch is covered and the first
//! path to anything is the shortest one (useful as a repro for an agent or a human).
//! After an ending the bot restarts with persistent variables kept, so second-playthrough
//! unlocks are covered too.

use crate::expr::{eval, Value};
use crate::story::{IfFalse, OpKind, Story};
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub enum Step {
    Start,
    Choose { scene: u32, opt: u32 },
    Fallback { scene: u32, opt: u32 },
    Edge { scene: u32, edge: u32 },
    Restart { ending: u32 },
}

struct Node {
    parent: u32,
    step: Step,
}

#[derive(Default)]
pub struct Limits {
    pub max_states: usize,
    /// Reset variables that no later condition or read-modify op can observe (liveness).
    /// Flow and coverage stay identical; equivalent states merge.
    pub prune: bool,
    /// At most this many distinct states per scene (0 = no cap). BFS keeps the shortest ones.
    /// When hit, coverage is sampled, not exhaustive; the report says so.
    pub per_scene_cap: usize,
}

/// live[s][v]: variable v may still be read at or after arriving at scene s.
fn liveness(story: &Story) -> Vec<Vec<bool>> {
    let n = story.scenes.len();
    let nv = story.vars.len();
    let mut reads = vec![vec![false; nv]; n];
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, s) in story.scenes.iter().enumerate() {
        let mut add = |c: &Option<crate::story::Cond>| {
            if let Some(c) = c {
                match &c.expr {
                    Some(e) => {
                        let mut v = Vec::new();
                        crate::expr::reads(e, &mut v);
                        v.into_iter().for_each(|x| reads[i][x] = true);
                    }
                    // Unknown (scripted) condition may read anything.
                    None => reads[i].iter_mut().for_each(|x| *x = true),
                }
            }
        };
        for o in s.choices.iter().flatten() {
            add(&o.when);
            succ[i].extend(o.to);
        }
        for e in &s.next {
            add(&e.when);
            succ[i].extend(e.to);
        }
        for op in &s.ops {
            if !matches!(op.kind, OpKind::Set(_)) {
                reads[i][op.var] = true;
            }
        }
    }
    let mut live = reads.clone();
    loop {
        let mut changed = false;
        for i in (0..n).rev() {
            for &t in &succ[i] {
                for v in 0..nv {
                    if live[t][v] && !live[i][v] {
                        live[i][v] = true;
                        changed = true;
                    }
                }
            }
            // Any scene may end the game; persistent variables then flow into the next playthrough.
            for v in 0..nv {
                if story.vars[v].persistent && live[story.start][v] && !live[i][v] {
                    live[i][v] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            return live;
        }
    }
}

pub struct Issue {
    pub kind: &'static str,
    pub scene: usize,
    pub detail: String,
    pub node: u32,
}

pub struct Report {
    pub states: usize,
    pub truncated: bool,
    pub elapsed_ms: f64,
    pub scene_first: Vec<Option<u32>>,
    pub opt_taken: HashMap<(usize, usize), u32>,
    pub opt_locked_seen: HashSet<(usize, usize)>,
    pub edge_taken: HashSet<(usize, usize)>,
    pub endings: HashMap<usize, (u64, u32)>,
    pub issues: Vec<Issue>,
    pub capped_scenes: usize,
    nodes: Vec<Node>,
}

fn apply_ops(story: &Story, scene: usize, vars: &mut [Value]) -> Result<(), String> {
    for op in &story.scenes[scene].ops {
        let v = &mut vars[op.var];
        match &op.kind {
            OpKind::Set(x) => *v = x.clone(),
            OpKind::Add(d) => match v {
                Value::Num(n) => *n += d,
                other => return Err(format!("add: {} değişkeni sayı değil ({})", story.vars[op.var].name, other.type_name())),
            },
            OpKind::Push(x) => match v {
                Value::List(l) => l.push(x.clone()),
                _ => return Err(format!("push: {} liste değil", story.vars[op.var].name)),
            },
            OpKind::Remove(x) => match v {
                Value::List(l) => l.retain(|y| y != x),
                _ => return Err(format!("remove: {} liste değil", story.vars[op.var].name)),
            },
            OpKind::SetKey(k, x) => match v {
                Value::Map(m) => {
                    m.insert(k.clone(), x.clone());
                }
                _ => return Err(format!("set_key: {} sözlük değil", story.vars[op.var].name)),
            },
        }
    }
    Ok(())
}

fn encode(scene: usize, vars: &[Value]) -> Vec<u8> {
    let mut k = (scene as u32).to_le_bytes().to_vec();
    vars.iter().for_each(|v| v.encode(&mut k));
    k
}

pub fn explore(story: &Story, limits: &Limits) -> Report {
    let t0 = Instant::now();
    let n = story.scenes.len();
    let mut r = Report {
        states: 0,
        truncated: false,
        elapsed_ms: 0.0,
        scene_first: vec![None; n],
        opt_taken: HashMap::new(),
        opt_locked_seen: HashSet::new(),
        edge_taken: HashSet::new(),
        endings: HashMap::new(),
        issues: Vec::new(),
        capped_scenes: 0,
        nodes: Vec::new(),
    };
    let mut per_scene = vec![0usize; n];
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let mut queue: VecDeque<(usize, Vec<Value>, u32)> = VecDeque::new();
    let mut issue_seen: HashSet<(&'static str, usize, String)> = HashSet::new();
    let mut issue = |r: &mut Report, kind: &'static str, scene: usize, detail: String, node: u32| {
        if issue_seen.insert((kind, scene, detail.clone())) {
            r.issues.push(Issue { kind, scene, detail, node });
        }
    };

    let initial: Vec<Value> = story.vars.iter().map(|v| v.default.clone()).collect();
    let live = if limits.prune { Some(liveness(story)) } else { None };
    let mut push = |r: &mut Report, queue: &mut VecDeque<_>, scene: usize, mut vars: Vec<Value>, parent: u32, step: Step| {
        if let Some(live) = &live {
            for (v, val) in vars.iter_mut().enumerate() {
                if !live[scene][v] {
                    *val = story.vars[v].default.clone();
                }
            }
        }
        if limits.per_scene_cap > 0 && per_scene[scene] >= limits.per_scene_cap {
            if per_scene[scene] == limits.per_scene_cap {
                r.capped_scenes += 1;
                per_scene[scene] += 1;
            }
            return;
        }
        if seen.insert(encode(scene, &vars)) {
            per_scene[scene] += 1;
            r.nodes.push(Node { parent, step });
            let id = (r.nodes.len() - 1) as u32;
            queue.push_back((scene, vars, id));
        }
    };
    push(&mut r, &mut queue, story.start, initial, u32::MAX, Step::Start);

    while let Some((scene, mut vars, node)) = queue.pop_front() {
        r.states += 1;
        if r.states > limits.max_states {
            r.truncated = true;
            break;
        }
        r.scene_first[scene].get_or_insert(node);
        let sc = &story.scenes[scene];
        if let Err(e) = apply_ops(story, scene, &mut vars) {
            issue(&mut r, "op_error", scene, e, node);
            continue;
        }
        let check = |c: &Option<crate::story::Cond>| -> Result<bool, String> {
            match c {
                None => Ok(true),
                Some(c) => match &c.expr {
                    // Outside the subset: the bot cannot decide, assume reachable.
                    None => Ok(true),
                    Some(e) => eval(e, &vars).map(|v| v.truthy()).map_err(|err| format!("`{}`: {err}", c.src)),
                },
            }
        };

        let mut moved = false;
        let mut all_false = false;
        if let Some(opts) = &sc.choices {
            let mut avail = Vec::new();
            for (i, o) in opts.iter().enumerate() {
                match check(&o.when) {
                    Ok(true) => avail.push(i),
                    Ok(false) => {
                        if o.if_false == IfFalse::Locked {
                            r.opt_locked_seen.insert((scene, i));
                        }
                    }
                    Err(e) => issue(&mut r, "eval_error", scene, e, node),
                }
            }
            if avail.is_empty() && !opts.is_empty() {
                // veri-modeli §13.3: always option → flow.next → first option; warn `choice.all_false`.
                all_false = true;
                issue(&mut r, "choice_all_false", scene, String::new(), node);
                if let Some(i) = opts.iter().position(|o| o.always) {
                    if let Some(to) = opts[i].to {
                        push(&mut r, &mut queue, to, vars.clone(), node, Step::Fallback { scene: scene as u32, opt: i as u32 });
                        moved = true;
                    }
                }
            }
            for i in avail {
                r.opt_taken.entry((scene, i)).or_insert(node);
                if let Some(to) = opts[i].to {
                    push(&mut r, &mut queue, to, vars.clone(), node, Step::Choose { scene: scene as u32, opt: i as u32 });
                    moved = true;
                }
            }
        }
        if !moved {
            for (i, e) in sc.next.iter().enumerate() {
                match check(&e.when) {
                    Ok(true) => {
                        r.edge_taken.insert((scene, i));
                        if let Some(to) = e.to {
                            push(&mut r, &mut queue, to, vars.clone(), node, Step::Edge { scene: scene as u32, edge: i as u32 });
                            moved = true;
                        }
                        break;
                    }
                    Ok(false) => {}
                    Err(err) => {
                        issue(&mut r, "eval_error", scene, err, node);
                        break;
                    }
                }
            }
        }
        if !moved {
            if all_false {
                // Last resort of §13.3: the first option.
                if let Some(to) = sc.choices.as_ref().and_then(|o| o[0].to) {
                    push(&mut r, &mut queue, to, vars.clone(), node, Step::Fallback { scene: scene as u32, opt: 0 });
                    continue;
                }
            }
            let e = r.endings.entry(scene).or_insert((0, node));
            e.0 += 1;
            if !sc.next.is_empty() || sc.choices.as_ref().is_some_and(|o| !o.is_empty()) {
                issue(&mut r, "dead_end", scene, "çıkışı var ama hiçbir koşul tutmadı".into(), node);
            }
            // New playthrough: game variables reset, persistent ones kept.
            let restart: Vec<Value> = story
                .vars
                .iter()
                .zip(&vars)
                .map(|(d, v)| if d.persistent { v.clone() } else { d.default.clone() })
                .collect();
            push(&mut r, &mut queue, story.start, restart, node, Step::Restart { ending: scene as u32 });
        }
    }
    r.elapsed_ms = t0.elapsed().as_secs_f64() * 1e3;
    r
}

impl Report {
    /// Shortest list of player actions from a fresh start to `node`.
    pub fn path(&self, story: &Story, node: u32) -> Vec<String> {
        let mut steps = Vec::new();
        let mut cur = node;
        while cur != u32::MAX {
            let n = &self.nodes[cur as usize];
            let s = |i: u32| story.scenes[i as usize].title.clone();
            match n.step {
                Step::Start => {}
                Step::Choose { scene, opt } => steps.push(format!("{} → seç \"{}\"", s(scene), story.scenes[scene as usize].choices.as_ref().unwrap()[opt as usize].label)),
                Step::Fallback { scene, opt } => steps.push(format!("{} → (hepsi yanlış) \"{}\"", s(scene), story.scenes[scene as usize].choices.as_ref().unwrap()[opt as usize].label)),
                Step::Edge { scene, .. } => steps.push(format!("{} → devam", s(scene))),
                Step::Restart { ending } => steps.push(format!("[son: {}] ↻ yeniden başla", s(ending))),
            }
            cur = n.parent;
        }
        steps.reverse();
        steps
    }

    pub fn to_json(&self, story: &Story) -> serde_json::Value {
        let n_opts: usize = story.scenes.iter().map(|s| s.choices.as_ref().map_or(0, |c| c.len())).sum();
        let n_edges: usize = story.scenes.iter().map(|s| s.next.len()).sum();
        let reached = self.scene_first.iter().filter(|x| x.is_some()).count();
        let unreachable: Vec<_> = story
            .scenes
            .iter()
            .enumerate()
            .filter(|(i, _)| self.scene_first[*i].is_none())
            .map(|(_, s)| json!({"id": s.id, "title": s.title}))
            .collect();
        let mut never = Vec::new();
        for (si, s) in story.scenes.iter().enumerate() {
            if self.scene_first[si].is_none() {
                continue;
            }
            for (oi, o) in s.choices.iter().flatten().enumerate() {
                if !self.opt_taken.contains_key(&(si, oi)) {
                    never.push(json!({"scene": s.title, "option": o.label, "when": o.when.as_ref().map(|c| c.src.clone()),
                        "locked_shown": self.opt_locked_seen.contains(&(si, oi))}));
                }
            }
        }
        let mut endings: Vec<_> = self
            .endings
            .iter()
            .map(|(s, (count, node))| json!({"scene": story.scenes[*s].title, "states": count, "path": self.path(story, *node)}))
            .collect();
        endings.sort_by_key(|e| e["scene"].as_str().unwrap_or("").to_string());
        let issues: Vec<_> = self
            .issues
            .iter()
            .map(|i| json!({"kind": i.kind, "scene": story.scenes[i.scene].title, "detail": i.detail, "path": self.path(story, i.node)}))
            .collect();
        let p = |v: &Vec<crate::story::Problem>| v.iter().map(|p| json!({"scene": p.scene, "what": p.what})).collect::<Vec<_>>();
        json!({
            "format": "rowl.storybot-report/0",
            "states": self.states,
            "truncated": self.truncated,
            "capped_scenes": self.capped_scenes,
            "exhaustive": !self.truncated && self.capped_scenes == 0,
            "elapsed_ms": (self.elapsed_ms * 100.0).round() / 100.0,
            "coverage": {
                "scenes": {"reached": reached, "total": story.scenes.len()},
                "options": {"taken": self.opt_taken.len(), "total": n_opts},
                "edges": {"taken": self.edge_taken.len(), "total": n_edges},
            },
            "data_only": story.scripted.is_empty(),
            "unreachable_scenes": unreachable,
            "never_available_options": never,
            "endings": endings,
            "issues": issues,
            "load_problems": p(&story.problems),
            "scripted_conditions": p(&story.scripted),
        })
    }
}

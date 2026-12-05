//! Loads a K1-format project (`docs/design/veri-modeli.md` §3, §5, §6, §8) into a compact graph.
//! Only the parts that affect story flow are kept: variable ops, choices, `flow.next`.

use crate::expr::{self, Expr, ParseError, Value};
use serde_json::Value as J;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IfFalse {
    Hidden,
    Locked,
}

#[derive(Debug)]
pub struct Cond {
    pub src: String,
    /// `None` = the expression is outside the subset (story counts as scripted) or invalid.
    pub expr: Option<Expr>,
}

#[derive(Debug)]
pub struct Opt {
    pub id: String,
    pub label: String,
    pub to: Option<usize>,
    pub to_raw: String,
    pub when: Option<Cond>,
    pub if_false: IfFalse,
    pub always: bool,
}

#[derive(Debug)]
pub struct Edge {
    pub id: String,
    pub to: Option<usize>,
    pub to_raw: String,
    pub when: Option<Cond>,
}

#[derive(Debug)]
pub enum OpKind {
    Set(Value),
    Add(f64),
    Push(Value),
    Remove(Value),
    SetKey(String, Value),
}

#[derive(Debug)]
pub struct Op {
    pub var: usize,
    pub kind: OpKind,
}

#[derive(Debug)]
pub struct Scene {
    pub id: String,
    pub title: String,
    pub ops: Vec<Op>,
    pub choices: Option<Vec<Opt>>,
    pub next: Vec<Edge>,
}

#[derive(Debug)]
pub struct Var {
    pub name: String,
    pub default: Value,
    pub persistent: bool,
}

#[derive(Debug, Clone)]
pub struct Problem {
    pub scene: String,
    pub what: String,
}

#[derive(Debug)]
pub struct Story {
    pub start: usize,
    pub scenes: Vec<Scene>,
    pub vars: Vec<Var>,
    /// Load-time problems: broken links, unknown variables, syntax errors.
    pub problems: Vec<Problem>,
    /// Conditions outside the subset (K25: the story is "scripted").
    pub scripted: Vec<Problem>,
}

fn read(p: &Path) -> Result<J, String> {
    let s = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|e| e == "json") {
            out.push(p);
        }
    }
}

impl Story {
    pub fn load(dir: &Path) -> Result<Story, String> {
        let project = read(&dir.join("project.rowl.json"))?;
        let variables = read(&dir.join("variables.json"))?;
        let mut files = Vec::new();
        walk(dir, &mut files);
        let mut scene_json = Vec::new();
        for f in files {
            let j = read(&f)?;
            if j["format"] == "rowl.scene/1" {
                scene_json.push(j);
            }
        }
        Story::from_json(&project, &variables, &scene_json)
    }

    pub fn from_json(project: &J, variables: &J, scenes: &[J]) -> Result<Story, String> {
        let default_if_false = match project["default_if_false"].as_str() {
            Some("locked") => IfFalse::Locked,
            _ => IfFalse::Hidden,
        };
        let vars: Vec<Var> = variables["variables"]
            .as_array()
            .ok_or("variables.json: 'variables' yok")?
            .iter()
            .map(|v| Var {
                name: v["name"].as_str().unwrap_or("").to_string(),
                default: Value::from_json(&v["default"]),
                persistent: v["scope"] == "persistent",
            })
            .collect();
        let var_index: HashMap<String, usize> = vars.iter().enumerate().map(|(i, v)| (v.name.clone(), i)).collect();
        let scene_index: HashMap<String, usize> = scenes
            .iter()
            .enumerate()
            .map(|(i, s)| (s["id"].as_str().unwrap_or("").to_string(), i))
            .collect();

        let mut problems = Vec::new();
        let mut scripted = Vec::new();
        let lookup = |n: &str| var_index.get(n).copied();

        let cond = |scene: &str, src: &J, problems: &mut Vec<Problem>, scripted: &mut Vec<Problem>| -> Option<Cond> {
            let src = src.as_str()?;
            let expr = match expr::parse(src, &lookup) {
                Ok(e) => Some(e),
                Err(ParseError::Unsupported(w)) => {
                    scripted.push(Problem { scene: scene.into(), what: format!("`{src}`: {w}") });
                    None
                }
                Err(e) => {
                    problems.push(Problem { scene: scene.into(), what: format!("`{src}`: {e}") });
                    None
                }
            };
            Some(Cond { src: src.to_string(), expr })
        };

        let mut out = Vec::new();
        for s in scenes {
            let sid = s["id"].as_str().unwrap_or("").to_string();
            let title = s["title"].as_str().unwrap_or("").to_string();
            let link = |raw: &str, problems: &mut Vec<Problem>| {
                let r = scene_index.get(raw).copied();
                if r.is_none() {
                    problems.push(Problem { scene: sid.clone(), what: format!("kırık bağlantı → {raw}") });
                }
                r
            };
            let mut ops = Vec::new();
            let mut choices = None;
            for obj in s["objects"].as_array().into_iter().flatten() {
                if obj["active"] == false {
                    continue;
                }
                for c in obj["components"].as_array().into_iter().flatten() {
                    if c["enabled"] == false {
                        continue;
                    }
                    match c["type"].as_str() {
                        Some("rowl.set_variables") => {
                            for op in c["data"]["ops"].as_array().into_iter().flatten() {
                                let name = op["var"].as_str().unwrap_or("");
                                let Some(var) = lookup(name) else {
                                    problems.push(Problem { scene: sid.clone(), what: format!("bilinmeyen değişken: {name}") });
                                    continue;
                                };
                                let v = Value::from_json(&op["value"]);
                                let kind = match op["op"].as_str().unwrap_or("set") {
                                    "set" => OpKind::Set(v),
                                    "add" => OpKind::Add(op["value"].as_f64().unwrap_or(0.0)),
                                    "push" => OpKind::Push(v),
                                    "remove" => OpKind::Remove(v),
                                    "set_key" => OpKind::SetKey(op["key"].as_str().unwrap_or("").into(), v),
                                    other => {
                                        problems.push(Problem { scene: sid.clone(), what: format!("bilinmeyen işlem: {other}") });
                                        continue;
                                    }
                                };
                                ops.push(Op { var, kind });
                            }
                        }
                        Some("rowl.choice") if choices.is_none() => {
                            let mut v = Vec::new();
                            for o in c["data"]["options"].as_array().into_iter().flatten() {
                                let to_raw = o["to"].as_str().unwrap_or("").to_string();
                                v.push(Opt {
                                    id: o["id"].as_str().unwrap_or("").into(),
                                    label: o["label"].as_str().or(o["text"].as_str()).unwrap_or("").into(),
                                    to: link(&to_raw, &mut problems),
                                    to_raw,
                                    when: cond(&sid, &o["when"], &mut problems, &mut scripted),
                                    if_false: match o["if_false"].as_str() {
                                        Some("locked") => IfFalse::Locked,
                                        Some("hidden") => IfFalse::Hidden,
                                        _ => default_if_false,
                                    },
                                    always: o["always"] == true,
                                });
                            }
                            choices = Some(v);
                        }
                        _ => {}
                    }
                }
            }
            let mut next = Vec::new();
            for e in s["flow"]["next"].as_array().into_iter().flatten() {
                let to_raw = e["to"].as_str().unwrap_or("").to_string();
                next.push(Edge {
                    id: e["id"].as_str().unwrap_or("").into(),
                    to: link(&to_raw, &mut problems),
                    to_raw,
                    when: cond(&sid, &e["when"], &mut problems, &mut scripted),
                });
            }
            out.push(Scene { id: sid, title, ops, choices, next });
        }
        let start_raw = project["start_scene"].as_str().ok_or("project.rowl.json: start_scene yok")?;
        let start = *scene_index.get(start_raw).ok_or_else(|| format!("start_scene bulunamadı: {start_raw}"))?;
        Ok(Story { start, scenes: out, vars, problems, scripted })
    }
}

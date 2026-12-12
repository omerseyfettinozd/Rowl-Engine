//! Project loader over `AssetSource` (veri-modeli.md §3/§4/§5/§8).
//!
//! `AssetSource` cannot list directories, so `project.rowl.json` carries explicit
//! `scenes` / `characters` manifests ({id, path} entries). All schema errors are
//! returned as explicit Turkish messages naming file and field.

use crate::components::{Choice, Dialogue, Music, Sprite, Transform};
use crate::expr::{self, Expr, Value as ExprValue};
use serde_json::{Map, Value as Json};
use slice_frame::AssetSource;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IfFalse {
    Hidden,
    Locked,
}

#[derive(Clone, Debug)]
pub struct VarDef {
    pub id: String,
    pub name: String,
    pub ty: String,
    pub default: ExprValue,
    pub persistent: bool,
}

#[derive(Clone, Debug)]
pub struct CharacterDef {
    pub id: String,
    pub name: String,
    pub color: [f32; 4],
    pub image: String,
    pub flip_x: bool,
    pub tint: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct ParsedCond {
    pub src: String,
    pub expr: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialogueLine {
    pub content_id: String,
    pub text: String,
    pub voice: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ChoiceOptionDef {
    pub id: String,
    pub label: String,
    pub text: String,
    pub to: String,
    pub when: Option<ParsedCond>,
    pub if_false: IfFalse,
    pub always: bool,
    pub locked_hint: Option<String>,
    pub sfx: Option<String>,
}

#[derive(Clone, Debug)]
pub struct EdgeDef {
    pub id: String,
    pub to: String,
    pub when: Option<ParsedCond>,
}

#[derive(Clone, Debug)]
pub enum OpKind {
    Set(ExprValue),
    Add(f64),
    Sub(f64),
    Toggle,
    Push(ExprValue),
    Remove(ExprValue),
    SetKey(String, ExprValue),
}

#[derive(Clone, Debug)]
pub struct VarOp {
    pub var: usize,
    pub name: String,
    pub kind: OpKind,
}

#[derive(Clone, Debug)]
pub struct ObjectDef {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub component_ids: Vec<String>,
    pub transform: Option<Transform>,
    pub sprite: Option<Sprite>,
    pub character: Option<String>,
    pub dialogue: Option<Dialogue>,
    pub choice: Option<Choice>,
    pub music: Option<Music>,
    pub set_variables: Vec<VarOp>,
    pub script_file: Option<String>,
    pub sound: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SceneDef {
    pub id: String,
    pub title: String,
    pub objects: Vec<ObjectDef>,
    pub flow_next: Vec<EdgeDef>,
}

impl SceneDef {
    pub fn lines(&self) -> Vec<DialogueLine> {
        let mut out = Vec::new();
        for o in &self.objects {
            if o.active {
                if let Some(d) = &o.dialogue {
                    out.extend(d.lines.iter().cloned());
                }
            }
        }
        out
    }
    pub fn choice_options(&self) -> Option<Vec<ChoiceOptionDef>> {
        for o in &self.objects {
            if o.active {
                if let Some(c) = &o.choice {
                    return Some(c.options.clone());
                }
            }
        }
        None
    }
    pub fn music(&self) -> Option<Music> {
        for o in &self.objects {
            if o.active {
                if let Some(m) = &o.music {
                    return Some(m.clone());
                }
            }
        }
        None
    }
    pub fn set_ops(&self) -> Vec<VarOp> {
        let mut out = Vec::new();
        for o in &self.objects {
            if o.active {
                out.extend(o.set_variables.iter().cloned());
            }
        }
        out
    }
    pub fn script_file(&self) -> Option<String> {
        for o in &self.objects {
            if o.active {
                if let Some(f) = &o.script_file {
                    return Some(f.clone());
                }
            }
        }
        None
    }
    pub fn component_ids(&self) -> Vec<String> {
        let mut out = Vec::new();
        for o in &self.objects {
            out.extend(o.component_ids.iter().cloned());
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub game_id: String,
    pub game_version: String,
    pub name: String,
    pub start_scene: String,
    pub save_slots: u32,
    pub default_if_false: IfFalse,
    pub width: u32,
    pub height: u32,
    pub vars: Vec<VarDef>,
    pub var_by_name: HashMap<String, usize>,
    pub var_by_id: HashMap<String, usize>,
    pub scenes: Vec<SceneDef>,
    pub scene_by_id: HashMap<String, usize>,
    pub characters: Vec<CharacterDef>,
    pub char_by_id: HashMap<String, usize>,
    pub char_by_name: HashMap<String, usize>,
    pub redirects: BTreeMap<String, String>,
    pub component_ids: HashSet<String>,
}

impl Project {
    pub fn scene(&self, id: &str) -> Option<&SceneDef> {
        self.scene_by_id.get(id).map(|&i| &self.scenes[i])
    }
    pub fn character_by_speaker(&self, speaker: &str) -> Option<&CharacterDef> {
        if let Some(&i) = self.char_by_id.get(speaker) {
            return Some(&self.characters[i]);
        }
        self.char_by_name.get(speaker).map(|&i| &self.characters[i])
    }
    pub fn default_vars(&self) -> Vec<ExprValue> {
        self.vars.iter().map(|v| v.default.clone()).collect()
    }

    /// Convert a value to the declared variable type. `bool` in the result
    /// reports whether a representation conversion happened (e.g. "10" -> 10).
    pub fn convert_for_var(&self, def: &VarDef, v: ExprValue) -> Result<(ExprValue, bool), String> {
        let ty = def.ty.as_str();
        let vdesc = format!("{v:?}");
        let err = || format!("değişken {} ({}): değer türü uymuyor: {vdesc}", def.name, def.ty);
        match ty {
            "bool" => match v {
                ExprValue::Bool(b) => Ok((ExprValue::Bool(b), false)),
                ExprValue::Str(s) if s == "true" => Ok((ExprValue::Bool(true), true)),
                ExprValue::Str(s) if s == "false" => Ok((ExprValue::Bool(false), true)),
                _ => Err(err()),
            },
            "int" => match v {
                ExprValue::Num(n) if n.fract() == 0.0 => Ok((ExprValue::Num(n), false)),
                ExprValue::Str(s) => s
                    .trim()
                    .parse::<i64>()
                    .map(|i| (ExprValue::Num(i as f64), true))
                    .map_err(|_| err()),
                _ => Err(err()),
            },
            "float" => match v {
                ExprValue::Num(n) => Ok((ExprValue::Num(n), false)),
                ExprValue::Str(s) => s
                    .trim()
                    .parse::<f64>()
                    .map(|n| (ExprValue::Num(n), true))
                    .map_err(|_| err()),
                _ => Err(err()),
            },
            "string" => match v {
                ExprValue::Str(s) => Ok((ExprValue::Str(s), false)),
                ExprValue::Num(n) => Ok((ExprValue::Str(expr::num_to_str(n)), true)),
                ExprValue::Bool(b) => Ok((ExprValue::Str(b.to_string()), true)),
                _ => Err(err()),
            },
            t if t.starts_with("list<") => match v {
                ExprValue::List(_) => Ok((v, false)),
                ExprValue::Map(m) if m.is_empty() => Ok((ExprValue::Map(BTreeMap::new()), true)),
                _ => Err(err()),
            },
            t if t.starts_with("map<") => match v {
                ExprValue::Map(_) => Ok((v, false)),
                ExprValue::List(l) if l.is_empty() => Ok((ExprValue::Map(BTreeMap::new()), true)),
                _ => Err(err()),
            },
            _ => Err(format!("bilinmeyen değişken türü: {ty}")),
        }
    }

    pub fn apply_ops(&self, ops: &[VarOp], vars: &mut [ExprValue]) -> Result<(), String> {
        for op in ops {
            let def = &self.vars[op.var];
            let slot = &mut vars[op.var];
            match &op.kind {
                OpKind::Set(v) => {
                    let (c, _) = self.convert_for_var(def, v.clone())?;
                    *slot = c;
                }
                OpKind::Add(d) => match slot {
                    ExprValue::Num(n) => *n += *d,
                    other => return Err(format!("add: değişken {} sayı değil ({})", def.name, other.type_name())),
                },
                OpKind::Sub(d) => match slot {
                    ExprValue::Num(n) => *n -= *d,
                    other => return Err(format!("sub: değişken {} sayı değil ({})", def.name, other.type_name())),
                },
                OpKind::Toggle => match slot {
                    ExprValue::Bool(b) => *b = !*b,
                    other => return Err(format!("toggle: değişken {} bool değil ({})", def.name, other.type_name())),
                },
                OpKind::Push(v) => match slot {
                    ExprValue::List(l) => l.push(v.clone()),
                    other => return Err(format!("push: değişken {} liste değil ({})", def.name, other.type_name())),
                },
                OpKind::Remove(v) => match slot {
                    ExprValue::List(l) => l.retain(|y| y != v),
                    other => return Err(format!("remove: değişken {} liste değil ({})", def.name, other.type_name())),
                },
                OpKind::SetKey(k, v) => match slot {
                    ExprValue::Map(m) => {
                        m.insert(k.clone(), v.clone());
                    }
                    other => return Err(format!("set_key: değişken {} sözlük değil ({})", def.name, other.type_name())),
                },
            }
        }
        Ok(())
    }
}

pub fn load<S: AssetSource + ?Sized>(src: &S) -> Result<Project, String> {
    let project_json = read_json(src, "project.rowl.json")?;
    let pobj = obj(&project_json, "project.rowl.json")?;
    let format = s_req(pobj, "format", "project.rowl.json")?;
    if format != "rowl.project/1" {
        return Err(format!("project.rowl.json: format '{format}' beklenmeyen, 'rowl.project/1' olmalı"));
    }
    let game_id = s_req(pobj, "game_id", "project.rowl.json")?;
    check_uuid(&game_id, "project.rowl.json: game_id")?;
    let name = match s_opt(pobj, "name", "project.rowl.json")? {
        Some(n) => n,
        None => s_opt(pobj, "ad", "project.rowl.json")?.ok_or("project.rowl.json: 'name' (ya da 'ad') alanı yok")?,
    };
    let game_version = s_opt(pobj, "version", "project.rowl.json")?
        .or_else(|| pobj.get("game_version").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "1.0.0".to_string());
    let start_scene = s_req(pobj, "start_scene", "project.rowl.json")?;
    check_uuid(&start_scene, "project.rowl.json: start_scene")?;
    let save_slots: u32 = match pobj.get("save_slots") {
        None => 3,
        Some(v) => {
            let n = v.as_u64().ok_or("project.rowl.json: save_slots tam sayı olmalı")?;
            if n == 0 || n > 99 {
                return Err(format!("project.rowl.json: save_slots geçersiz: {n} (1..=99 olmalı)"));
            }
            n as u32
        }
    };
    let default_if_false = match s_opt(pobj, "default_if_false", "project.rowl.json")?.as_deref() {
        Some("locked") => IfFalse::Locked,
        Some("hidden") | None => IfFalse::Hidden,
        Some(other) => return Err(format!("project.rowl.json: default_if_false '{other}' geçersiz ('hidden'|'locked')")),
    };
    let (width, height) = match pobj.get("resolution") {
        None => (1920, 1080),
        Some(r) => {
            let w = r.get("width").and_then(|v| v.as_u64()).ok_or("project.rowl.json: resolution.width yok")?;
            let h = r.get("height").and_then(|v| v.as_u64()).ok_or("project.rowl.json: resolution.height yok")?;
            if w == 0 || h == 0 {
                return Err("project.rowl.json: resolution 0 olamaz".into());
            }
            (w as u32, h as u32)
        }
    };

    let redirects_json = read_json(src, "redirects.json")?;
    let redirects = parse_redirects(&redirects_json, "redirects.json")?;

    let vars_json = read_json(src, "variables.json")?;
    let (vars, var_by_name, var_by_id) = parse_variables(&vars_json)?;

    let char_manifest = manifest_entries(&project_json, "characters")?;
    let mut characters = Vec::new();
    let mut char_by_id: HashMap<String, usize> = HashMap::new();
    let mut char_by_name: HashMap<String, usize> = HashMap::new();
    for (want_id, path) in &char_manifest {
        let cj = read_json(src, path)?;
        let c = parse_character(&cj, path)?;
        if let Some(w) = want_id {
            if *w != c.id {
                return Err(format!("{path}: manifest kimliği {w} ama dosya kimliği {}", c.id));
            }
        }
        if char_by_id.contains_key(&c.id) {
            return Err(format!("{path}: yinelenen karakter kimliği {}", c.id));
        }
        if char_by_name.contains_key(&c.name) {
            return Err(format!("{path}: yinelenen karakter adı {}", c.name));
        }
        char_by_name.insert(c.name.clone(), characters.len());
        char_by_id.insert(c.id.clone(), characters.len());
        characters.push(c);
    }

    let scene_manifest = manifest_entries(&project_json, "scenes")?;
    if scene_manifest.is_empty() {
        return Err("project.rowl.json: 'scenes' listesi boş ya da yok".into());
    }
    let mut scenes = Vec::new();
    let mut scene_by_id: HashMap<String, usize> = HashMap::new();
    let mut component_ids: HashSet<String> = HashSet::new();
    for (want_id, path) in &scene_manifest {
        let sj = read_json(src, path)?;
        let scene = parse_scene(&sj, path, &var_by_name, default_if_false)?;
        if let Some(w) = want_id {
            if *w != scene.id {
                return Err(format!("{path}: manifest kimliği {w} ama sahne kimliği {}", scene.id));
            }
        }
        if scene_by_id.contains_key(&scene.id) {
            return Err(format!("{path}: yinelenen sahne kimliği {}", scene.id));
        }
        for cid in scene.component_ids() {
            component_ids.insert(cid);
        }
        scene_by_id.insert(scene.id.clone(), scenes.len());
        scenes.push(scene);
    }

    if !scene_by_id.contains_key(&start_scene) {
        return Err(format!("project.rowl.json: start_scene bulunamadı: {start_scene}"));
    }
    for scene in &scenes {
        for o in &scene.objects {
            if let Some(def) = &o.character {
                if !char_by_id.contains_key(def) {
                    return Err(format!(
                        "sahne {}: nesne {} bilinmeyen karakter tanımına bakıyor: {def}",
                        scene.title, o.id
                    ));
                }
            }
            if let Some(opts) = &o.choice {
                for opt in &opts.options {
                    if !scene_by_id.contains_key(&opt.to) {
                        return Err(format!(
                            "sahne {}: seçim '{}' olmayan sahneye gidiyor: {}",
                            scene.title, opt.label, opt.to
                        ));
                    }
                }
            }
        }
        for e in &scene.flow_next {
            if !scene_by_id.contains_key(&e.to) {
                return Err(format!("sahne {}: akış kenarı olmayan sahneye gidiyor: {}", scene.title, e.to));
            }
        }
        if let Some(f) = scene.script_file() {
            src.read(&f).map_err(|e| format!("sahne {}: betik okunamadı ({f}): {e}", scene.title))?;
        }
    }
    for (from, to) in &redirects {
        // Zincirleme yönlendirme (§13.2): ara sahne silinmiş olabilir; yalnız
        // zincirin sonu var olan bir sahneye varıyorsa kabul edilir.
        let mut cur = to.clone();
        let mut visited: HashSet<String> = HashSet::from([from.clone()]);
        loop {
            if scene_by_id.contains_key(&cur) {
                break;
            }
            if !visited.insert(cur.clone()) {
                return Err(format!("redirects.json: {from} -> {to}: yönlendirme döngüsü var"));
            }
            match redirects.get(&cur) {
                Some(next) => cur = next.clone(),
                None => {
                    return Err(format!("redirects.json: {from} -> {to}: hedef sahne projede yok"));
                }
            }
        }
    }

    Ok(Project {
        game_id,
        game_version,
        name,
        start_scene,
        save_slots,
        default_if_false,
        width,
        height,
        vars,
        var_by_name,
        var_by_id,
        scenes,
        scene_by_id,
        characters,
        char_by_id,
        char_by_name,
        redirects,
        component_ids,
    })
}

fn read_json<S: AssetSource + ?Sized>(src: &S, path: &str) -> Result<Json, String> {
    let bytes = src.read(path)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{path}: JSON hatası: {e}"))
}

fn obj<'a>(v: &'a Json, ctx: &str) -> Result<&'a Map<String, Json>, String> {
    v.as_object().ok_or_else(|| format!("{ctx}: kök JSON nesnesi olmalı"))
}

fn s_req(o: &Map<String, Json>, key: &str, ctx: &str) -> Result<String, String> {
    match o.get(key) {
        Some(Json::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("{ctx}: '{key}' metin olmalı")),
        None => Err(format!("{ctx}: '{key}' alanı yok")),
    }
}

fn s_opt(o: &Map<String, Json>, key: &str, ctx: &str) -> Result<Option<String>, String> {
    match o.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("{ctx}: '{key}' metin olmalı")),
    }
}

fn b_opt(o: &Map<String, Json>, key: &str, ctx: &str) -> Result<Option<bool>, String> {
    match o.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("{ctx}: '{key}' bool olmalı")),
    }
}

fn arr_req<'a>(o: &'a Map<String, Json>, key: &str, ctx: &str) -> Result<&'a Vec<Json>, String> {
    match o.get(key) {
        Some(Json::Array(a)) => Ok(a),
        Some(_) => Err(format!("{ctx}: '{key}' dizi olmalı")),
        None => Err(format!("{ctx}: '{key}' alanı yok")),
    }
}

fn check_uuid(v: &str, ctx: &str) -> Result<(), String> {
    let parts: Vec<&str> = v.split('-').collect();
    let lens = [8usize, 4, 4, 4, 12];
    let ok = parts.len() == 5
        && parts.iter().zip(lens.iter()).all(|(p, &l)| p.len() == l && p.bytes().all(|b| b.is_ascii_hexdigit()));
    if ok {
        Ok(())
    } else {
        Err(format!("{ctx}: '{v}' geçerli bir UUID değil"))
    }
}

fn check_asset(v: &str, ctx: &str) -> Result<(), String> {
    if v.starts_with("asset:") {
        Ok(())
    } else {
        Err(format!("{ctx}: '{v}' 'asset:' ile başlamalı"))
    }
}

fn f64_of(v: &Json, ctx: &str) -> Result<f64, String> {
    v.as_f64().ok_or_else(|| format!("{ctx}: sayı olmalı"))
}

fn arr2(v: &Json, ctx: &str) -> Result<[f32; 2], String> {
    let a = v.as_array().ok_or_else(|| format!("{ctx}: [x, y] dizisi olmalı"))?;
    if a.len() != 2 {
        return Err(format!("{ctx}: dizi uzunluğu 2 olmalı, gelen {}", a.len()));
    }
    Ok([f64_of(&a[0], ctx)? as f32, f64_of(&a[1], ctx)? as f32])
}

fn arr4(v: &Json, ctx: &str) -> Result<[f32; 4], String> {
    let a = v.as_array().ok_or_else(|| format!("{ctx}: [r, g, b, a] dizisi olmalı"))?;
    if a.len() != 4 {
        return Err(format!("{ctx}: dizi uzunluğu 4 olmalı, gelen {}", a.len()));
    }
    let mut out = [0f32; 4];
    for (i, x) in a.iter().enumerate() {
        let n = f64_of(x, ctx)?;
        if !(0.0..=1.0).contains(&n) {
            return Err(format!("{ctx}: renk bileşeni 0..=1 aralığında olmalı: {n}"));
        }
        out[i] = n as f32;
    }
    Ok(out)
}

fn manifest_entries(project: &Json, key: &str) -> Result<Vec<(Option<String>, String)>, String> {
    let ctx = format!("project.rowl.json: {key}");
    let Some(v) = project.get(key) else { return Ok(Vec::new()) };
    let arr = v.as_array().ok_or_else(|| format!("{ctx} dizi olmalı"))?;
    let mut out = Vec::new();
    for item in arr {
        match item {
            Json::String(s) => out.push((None, s.clone())),
            Json::Object(o) => {
                let path = s_opt(o, "path", &ctx)?.or_else(|| o.get("file").and_then(|x| x.as_str()).map(|s| s.to_string()));
                let path = path.ok_or_else(|| format!("{ctx}: girdide 'path' yok"))?;
                let id = s_opt(o, "id", &ctx)?;
                out.push((id, path));
            }
            _ => return Err(format!("{ctx}: girdi metin ya da nesne olmalı")),
        }
    }
    Ok(out)
}

fn parse_redirects(v: &Json, ctx: &str) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut add = |map: &mut BTreeMap<String, String>, from: String, to: String| -> Result<(), String> {
        check_uuid(&from, &format!("{ctx}: kaynak"))?;
        check_uuid(&to, &format!("{ctx}: hedef"))?;
        map.insert(from, to);
        Ok(())
    };
    match v {
        Json::Array(arr) => {
            for item in arr {
                let o = item.as_object().ok_or_else(|| format!("{ctx}: dizi girdisi nesne olmalı"))?;
                let from = s_opt(o, "from", ctx)?
                    .or_else(|| o.get("scene").and_then(|x| x.as_str()).map(|s| s.to_string()))
                    .or_else(|| o.get("old").and_then(|x| x.as_str()).map(|s| s.to_string()))
                    .ok_or_else(|| format!("{ctx}: yönlendirmede 'from' yok"))?;
                let to = s_opt(o, "to", ctx)?
                    .or_else(|| o.get("target").and_then(|x| x.as_str()).map(|s| s.to_string()))
                    .or_else(|| o.get("new").and_then(|x| x.as_str()).map(|s| s.to_string()))
                    .ok_or_else(|| format!("{ctx}: yönlendirmede 'to' yok"))?;
                add(&mut map, from, to)?;
            }
        }
        Json::Object(o) => {
            if let Some(inner) = o.get("redirects") {
                return parse_redirects(inner, ctx);
            }
            for (k, val) in o {
                if k == "format" {
                    continue;
                }
                let to = val.as_str().ok_or_else(|| format!("{ctx}: '{k}' hedefi metin olmalı"))?;
                add(&mut map, k.clone(), to.to_string())?;
            }
        }
        _ => return Err(format!("{ctx}: kök dizi ya da nesne olmalı")),
    }
    Ok(map)
}

fn default_value(ty: &str, v: &Json, ctx: &str) -> Result<ExprValue, String> {
    let ok = match ty {
        "bool" => matches!(v, Json::Bool(_)),
        "int" => v.as_i64().is_some() || v.as_f64().is_some_and(|n| n.fract() == 0.0),
        "float" => v.is_number(),
        "string" => v.is_string(),
        t if t.starts_with("list<") && t.ends_with('>') => v.is_array(),
        t if t.starts_with("map<") && t.ends_with('>') => v.is_object(),
        other => return Err(format!("{ctx}: bilinmeyen değişken türü '{other}'")),
    };
    if ok {
        Ok(ExprValue::from_json(v))
    } else {
        Err(format!("{ctx}: varsayılan değer '{ty}' türüne uymuyor: {v}"))
    }
}

fn parse_variables(v: &Json) -> Result<(Vec<VarDef>, HashMap<String, usize>, HashMap<String, usize>), String> {
    let ctx = "variables.json";
    let o = obj(v, ctx)?;
    let format = s_req(o, "format", ctx)?;
    if format != "rowl.variables/1" {
        return Err(format!("variables.json: format '{format}' beklenmeyen, 'rowl.variables/1' olmalı"));
    }
    let arr = arr_req(o, "variables", ctx)?;
    let mut vars = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for item in arr {
        let vo = item.as_object().ok_or("variables.json: değişken girdisi nesne olmalı")?;
        let id = s_req(vo, "id", ctx)?;
        check_uuid(&id, "variables.json: değişken id")?;
        let name = s_req(vo, "name", ctx)?;
        if name.is_empty() {
            return Err("variables.json: değişken adı boş".into());
        }
        let ty = s_req(vo, "type", ctx)?;
        let def_json = vo.get("default").ok_or_else(|| format!("variables.json: '{name}' için 'default' yok"))?.clone();
        let default = default_value(&ty, &def_json, &format!("variables.json: '{name}'"))?;
        let scope = s_opt(vo, "scope", ctx)?;
        let persistent = match scope.as_deref() {
            None | Some("game") => false,
            Some("persistent") => true,
            Some(other) => return Err(format!("variables.json: '{name}' bilinmeyen kapsam '{other}'")),
        };
        if by_name.contains_key(&name) {
            return Err(format!("variables.json: yinelenen değişken adı '{name}'"));
        }
        if by_id.contains_key(&id) {
            return Err(format!("variables.json: yinelenen değişken kimliği '{id}'"));
        }
        by_name.insert(name.clone(), vars.len());
        by_id.insert(id.clone(), vars.len());
        vars.push(VarDef { id, name, ty, default, persistent });
    }
    Ok((vars, by_name, by_id))
}

fn parse_character(v: &Json, path: &str) -> Result<CharacterDef, String> {
    let o = obj(v, path)?;
    let format = s_req(o, "format", path)?;
    if format != "rowl.character/1" {
        return Err(format!("{path}: format '{format}' beklenmeyen, 'rowl.character/1' olmalı"));
    }
    let id = s_req(o, "id", path)?;
    check_uuid(&id, &format!("{path}: id"))?;
    let name = s_req(o, "name", path)?;
    let color_v = o.get("color").ok_or_else(|| format!("{path}: 'color' yok"))?;
    let color = arr4(color_v, &format!("{path}: color"))?;
    let image = s_req(o, "image", path)?;
    check_asset(&image, &format!("{path}: image"))?;
    let flip_x = b_opt(o, "flip_x", path)?.unwrap_or(false);
    let tint = match o.get("tint") {
        None | Some(Json::Null) => [1.0, 1.0, 1.0, 1.0],
        Some(t) => arr4(t, &format!("{path}: tint"))?,
    };
    Ok(CharacterDef { id, name, color, image, flip_x, tint })
}

fn parse_when(src: Option<String>, ctx: &str, vars: &HashMap<String, usize>) -> Result<Option<ParsedCond>, String> {
    let Some(src) = src else { return Ok(None) };
    let expr = expr::parse(&src, &|n: &str| vars.get(n).copied())
        .map_err(|e| format!("{ctx}: koşul '{src}' değerlendirilemedi: {e}"))?;
    Ok(Some(ParsedCond { src, expr }))
}

fn parse_scene(
    v: &Json,
    path: &str,
    vars: &HashMap<String, usize>,
    default_if_false: IfFalse,
) -> Result<SceneDef, String> {
    let o = obj(v, path)?;
    let format = s_req(o, "format", path)?;
    if format != "rowl.scene/1" {
        return Err(format!("{path}: format '{format}' beklenmeyen, 'rowl.scene/1' olmalı"));
    }
    let id = s_req(o, "id", path)?;
    check_uuid(&id, &format!("{path}: id"))?;
    let title = s_opt(o, "title", path)?.unwrap_or_default();
    let objects_json = arr_req(o, "objects", path)?;
    let mut objects = Vec::new();
    for item in objects_json {
        let oo = item.as_object().ok_or_else(|| format!("{path}: nesne girdisi nesne olmalı"))?;
        let oid = s_req(oo, "id", path)?;
        check_uuid(&oid, &format!("{path}: nesne id"))?;
        let ctx = format!("{path}: nesne {oid}");
        let name = s_opt(oo, "name", &ctx)?.unwrap_or_default();
        let active = b_opt(oo, "active", &ctx)?.unwrap_or(true);
        let comps = arr_req(oo, "components", &ctx)?;
        let mut obj = ObjectDef {
            id: oid.clone(),
            name,
            active,
            component_ids: Vec::new(),
            transform: None,
            sprite: None,
            character: None,
            dialogue: None,
            choice: None,
            music: None,
            set_variables: Vec::new(),
            script_file: None,
            sound: None,
        };
        for c in comps {
            let co = c.as_object().ok_or_else(|| format!("{ctx}: bileşen girdisi nesne olmalı"))?;
            let cid = s_req(co, "id", &ctx)?;
            check_uuid(&cid, &format!("{ctx}: bileşen id"))?;
            obj.component_ids.push(cid);
            if b_opt(co, "enabled", &ctx)? == Some(false) {
                continue;
            }
            let ctype = s_req(co, "type", &ctx)?;
            let data = co.get("data").ok_or_else(|| format!("{ctx}: bileşen {ctype} için 'data' yok"))?;
            let do_ = data.as_object().ok_or_else(|| format!("{ctx}: bileşen {ctype} 'data' nesne olmalı"))?;
            match ctype.as_str() {
                "rowl.transform" => {
                    let pos = match do_.get("position") {
                        Some(p) => arr2(p, &ctx)?,
                        None => [0.0, 0.0],
                    };
                    let size = match do_.get("size") {
                        Some(p) => arr2(p, &ctx)?,
                        None => [0.0, 0.0],
                    };
                    let scale = do_.get("scale").map(|x| f64_of(x, &ctx)).transpose()?.unwrap_or(1.0) as f32;
                    let rotation = do_.get("rotation").map(|x| f64_of(x, &ctx)).transpose()?.unwrap_or(0.0) as f32;
                    let layer = do_.get("layer").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                    obj.transform = Some(Transform { position: pos, size, scale, rotation, layer });
                }
                "rowl.sprite" => {
                    let image = s_req(do_, "image", &ctx)?;
                    check_asset(&image, &format!("{ctx}: sprite image"))?;
                    let fit = s_opt(do_, "fit", &ctx)?.unwrap_or_else(|| "contain".to_string());
                    let flip_x = b_opt(do_, "flip_x", &ctx)?.unwrap_or(false);
                    let tint = match do_.get("tint") {
                        None | Some(Json::Null) => [1.0, 1.0, 1.0, 1.0],
                        Some(t) => arr4(t, &format!("{ctx}: sprite tint"))?,
                    };
                    obj.sprite = Some(Sprite { image, fit, flip_x, tint });
                }
                "rowl.character" => {
                    obj.character = s_opt(do_, "definition", &ctx)?;
                    if let Some(d) = &obj.character {
                        check_uuid(d, &format!("{ctx}: character definition"))?;
                    }
                }
                "rowl.dialogue" => {
                    let speaker = s_opt(do_, "speaker", &ctx)?;
                    let lines_json = arr_req(do_, "lines", &ctx)?;
                    let mut lines = Vec::new();
                    for l in lines_json {
                        let lo = l.as_object().ok_or_else(|| format!("{ctx}: diyalog satırı nesne olmalı"))?;
                        let content_id = s_req(lo, "content_id", &ctx)?;
                        check_uuid(&content_id, &format!("{ctx}: satır content_id"))?;
                        let text = s_req(lo, "text", &ctx)?;
                        let voice = s_opt(lo, "voice", &ctx)?;
                        lines.push(DialogueLine { content_id, text, voice });
                    }
                    obj.dialogue = Some(Dialogue { speaker, lines });
                }
                "rowl.choice" => {
                    let ctx2 = format!("{ctx}: rowl.choice");
                    let opts_json = arr_req(do_, "options", &ctx2)?;
                    let mut options = Vec::new();
                    for item in opts_json {
                        let oo2 = item.as_object().ok_or_else(|| format!("{ctx2}: seçenek nesne olmalı"))?;
                        let oid2 = s_req(oo2, "id", &ctx2)?;
                        check_uuid(&oid2, &format!("{ctx2}: seçenek id"))?;
                        let label = s_opt(oo2, "label", &ctx2)?;
                        let text = s_opt(oo2, "text", &ctx2)?;
                        let label = label.or_else(|| text.clone()).unwrap_or_else(|| oid2.clone());
                        let text = text.unwrap_or_else(|| label.clone());
                        let to = s_req(oo2, "to", &ctx2)?;
                        check_uuid(&to, &format!("{ctx2}: seçenek '{label}' to"))?;
                        let when = parse_when(s_opt(oo2, "when", &ctx2)?, &ctx2, vars)?;
                        let if_false = match s_opt(oo2, "if_false", &ctx2)?.as_deref() {
                            Some("locked") => IfFalse::Locked,
                            Some("hidden") => IfFalse::Hidden,
                            None => default_if_false,
                            Some(other) => return Err(format!("{ctx2}: seçenek '{label}' if_false '{other}' geçersiz")),
                        };
                        let always = b_opt(oo2, "always", &ctx2)?.unwrap_or(false);
                        let locked_hint = s_opt(oo2, "locked_hint", &ctx2)?;
                        let sfx = s_opt(oo2, "sfx", &ctx2)?;
                        if let Some(s) = &sfx {
                            check_asset(s, &format!("{ctx2}: seçenek '{label}' sfx"))?;
                        }
                        options.push(ChoiceOptionDef {
                            id: oid2,
                            label,
                            text,
                            to,
                            when,
                            if_false,
                            always,
                            locked_hint,
                            sfx,
                        });
                    }
                    obj.choice = Some(Choice { options });
                }
                "rowl.music" => {
                    let asset = s_req(do_, "asset", &ctx)?;
                    check_asset(&asset, &format!("{ctx}: music asset"))?;
                    let looped = b_opt(do_, "looped", &ctx)?.unwrap_or(false);
                    let volume = do_.get("volume").map(|x| f64_of(x, &ctx)).transpose()?.unwrap_or(1.0) as f32;
                    if !(0.0..=1.0).contains(&volume) {
                        return Err(format!("{ctx}: music volume 0..=1 olmalı: {volume}"));
                    }
                    obj.music = Some(Music { asset, looped, volume });
                }
                "rowl.set_variables" => {
                    let ops_json = arr_req(do_, "ops", &ctx)?;
                    for item in ops_json {
                        let oo2 = item.as_object().ok_or_else(|| format!("{ctx}: set_variables girdisi nesne olmalı"))?;
                        let vname = s_req(oo2, "var", &ctx)?;
                        let Some(&vidx) = vars.get(&vname) else {
                            return Err(format!("{ctx}: bilinmeyen değişken '{vname}'"));
                        };
                        let opname = s_opt(oo2, "op", &ctx)?.unwrap_or_else(|| "set".to_string());
                        let value_json = oo2.get("value").cloned().unwrap_or(Json::Null);
                        let value = ExprValue::from_json(&value_json);
                        let kind = match opname.as_str() {
                            "set" => OpKind::Set(value),
                            "add" => OpKind::Add(value_json.as_f64().unwrap_or(0.0)),
                            "sub" => OpKind::Sub(value_json.as_f64().unwrap_or(0.0)),
                            "toggle" => OpKind::Toggle,
                            "push" => OpKind::Push(value),
                            "remove" => OpKind::Remove(value),
                            "set_key" => {
                                let key = s_req(oo2, "key", &ctx)?;
                                OpKind::SetKey(key, value)
                            }
                            other => return Err(format!("{ctx}: bilinmeyen işlem '{other}' (değişken {vname})")),
                        };
                        obj.set_variables.push(VarOp { var: vidx, name: vname, kind });
                    }
                }
                "rowl.script" => {
                    let file = s_req(do_, "file", &ctx)?;
                    let ev = s_opt(do_, "event", &ctx)?.unwrap_or_else(|| "on_choice".to_string());
                    if ev != "on_choice" {
                        return Err(format!("{ctx}: desteklenmeyen betik olayı '{ev}' (yalnız on_choice)"));
                    }
                    obj.script_file = Some(file);
                }
                "rowl.sound" => {
                    let asset = s_req(do_, "asset", &ctx)?;
                    check_asset(&asset, &format!("{ctx}: sound asset"))?;
                    obj.sound = Some(asset);
                }
                other => {
                    return Err(format!("{ctx}: bilinmeyen bileşen türü '{other}'"));
                }
            }
        }
        objects.push(obj);
    }

    let mut flow_next = Vec::new();
    if let Some(flow) = o.get("flow") {
        if let Some(next) = flow.get("next") {
            let next_arr = next.as_array().ok_or_else(|| format!("{path}: flow.next dizi olmalı"))?;
            for item in next_arr {
                let eo = item.as_object().ok_or_else(|| format!("{path}: flow.next girdisi nesne olmalı"))?;
                let eid = s_opt(eo, "id", path)?.unwrap_or_default();
                if !eid.is_empty() {
                    check_uuid(&eid, &format!("{path}: flow kenarı id"))?;
                }
                let to = s_req(eo, "to", path)?;
                check_uuid(&to, &format!("{path}: flow kenarı to"))?;
                let when = parse_when(s_opt(eo, "when", path)?, path, vars)?;
                flow_next.push(EdgeDef { id: eid, to, when });
            }
        }
    }

    Ok(SceneDef { id, title, objects, flow_next })
}

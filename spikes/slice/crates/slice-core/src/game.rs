//! `SliceGame`: the `Game` implementation (slice-frame contract) on a bevy_ecs
//! `World`. Scene objects are entities; story state is a resource; the current
//! visible state is materialised into a `Frame` whose `revision` only moves
//! when visible content actually changes.

use crate::components::*;
use crate::expr::{self, Value as ExprValue};
use crate::project::{ChoiceOptionDef, DialogueLine, IfFalse, ParsedCond, Project, SceneDef};
use crate::save::{self, LoadReport};
use crate::script::ScriptEngine;
use crate::telemetry::Telemetry;
use bevy_ecs::prelude::*;
use serde_json::json;
use slice_frame::{
    AssetSource, ChoiceButton, DirSource, Frame, Game, ImageRef, Input, MusicReq, Sprite as FrameSprite, TextBox,
    DESIGN_H, DESIGN_W,
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
// std Instant::now() panics on wasm32-unknown-unknown; web-time wraps
// performance.now() there and re-exports std::time elsewhere.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

#[derive(Clone, Debug)]
pub struct StateSnapshot {
    pub scene_id: String,
    pub scene_title: String,
    pub line_index: usize,
    pub ended: bool,
    pub playtime_s: f64,
    pub variables: BTreeMap<String, ExprValue>,
    pub trail: Vec<String>,
}

pub struct SliceGame {
    project: Project,
    source: Arc<dyn AssetSource>,
    save_dir: PathBuf,
    world: World,
    scene_entities: Vec<Entity>,
    frame: Frame,
    telemetry: Telemetry,
    script: ScriptEngine,
    last_line_key: Option<(String, String)>,
    last_load_report: Option<LoadReport>,
}

impl SliceGame {
    pub fn from_dir(
        game_dir: impl AsRef<Path>,
        save_dir: impl AsRef<Path>,
        telemetry_dir: Option<PathBuf>,
    ) -> Result<Self, String> {
        Self::from_source(
            Arc::new(DirSource(game_dir.as_ref().to_path_buf())),
            save_dir.as_ref().to_path_buf(),
            telemetry_dir,
        )
    }

    pub fn from_source(
        source: Arc<dyn AssetSource>,
        save_dir: PathBuf,
        telemetry_dir: Option<PathBuf>,
    ) -> Result<Self, String> {
        let project = crate::project::load(source.as_ref())?;
        let script = ScriptEngine::new()?;
        let telemetry = Telemetry::new(telemetry_dir.as_deref())?;
        let mut world = World::new();
        let profile = save::read_profile_values(&save_dir, &project.game_id);
        let mut vars = project.default_vars();
        for (i, def) in project.vars.iter().enumerate() {
            if def.persistent {
                if let Some(j) = profile.get(&def.id) {
                    if let Ok((v, _)) = project.convert_for_var(def, ExprValue::from_json(j)) {
                        vars[i] = v;
                    }
                }
            }
        }
        let start = project.start_scene.clone();
        world.insert_resource(StoryState {
            scene_id: start.clone(),
            line_index: 0,
            vars,
            trail: vec![start.clone()],
            read_lines: HashSet::new(),
            history: Vec::new(),
            playtime_s: 0.0,
            ended: false,
        });
        let mut game = Self {
            project,
            source,
            save_dir,
            world,
            scene_entities: Vec::new(),
            frame: Frame::default(),
            telemetry,
            script,
            last_line_key: None,
            last_load_report: None,
        };
        let start = game.project.start_scene.clone();
        game.enter_fresh_scene(&start, None)?;
        Ok(game)
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn save_dir(&self) -> &Path {
        &self.save_dir
    }

    pub fn last_load_report(&self) -> Option<&LoadReport> {
        self.last_load_report.as_ref()
    }

    pub fn flush_telemetry(&mut self) {
        self.telemetry.flush();
    }

    pub fn telemetry_event(&mut self, name: &str, fields: serde_json::Value) -> Duration {
        self.telemetry.event(name, fields)
    }

    pub fn variable_named(&self, name: &str) -> Option<ExprValue> {
        let st = self.world.get_resource::<StoryState>()?;
        let idx = *self.project.var_by_name.get(name)?;
        Some(st.vars[idx].clone())
    }

    pub fn variables_named(&self) -> BTreeMap<String, ExprValue> {
        let mut out = BTreeMap::new();
        if let Some(st) = self.world.get_resource::<StoryState>() {
            for (i, def) in self.project.vars.iter().enumerate() {
                out.insert(def.name.clone(), st.vars[i].clone());
            }
        }
        out
    }

    pub fn snapshot(&self) -> StateSnapshot {
        let st = self.world.get_resource::<StoryState>().expect("StoryState resource");
        let title = self.project.scene(&st.scene_id).map(|s| s.title.clone()).unwrap_or_default();
        StateSnapshot {
            scene_id: st.scene_id.clone(),
            scene_title: title,
            line_index: st.line_index,
            ended: st.ended,
            playtime_s: st.playtime_s,
            variables: self.variables_named(),
            trail: st.trail.clone(),
        }
    }

    /// Parses and evaluates a condition source against live variables.
    /// Used by the bot's condition-cost measurement; emits `cond.eval`.
    pub fn eval_condition(&mut self, src: &str) -> Result<bool, String> {
        let parsed = expr::parse(src, &|n: &str| self.project.var_by_name.get(n).copied())
            .map_err(|e| format!("koşul '{src}': {e}"))?;
        let cond = ParsedCond { src: src.to_string(), expr: parsed };
        let (scene_id, vars) = {
            let st = self.world.get_resource::<StoryState>().expect("StoryState resource");
            (st.scene_id.clone(), st.vars.clone())
        };
        Ok(self.eval_parsed_cond(&scene_id, &cond, &vars))
    }

    fn state_scene_id(&self) -> String {
        self.world.get_resource::<StoryState>().expect("StoryState resource").scene_id.clone()
    }

    fn current_scene_def(&self) -> SceneDef {
        let id = self.state_scene_id();
        self.project.scene(&id).cloned().expect("current scene must exist")
    }

    fn current_lines(&self) -> Vec<DialogueLine> {
        let mut out = Vec::new();
        for &e in &self.scene_entities {
            if let Some(d) = self.world.get::<Dialogue>(e) {
                out.extend(d.lines.iter().cloned());
            }
        }
        out
    }

    fn current_choice_options(&self) -> Option<Vec<ChoiceOptionDef>> {
        for &e in &self.scene_entities {
            if let Some(c) = self.world.get::<Choice>(e) {
                return Some(c.options.clone());
            }
        }
        None
    }

    fn current_speaker(&self) -> Option<String> {
        for &e in &self.scene_entities {
            if let Some(d) = self.world.get::<Dialogue>(e) {
                return d.speaker.clone();
            }
        }
        None
    }

    fn eval_parsed_cond(&mut self, scene_id: &str, cond: &ParsedCond, vars: &[ExprValue]) -> bool {
        let t0 = Instant::now();
        let res = expr::eval(&cond.expr, vars);
        let dur_us = t0.elapsed().as_nanos() as u64;
        match res {
            Ok(v) => {
                let b = v.truthy();
                self.telemetry.event(
                    "cond.eval",
                    json!({"scene": scene_id, "source": cond.src, "result": b, "duration_us": dur_us}),
                );
                b
            }
            Err(e) => {
                self.telemetry.event(
                    "cond.eval",
                    json!({"scene": scene_id, "source": cond.src, "result": false, "error": e, "duration_us": dur_us}),
                );
                false
            }
        }
    }

    fn spawn_scene(&mut self, scene: &SceneDef) {
        // bevy 0.20: kaynaklar da varlık; clear_entities StoryState'i siler.
        for e in self.scene_entities.drain(..) {
            self.world.despawn(e);
        }
        for (order, obj) in scene.objects.iter().enumerate() {
            if !obj.active {
                continue;
            }
            let e = self
                .world
                .spawn(ObjMeta {
                    order: order as u32,
                    id: obj.id.clone(),
                    name: obj.name.clone(),
                    active: obj.active,
                })
                .id();
            if let Some(t) = &obj.transform {
                self.world.entity_mut(e).insert(t.clone());
            }
            if let Some(s) = &obj.sprite {
                self.world.entity_mut(e).insert(s.clone());
            }
            if let Some(def) = &obj.character {
                self.world.entity_mut(e).insert(CharacterRef { definition: def.clone() });
            }
            if let Some(d) = &obj.dialogue {
                self.world.entity_mut(e).insert(d.clone());
            }
            if let Some(c) = &obj.choice {
                self.world.entity_mut(e).insert(c.clone());
            }
            if let Some(m) = &obj.music {
                self.world.entity_mut(e).insert(m.clone());
            }
            if !obj.set_variables.is_empty() {
                self.world.entity_mut(e).insert(SetVariables { ops: obj.set_variables.clone() });
            }
            if let Some(f) = &obj.script_file {
                self.world.entity_mut(e).insert(ScriptRef { file: f.clone() });
            }
            self.scene_entities.push(e);
        }
    }

    fn persist_profile(&self) -> Result<(), String> {
        let vars = self.world.get_resource::<StoryState>().expect("StoryState resource").vars.clone();
        save::write_profile(&self.save_dir, &self.project, &vars)
    }

    /// Fresh scene entry: entry ops run, trail grows, first line is shown.
    fn enter_fresh_scene(&mut self, scene_id: &str, notice: Option<String>) -> Result<(), String> {
        let t0 = Instant::now();
        let scene = self
            .project
            .scene(scene_id)
            .cloned()
            .ok_or_else(|| format!("sahne bulunamadı: {scene_id}"))?;
        {
            let mut st = self.world.resource_mut::<StoryState>();
            st.scene_id = scene_id.to_string();
            st.line_index = 0;
            st.ended = false;
            if st.trail.last().map(|s| s.as_str()) != Some(scene_id) {
                st.trail.push(scene_id.to_string());
            }
        }
        self.spawn_scene(&scene);
        let ops = scene.set_ops();
        let touches_persistent = ops.iter().any(|op| self.project.vars[op.var].persistent);
        if !ops.is_empty() {
            let mut st = self.world.resource_mut::<StoryState>();
            self.project.apply_ops(&ops, &mut st.vars)?;
        }
        if touches_persistent {
            let _ = self.persist_profile();
        }
        for obj in &scene.objects {
            if obj.active {
                if let Some(s) = &obj.sound {
                    self.frame.sfx.push(s.clone());
                }
            }
        }
        self.last_line_key = None;
        let dur_us = t0.elapsed().as_nanos() as u64;
        self.telemetry.event("scene.enter", json!({"scene": scene.id, "title": scene.title, "duration_us": dur_us}));
        self.rebuild_frame(notice);
        Ok(())
    }

    fn follow_flow(&mut self) -> Result<(), String> {
        let scene = self.current_scene_def();
        let vars = self.world.get_resource::<StoryState>().expect("StoryState resource").vars.clone();
        let scene_id = scene.id.clone();
        for edge in &scene.flow_next {
            let allowed = match &edge.when {
                None => true,
                Some(c) => self.eval_parsed_cond(&scene_id, c, &vars),
            };
            if allowed {
                let to = edge.to.clone();
                return self.enter_fresh_scene(&to, None);
            }
        }
        {
            let mut st = self.world.resource_mut::<StoryState>();
            st.ended = true;
        }
        self.rebuild_frame(None);
        Ok(())
    }

    fn advance(&mut self) -> Result<(), String> {
        let (ended, line_index) = {
            let st = self.world.get_resource::<StoryState>().expect("StoryState resource");
            (st.ended, st.line_index)
        };
        if ended {
            return Ok(());
        }
        let lines_len = self.current_lines().len();
        if line_index < lines_len {
            {
                let mut st = self.world.resource_mut::<StoryState>();
                st.line_index += 1;
            }
            if line_index + 1 < lines_len {
                self.rebuild_frame(None);
                return Ok(());
            }
            if self.current_choice_options().is_some() {
                self.rebuild_frame(None);
                return Ok(());
            }
            return self.follow_flow();
        }
        // At the choice point (or past the last line, loaded).
        if self.current_choice_options().is_some() && self.frame.choices.iter().any(|b| b.enabled) {
            return Ok(()); // player must choose
        }
        self.follow_flow()
    }

    fn choose(&mut self, id: &str) -> Result<(), String> {
        let (ended, line_index) = {
            let st = self.world.get_resource::<StoryState>().expect("StoryState resource");
            (st.ended, st.line_index)
        };
        if ended {
            return Err("hikâye bitti; yeniden başlatmak için Restart gönder".into());
        }
        if line_index < self.current_lines().len() {
            return Err("seçim henüz gösterilmiyor".into());
        }
        let scene = self.current_scene_def();
        let opts = self.current_choice_options().ok_or("bu sahnede seçim yok")?;
        let Some(opt) = opts.iter().find(|o| o.id == id || o.label == id).cloned() else {
            return Err(format!("seçim bulunamadı: {id}"));
        };
        let vars_before = self.world.get_resource::<StoryState>().expect("StoryState resource").vars.clone();
        let allowed = match &opt.when {
            None => true,
            Some(c) => self.eval_parsed_cond(&scene.id, c, &vars_before),
        };
        if !allowed {
            return Err(match opt.if_false {
                IfFalse::Locked => match &opt.locked_hint {
                    Some(h) => format!("seçenek kilitli: {} ({h})", opt.text),
                    None => format!("seçenek kilitli: {}", opt.text),
                },
                IfFalse::Hidden => format!("seçenek gizli: {}", opt.text),
            });
        }

        // Luau on_choice (5 ms hard limit inside ScriptEngine). Errors go to
        // telemetry + notice; the choice itself still proceeds.
        let mut pending_notice: Option<String> = None;
        #[cfg(all(target_arch = "wasm32", not(feature = "web-luau")))]
        if let Some(script_file) = scene.script_file() {
            self.telemetry.event(
                "script_unavailable",
                json!({"script": script_file, "option": opt.id}),
            );
        }
        #[cfg(any(not(target_arch = "wasm32"), feature = "web-luau"))]
        if let Some(script_file) = scene.script_file() {
            match self.source.read(&script_file) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(text) => {
                        let mut map = BTreeMap::new();
                        for (i, def) in self.project.vars.iter().enumerate() {
                            map.insert(def.name.clone(), vars_before[i].clone());
                        }
                        self.script.set_vars(&map);
                        let t0 = Instant::now();
                        let res = self.script.call_on_choice(&text, &script_file, &opt.id);
                        let dur_us = t0.elapsed().as_nanos() as u64;
                        match &res {
                            Ok(()) => {
                                self.telemetry.event(
                                    "script.call",
                                    json!({"script": script_file, "option": opt.id, "duration_us": dur_us}),
                                );
                            }
                            Err(e) => {
                                self.telemetry.event(
                                    "script.error",
                                    json!({"script": script_file, "option": opt.id, "error": e, "duration_us": dur_us}),
                                );
                                pending_notice = Some(format!("betik hatası: {e}"));
                            }
                        }
                        // Apply script-written variables back, type-checked.
                        let written = self.script.take_vars();
                        let mut conv_error: Option<String> = None;
                        {
                            let mut st = self.world.resource_mut::<StoryState>();
                            for (name, val) in &written {
                                let Some(&idx) = self.project.var_by_name.get(name) else { continue };
                                let def = &self.project.vars[idx];
                                match self.project.convert_for_var(def, val.clone()) {
                                    Ok((c, _)) => st.vars[idx] = c,
                                    Err(e) => {
                                        if conv_error.is_none() {
                                            conv_error = Some(e);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(e) = conv_error {
                            self.telemetry.event("script.error", json!({"script": script_file, "error": e}));
                            if pending_notice.is_none() {
                                pending_notice = Some(format!("betik hatası: {e}"));
                            }
                        }
                        // Persist if the script changed a persistent variable.
                        let now_vars = self.world.get_resource::<StoryState>().expect("StoryState resource").vars.clone();
                        let persistent_changed = self
                            .project
                            .vars
                            .iter()
                            .enumerate()
                            .any(|(i, d)| d.persistent && now_vars[i] != vars_before[i]);
                        if persistent_changed {
                            let _ = self.persist_profile();
                        }
                    }
                    Err(e) => {
                        self.telemetry.event("script.error", json!({"script": script_file, "error": e.to_string()}));
                        pending_notice = Some(format!("betik okunamadı: {e}"));
                    }
                },
                Err(e) => {
                    self.telemetry.event("script.error", json!({"script": script_file, "error": e}));
                    pending_notice = Some(format!("betik okunamadı: {e}"));
                }
            }
        }

        if let Some(sfx) = &opt.sfx {
            self.frame.sfx.push(sfx.clone());
        }
        self.telemetry.event(
            "choice",
            json!({"scene": scene.id, "option": opt.id, "label": opt.label, "to": opt.to}),
        );
        self.enter_fresh_scene(&opt.to, pending_notice)
    }

    fn restart(&mut self) {
        let start = self.project.start_scene.clone();
        {
            let mut st = self.world.resource_mut::<StoryState>();
            for (i, def) in self.project.vars.iter().enumerate() {
                if !def.persistent {
                    st.vars[i] = def.default.clone();
                }
            }
            st.trail.clear();
            st.read_lines.clear();
            st.history.clear();
            st.playtime_s = 0.0;
        }
        self.last_line_key = None;
        let _ = self.enter_fresh_scene(&start, None);
    }

    fn save_game(&mut self, slot: u32) -> Result<(), String> {
        if slot == 0 || slot > self.project.save_slots {
            return Err(format!("kayıt yuvası {slot} geçersiz (1..={})", self.project.save_slots));
        }
        let (scene_id, line_index, playtime_s, vars, trail, history) = {
            let st = self.world.get_resource::<StoryState>().expect("StoryState resource");
            (st.scene_id.clone(), st.line_index, st.playtime_s, st.vars.clone(), st.trail.clone(), st.history.clone())
        };
        let scene = self.project.scene(&scene_id).cloned().expect("current scene");
        let lines = scene.lines();
        let (line_id, line_text) = if lines.is_empty() {
            (String::new(), String::new())
        } else if line_index < lines.len() {
            (lines[line_index].content_id.clone(), lines[line_index].text.clone())
        } else {
            let last = lines.last().expect("non-empty");
            (last.content_id.clone(), last.text.clone())
        };
        let mut variables = BTreeMap::new();
        for (def, v) in self.project.vars.iter().zip(vars.iter()) {
            if !def.persistent {
                variables.insert(def.id.clone(), save::expr_to_json(v));
            }
        }
        let data = save::SaveData {
            format: save::SAVE_FORMAT.to_string(),
            game_id: self.project.game_id.clone(),
            game_version: self.project.game_version.clone(),
            saved_at: save::rfc3339_now(),
            playtime_s,
            label: save::SaveLabel {
                chapter: String::new(),
                scene: scene.title.clone(),
                line: line_text,
            },
            position: save::SavePosition { scene: scene_id.clone(), line: line_id, line_index },
            variables,
            state: BTreeMap::new(),
            trail,
            history: history
                .into_iter()
                .map(|h| save::SaveHistoryEntry { scene: h.scene, line: h.line })
                .collect(),
        };
        let t0 = Instant::now();
        let path = save::write_save(&self.save_dir, slot, &data)?;
        let dur_us = t0.elapsed().as_nanos() as u64;
        self.persist_profile()?;
        let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        self.telemetry.event("save", json!({"slot": slot, "duration_us": dur_us, "bytes": bytes}));
        Ok(())
    }

    fn load_game(&mut self, slot: u32) -> Result<(), String> {
        if slot == 0 || slot > self.project.save_slots {
            return Err(format!("kayıt yuvası {slot} geçersiz (1..={})", self.project.save_slots));
        }
        let t0 = Instant::now();
        let raw = save::read_save_raw(&self.save_dir, slot)?;
        let profile = save::read_profile_values(&self.save_dir, &self.project.game_id);
        let res = save::resolve_load(&self.project, &raw, &profile)?;
        let scene = self.project.scene(&res.scene_id).cloned().ok_or("kayıt sahnesi bulunamadı")?;
        // Loaded scenes never re-run entry effects: saved variables already
        // contain them, and fallback landings must not double-apply (§13.2).
        self.spawn_scene(&scene);
        {
            let read_lines: HashSet<String> = res.history.iter().map(|h| h.line.clone()).collect();
            let mut st = self.world.resource_mut::<StoryState>();
            st.scene_id = res.scene_id.clone();
            st.line_index = res.line_index;
            st.vars = res.vars.clone();
            st.trail = res.trail.clone();
            st.history = res.history.clone();
            st.read_lines = read_lines;
            st.playtime_s = res.playtime_s;
            st.ended = false;
        }
        self.last_line_key = None;
        let notice = if res.is_fallback {
            Some(save::STORY_CHANGED_NOTICE.to_string())
        } else {
            None
        };
        self.last_load_report = Some(LoadReport {
            slot,
            applied_rules: res.applied_rules.clone(),
            fallback_scene: res.fallback_scene.clone(),
            notice: notice.clone(),
        });
        self.rebuild_frame(notice);
        let dur_us = t0.elapsed().as_nanos() as u64;
        self.telemetry.event(
            "load",
            json!({"slot": slot, "duration_us": dur_us, "applied_rules": res.applied_rules, "fallback": res.is_fallback}),
        );
        if res.is_fallback {
            self.telemetry
                .event("save.fallback", json!({"slot": slot, "from_scene": res.from_scene, "to_scene": res.scene_id}));
        }
        Ok(())
    }

    fn rebuild_frame(&mut self, notice: Option<String>) {
        let scene = self.current_scene_def();
        let (scene_id, line_index, ended_flag, vars_snapshot) = {
            let st = self.world.get_resource::<StoryState>().expect("StoryState resource");
            (st.scene_id.clone(), st.line_index, st.ended, st.vars.clone())
        };

        let entities = self.scene_entities.clone();
        let mut background: Option<ImageRef> = None;
        let mut sprites: Vec<FrameSprite> = Vec::new();
        let mut music: Option<MusicReq> = None;
        for &e in &entities {
            if music.is_none() {
                if let Some(m) = self.world.get::<Music>(e) {
                    music = Some(MusicReq { asset: m.asset.clone(), looped: m.looped, volume: m.volume });
                }
            }
            let Some(sprite) = self.world.get::<Sprite>(e).cloned() else { continue };
            let transform = self.world.get::<Transform>(e).cloned().unwrap_or_default();
            if let Some(ch) = self.world.get::<CharacterRef>(e).cloned() {
                sprites.push(FrameSprite {
                    id: ch.definition.clone(),
                    image: ImageRef { asset: sprite.image.clone() },
                    x: (transform.position[0] + transform.size[0] * 0.5) / DESIGN_W,
                    y_bottom: (transform.position[1] + transform.size[1]) / DESIGN_H,
                    height: transform.size[1] / DESIGN_H,
                    flip_x: sprite.flip_x,
                    tint: sprite.tint,
                });
            } else if background.is_none() {
                background = Some(ImageRef { asset: sprite.image.clone() });
            }
        }

        let lines = self.current_lines();
        let mut textbox: Option<TextBox> = None;
        let mut choices: Vec<ChoiceButton> = Vec::new();
        let mut effective_ended = ended_flag;
        if !ended_flag {
            if line_index < lines.len() {
                let line = &lines[line_index];
                let speaker = self.current_speaker();
                let color = speaker
                    .as_ref()
                    .and_then(|s| self.project.character_by_speaker(s))
                    .map(|c| c.color)
                    .unwrap_or([1.0, 1.0, 1.0, 1.0]);
                textbox = Some(TextBox {
                    speaker,
                    speaker_color: color,
                    text: line.text.clone(),
                    line_id: line.content_id.clone(),
                });
            } else if let Some(opts) = self.current_choice_options() {
                if opts.is_empty() {
                    effective_ended = true;
                } else {
                    let mut evaluated: Vec<(ChoiceOptionDef, bool)> = Vec::new();
                    for opt in &opts {
                        let allowed = match &opt.when {
                            None => true,
                            Some(c) => self.eval_parsed_cond(&scene_id, c, &vars_snapshot),
                        };
                        evaluated.push((opt.clone(), allowed));
                    }
                    let any_allowed = evaluated.iter().any(|(_, a)| *a);
                    let mut forced: Option<usize> = None;
                    if !any_allowed {
                        // §13.3 last resort: always option, else first option.
                        self.telemetry.event("choice.all_false", json!({"scene": scene_id}));
                        forced = evaluated.iter().position(|(o, _)| o.always).or(Some(0));
                    }
                    for (i, (opt, allowed)) in evaluated.iter().enumerate() {
                        let enabled = *allowed || forced == Some(i);
                        if !allowed && !enabled && opt.if_false == IfFalse::Hidden {
                            continue;
                        }
                        choices.push(ChoiceButton {
                            id: opt.id.clone(),
                            text: opt.text.clone(),
                            enabled,
                            hint: if enabled { None } else { opt.locked_hint.clone() },
                        });
                    }
                }
            } else if scene.flow_next.is_empty() {
                effective_ended = true;
            }
        }
        if effective_ended && !ended_flag {
            let mut st = self.world.resource_mut::<StoryState>();
            st.ended = true;
        }

        let mut candidate = Frame {
            revision: self.frame.revision,
            background,
            sprites,
            textbox,
            choices,
            notice,
            ended: effective_ended,
            music,
            sfx: self.frame.sfx.clone(),
        };
        if !frame_content_equal(&candidate, &self.frame) {
            candidate.revision = self.frame.revision + 1;
        }
        let new_line_key = candidate.textbox.as_ref().map(|t| (scene_id.clone(), t.line_id.clone()));
        self.frame = candidate;

        if let Some(key) = new_line_key {
            if self.last_line_key.as_ref() != Some(&key) {
                self.telemetry.event("line.show", json!({"scene": key.0, "line": key.1, "line_index": line_index}));
                {
                    let mut st = self.world.resource_mut::<StoryState>();
                    st.read_lines.insert(key.1.clone());
                    let dup = st.history.last().is_some_and(|h| h.scene == key.0 && h.line == key.1);
                    if !dup {
                        st.history.push(HistoryEntry { scene: key.0.clone(), line: key.1.clone() });
                    }
                }
                self.last_line_key = Some(key);
            }
        }
    }
}

fn frame_content_equal(a: &Frame, b: &Frame) -> bool {
    a.background == b.background
        && a.sprites == b.sprites
        && a.textbox == b.textbox
        && a.choices == b.choices
        && a.notice == b.notice
        && a.ended == b.ended
        && a.music == b.music
}

impl Game for SliceGame {
    fn frame(&self) -> &Frame {
        &self.frame
    }

    fn input(&mut self, input: Input) -> Result<(), String> {
        let r = match input {
            Input::Advance => self.advance(),
            Input::Choose(id) => self.choose(&id),
            Input::Save(slot) => self.save_game(slot),
            Input::Load(slot) => self.load_game(slot),
            Input::Restart => {
                self.restart();
                Ok(())
            }
        };
        if let Err(e) = &r {
            if self.frame.notice.as_deref() != Some(e.as_str()) {
                self.frame.notice = Some(e.clone());
                self.frame.revision += 1;
            }
        }
        r
    }

    fn tick(&mut self, dt: f32) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }
        let mut st = self.world.resource_mut::<StoryState>();
        if !st.ended {
            st.playtime_s += dt as f64;
        }
    }

    fn take_sfx(&mut self) -> Vec<String> {
        std::mem::take(&mut self.frame.sfx)
    }

    fn telemetry_event_json(&mut self, name: &str, fields_json: &str) {
        let fields = serde_json::from_str(fields_json).unwrap_or_else(|_| json!({}));
        self.telemetry.event(name, fields);
    }
}

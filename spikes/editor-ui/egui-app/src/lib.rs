//! K41 adayı B: eframe + egui + egui_dock; sahne görünümü doğrudan wgpu dokusu.

mod bench;
mod model;

use std::sync::Arc;
use std::time::Instant;

use bench::{Bench, Step};
use eframe::egui;
use eframe::egui_wgpu::{RenderState, wgpu};
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
use model::{Doc, Kind, PER_SCENE, SCENES};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SCENE_W: u32 = 1280;
const SCENE_H: u32 = 720;
/// Bundan dar ekranda (mantıksal punto) sade kip: tek panel + sekme.
const PHONE_WIDTH: f32 = 700.0;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Panel {
    Hierarchy,
    Scene,
    Inspector,
    Text,
}

impl Panel {
    const ALL: [Panel; 4] = [Panel::Hierarchy, Panel::Scene, Panel::Inspector, Panel::Text];
    fn title(self) -> &'static str {
        match self {
            Panel::Hierarchy => "Hiyerarşi",
            Panel::Scene => "Sahne",
            Panel::Inspector => "Denetçi",
            Panel::Text => "Metin",
        }
    }
}

fn default_layout() -> DockState<Panel> {
    let mut d = DockState::new(vec![Panel::Scene]);
    let t = d.main_surface_mut();
    let [center, _] = t.split_left(NodeIndex::root(), 0.2, vec![Panel::Hierarchy]);
    let [center, _] = t.split_right(center, 0.68, vec![Panel::Inspector]);
    t.split_below(center, 0.6, vec![Panel::Text]);
    d
}

#[derive(Default)]
pub struct Options {
    #[cfg(target_os = "android")]
    pub android_app: Option<winit::platform::android::activity::AndroidApp>,
}

struct SceneView {
    state: RenderState,
    renderer: scene::SceneRenderer,
    view: wgpu::TextureView,
    id: egui::TextureId,
    drawn: u64,
}

impl SceneView {
    fn new(state: RenderState) -> Self {
        let texture = state.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-view"),
            size: wgpu::Extent3d { width: SCENE_W, height: SCENE_H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // egui gama uzayında örnekler: Unorm doku, sRGB görünüme çizilir.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
        });
        let srgb = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            ..Default::default()
        });
        let sample = texture.create_view(&Default::default());
        let id = state.renderer.write().register_native_texture(&state.device, &sample, wgpu::FilterMode::Linear);
        let renderer = scene::SceneRenderer::new(&state.device, &state.queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        SceneView { state, renderer, view: srgb, id, drawn: 0 }
    }

    fn update(&mut self, doc: &Doc) {
        if self.drawn == doc.revision {
            return;
        }
        self.drawn = doc.revision;
        let mut enc = self.state.device.create_command_encoder(&Default::default());
        self.renderer.render(&self.state.device, &self.state.queue, &mut enc, &self.view, &doc.params());
        self.state.queue.submit([enc.finish()]);
    }
}

struct Panels {
    doc: Doc,
    scene: Option<SceneView>,
    open: [bool; SCENES],
    list_new: String,
    /// Ölçüm: hiyerarşiyi bu konuma kaydır.
    scroll_to: Option<f32>,
    focus_text: bool,
}

struct App {
    panels: Panels,
    dock: DockState<Panel>,
    phone_tab: Panel,
    bench: Option<Bench>,
    started: Instant,
    exec_t0: Option<u128>,
    first_frame_ms: Option<(f64, Option<f64>)>,
    frames: u64,
    key_probe: bool,
    /// Kare başına CPU süresi (eframe ölçümü, vsync beklemesi hariç).
    cpu_ms: Vec<f64>,
}

fn now_ns() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// Ayar: ortam değişkeni; Android'de `setprop debug.k41.<ad>`.
fn cfg(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(format!("K41_{}", name.to_uppercase())) {
        return Some(v);
    }
    #[cfg(target_os = "android")]
    {
        let out = std::process::Command::new("getprop").arg(format!("debug.k41.{name}")).output().ok()?;
        let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !v.is_empty() {
            return Some(v);
        }
    }
    None
}

fn install_fonts(ctx: &egui::Context) {
    // Latin ve Arapça yazı tipi eklenir. Renkli emoji yazı tipi eklenmez: egui renkli
    // bit eşlem glifleri çizemiyor (boş kalıyor); egui 0.37 varsayılanında emoji de yok,
    // bu yüzden tek renk Noto Emoji elle eklenir.
    let mut fonts = egui::FontDefinitions::default();
    let extra: [(&str, &[u8]); 2] = [
        ("liberation", include_bytes!("../../../../samples/first_light/Assets/fonts/default.ttf")),
        ("arabic", include_bytes!("/usr/share/fonts/noto/NotoSansArabic-Regular.ttf")),
    ];
    fonts.font_data.insert(
        "noto-emoji".into(),
        Arc::new(egui::FontData::from_static(epaint_default_fonts::NOTO_EMOJI_REGULAR)),
    );
    for (name, data) in extra {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(data)));
    }
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let list = fonts.families.entry(family).or_default();
        list.insert(0, "liberation".into());
        list.insert(1, "arabic".into());
        list.insert(2, "noto-emoji".into());
    }
    ctx.set_fonts(fonts);
}

impl Panels {
    fn hierarchy(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("{} nesne", SCENES * PER_SCENE));
        // Görünen satırlar: sahne başlığı + açıksa nesneleri (sanallaştırılmış).
        let mut rows: Vec<(usize, Option<usize>)> = Vec::with_capacity(SCENES * (PER_SCENE + 1));
        for s in 0..SCENES {
            rows.push((s, None));
            if self.open[s] {
                rows.extend((0..PER_SCENE).map(|o| (s, Some(s * PER_SCENE + o))));
            }
        }
        let height = ui.spacing().interact_size.y;
        let mut area = egui::ScrollArea::vertical().auto_shrink(false).id_salt("tree");
        if let Some(f) = self.scroll_to.take() {
            let max = rows.len() as f32 * (height + ui.spacing().item_spacing.y);
            area = area.vertical_scroll_offset(f * max);
        }
        area.show_rows(ui, height, rows.len(), |ui, range| {
            for &(s, obj) in &rows[range] {
                match obj {
                    None => {
                        let arrow = if self.open[s] { "▼" } else { "▶" };
                        if ui.selectable_label(false, format!("{arrow} Sahne {}", s + 1)).clicked() {
                            self.open[s] = !self.open[s];
                        }
                    }
                    Some(i) => {
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            if ui.selectable_label(self.doc.selected == i, &self.doc.objects[i].name).clicked() {
                                self.doc.select(i);
                            }
                        });
                    }
                }
            }
        });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading(&self.doc.objects[self.doc.selected].name);
        ui.horizontal(|ui| {
            if ui.button("Geri al").clicked() {
                self.doc.undo();
            }
            if ui.button("Yinele").clicked() {
                self.doc.redo();
            }
        });
        let mut changes: Vec<(String, Value)> = Vec::new();
        let values = self.doc.current();
        egui::ScrollArea::vertical().auto_shrink(false).id_salt("inspector").show(ui, |ui| {
            for group in &self.doc.schema.groups {
                egui::CollapsingHeader::new(&group.title).default_open(true).show(ui, |ui| {
                    for field in &group.fields {
                        let v = values.get(&field.key).unwrap_or(&field.default);
                        ui.horizontal(|ui| {
                            let label = ui.label(&field.label).id;
                            let id = ui.scope_id().with(&field.key);
                            match field.kind {
                                Kind::Text => {
                                    let mut s = v.as_str().unwrap_or_default().to_string();
                                    if ui.add(egui::TextEdit::singleline(&mut s).id(id)).labelled_by(label).changed() {
                                        changes.push((field.key.clone(), s.into()));
                                    }
                                }
                                Kind::Number => {
                                    let mut n = v.as_f64().unwrap_or(0.0);
                                    let w = egui::DragValue::new(&mut n).range(field.min..=field.max);
                                    if ui.add(w).labelled_by(label).changed() {
                                        changes.push((field.key.clone(), json!(n)));
                                    }
                                }
                                Kind::Slider => {
                                    let mut n = v.as_f64().unwrap_or(0.0);
                                    let w = egui::Slider::new(&mut n, field.min..=field.max);
                                    if ui.add(w).labelled_by(label).changed() {
                                        changes.push((field.key.clone(), json!(n)));
                                    }
                                }
                                Kind::Bool => {
                                    let mut b = v.as_bool().unwrap_or(false);
                                    if ui.checkbox(&mut b, "").labelled_by(label).changed() {
                                        changes.push((field.key.clone(), b.into()));
                                    }
                                }
                                Kind::Color => {
                                    let hex = v.as_str().unwrap_or("#ffffff");
                                    let c = egui::Color32::from_hex(hex).unwrap_or(egui::Color32::WHITE);
                                    let mut rgb = [c.r(), c.g(), c.b()];
                                    if ui.color_edit_button_srgb(&mut rgb).labelled_by(label).changed() {
                                        let [r, g, b] = rgb;
                                        changes.push((field.key.clone(), format!("#{r:02x}{g:02x}{b:02x}").into()));
                                    }
                                }
                                Kind::Enum => {
                                    let current = v.as_str().unwrap_or_default();
                                    egui::ComboBox::from_id_salt(id)
                                        .selected_text(current)
                                        .show_ui(ui, |ui| {
                                            for o in &field.options {
                                                if ui.selectable_label(o == current, o).clicked() {
                                                    changes.push((field.key.clone(), o.clone().into()));
                                                }
                                            }
                                        })
                                        .response
                                        .labelled_by(label);
                                }
                                Kind::List => {
                                    let mut items: Vec<Value> = v.as_array().cloned().unwrap_or_default();
                                    let mut dirty = false;
                                    ui.vertical(|ui| {
                                        let mut remove = None;
                                        for (i, item) in items.iter().enumerate() {
                                            ui.horizontal(|ui| {
                                                ui.label(item.as_str().unwrap_or_default());
                                                if ui.small_button("×").clicked() {
                                                    remove = Some(i);
                                                }
                                            });
                                        }
                                        if let Some(i) = remove {
                                            items.remove(i);
                                            dirty = true;
                                        }
                                        ui.horizontal(|ui| {
                                            ui.add(egui::TextEdit::singleline(&mut self.list_new).desired_width(90.0));
                                            if ui.button("Ekle").clicked() && !self.list_new.is_empty() {
                                                items.push(std::mem::take(&mut self.list_new).into());
                                                dirty = true;
                                            }
                                        });
                                    });
                                    if dirty {
                                        changes.push((field.key.clone(), Value::Array(items)));
                                    }
                                }
                            }
                        });
                    }
                });
            }
        });
        for (k, v) in changes {
            self.doc.set(&k, v);
        }
    }

    fn text(&mut self, ui: &mut egui::Ui) {
        let original = self.doc.current().get("dialog").and_then(Value::as_str).unwrap_or_default();
        let mut text = original.to_string();
        let count = text.chars().count();
        ui.label(format!("Diyalog ({count} karakter)"));
        egui::ScrollArea::vertical().auto_shrink(false).id_salt("text").show(ui, |ui| {
            let r = ui.add(
                egui::TextEdit::multiline(&mut text)
                    .id(egui::Id::unique("dialog"))
                    .desired_width(f32::INFINITY)
                    .desired_rows(20),
            );
            if std::mem::take(&mut self.focus_text) {
                r.request_focus();
            }
            if r.changed() {
                self.doc.set("dialog", text.into());
            }
        });
    }

    fn scene(&mut self, ui: &mut egui::Ui) {
        let Some(view) = self.scene.as_mut() else {
            ui.label("wgpu yok");
            return;
        };
        view.update(&self.doc);
        let avail = ui.available_size();
        let scale = (avail.x / SCENE_W as f32).min(avail.y / SCENE_H as f32).max(0.01);
        let size = egui::vec2(SCENE_W as f32 * scale, SCENE_H as f32 * scale);
        ui.add(egui::Image::new((view.id, size)).alt_text("Sahne görünümü"));
    }

    fn panel(&mut self, ui: &mut egui::Ui, p: Panel) {
        match p {
            Panel::Hierarchy => self.hierarchy(ui),
            Panel::Inspector => self.inspector(ui),
            Panel::Text => self.text(ui),
            Panel::Scene => self.scene(ui),
        }
    }
}

impl TabViewer for Panels {
    type Tab = Panel;
    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(tab.title())
    }
    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        tab.title().into()
    }
    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        self.panel(ui, *tab);
    }
    fn is_closeable(&self, _tab: &Panel) -> bool {
        false
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, started: Instant) -> Self {
        install_fonts(&cc.egui_ctx);
        // Dokunmatik ve masaüstünde aynı koyu tema.
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        if cfg!(target_os = "android") {
            // Dokunma hedefi en az ~44 punto (§6 mobil kuralı).
            cc.egui_ctx.all_styles_mut(|s| {
                s.spacing.interact_size.y = 40.0;
                s.spacing.button_padding = egui::vec2(10.0, 8.0);
                s.spacing.scroll = egui::style::ScrollStyle::solid();
            });
        }
        let dock = cc
            .storage
            .and_then(|s| eframe::get_value::<DockState<Panel>>(s, "dock"))
            .map(|d| {
                tracing::info!(target: "rowl.editor", "layout.restored");
                d
            })
            .unwrap_or_else(default_layout);
        let scene = cc.wgpu_render_state.clone().map(|s| {
            let info = s.adapter.get_info();
            tracing::info!(target: "rowl.render", adapter = %info.name, backend = ?info.backend, "gpu.adapter");
            SceneView::new(s)
        });
        let mut open = [false; SCENES];
        open[0] = true;
        let bench = cfg("bench").is_some_and(|v| v == "1").then(Bench::new);
        if bench.is_some() {
            open = [true; SCENES];
        }
        App {
            panels: Panels { doc: Doc::new(), scene, open, list_new: String::new(), scroll_to: None, focus_text: false },
            dock,
            phone_tab: Panel::Text,
            bench,
            started,
            exec_t0: cfg("t0_ns").and_then(|s| s.parse().ok()),
            first_frame_ms: None,
            frames: 0,
            key_probe: cfg("keys").is_some_and(|v| v == "1"),
            cpu_ms: Vec::new(),
        }
    }

    fn report(&mut self, ctx: &egui::Context) {
        let b = self.bench.as_ref().expect("bench");
        let stat = |v: &[f64]| {
            let mut v = v.to_vec();
            v.sort_by(f64::total_cmp);
            if v.is_empty() {
                return Value::Null;
            }
            let p = |q: f64| (v[((v.len() - 1) as f64 * q).round() as usize] * 100.0).round() / 100.0;
            json!({"n": v.len(), "median": p(0.5), "p99": p(0.99), "max": p(1.0)})
        };
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let kb = |key: &str| {
            status
                .lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse::<u64>().ok())
        };
        let adapter = self.panels.scene.as_ref().map(|s| {
            let i = s.state.adapter.get_info();
            format!("{} ({:?})", i.name, i.backend)
        });
        let rep = json!({
            "candidate": "egui",
            "adapter": adapter,
            "screen_points": [ctx.content_rect().width(), ctx.content_rect().height()],
            "pixels_per_point": ctx.pixels_per_point(),
            "first_frame_in_process_ms": self.first_frame_ms.map(|f| f.0),
            "first_frame_from_exec_ms": self.first_frame_ms.and_then(|f| f.1),
            "select_ms": stat(&b.select_ms),
            "key_ms": stat(&b.key_ms),
            "field_to_scene_ms": stat(&b.field_ms),
            "undo_ms": stat(&b.undo_ms),
            "scroll_frame_ms": stat(&b.scroll_ms),
            "frame_cpu_ms": stat(&self.cpu_ms),
            "rss_kb": kb("VmRSS:"),
            "rss_peak_kb": kb("VmHWM:"),
        })
        .to_string();
        match cfg("out") {
            Some(p) => drop(std::fs::write(p, &rep)),
            None => println!("K41_REPORT {rep}"),
        }
        #[cfg(target_os = "android")]
        log::info!("K41_REPORT {rep}");
    }

    fn drive(&mut self, ctx: &egui::Context) {
        let Some(b) = self.bench.as_mut() else { return };
        ctx.request_repaint();
        if b.step == Step::Key(0) && !b.key_fires() {
            // Yazmadan önce uzun metin alanına odak ver.
            self.phone_tab = Panel::Text;
            self.panels.focus_text = true;
        }
        let Some(step) = b.tick() else { return };
        match step {
            Step::Select(n) => {
                self.phone_tab = Panel::Inspector;
                self.panels.doc.select((n as usize * 37 + 1) % 50);
            }
            Step::Key(_) => {}
            Step::Field(n) => {
                self.phone_tab = Panel::Scene;
                self.panels.doc.set("char_x", json!(100 + n * 15));
            }
            Step::Undo(n) => {
                if n % 2 == 0 {
                    self.panels.doc.undo()
                } else {
                    self.panels.doc.redo()
                }
            }
            Step::Scroll(n) => {
                self.phone_tab = Panel::Hierarchy;
                let phase = (n as f32 / 150.0).fract();
                self.panels.scroll_to = Some(if n < 150 { phase * 0.95 } else { (1.0 - phase) * 0.95 });
            }
            Step::Done => {
                self.report(ctx);
                self.bench = None;
                if cfg("exit").is_none_or(|v| v != "0") {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Step::Warmup => {}
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Tuş ölçümü: harf gerçek girdi yolundan (RawInput) verilir.
        if let Some(b) = self.bench.as_ref() {
            if b.key_fires() {
                raw.events.push(egui::Event::Text("ğ".into()));
            }
        }
        // K41_KEYS=1: gerçek klavye/IME olaylarını günlüğe yaz (elle sınama).
        if self.key_probe {
            for e in &raw.events {
                if matches!(e, egui::Event::Text(_) | egui::Event::Ime(_) | egui::Event::Key { .. } | egui::Event::Paste(_)) {
                    #[cfg(target_os = "android")]
                    log::info!("K41_EVENT {e:?}");
                    #[cfg(not(target_os = "android"))]
                    println!("K41_EVENT {e:?}");
                }
            }
        }
        let _ = ctx;
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.bench.is_some() {
            if let Some(s) = frame.info().cpu_usage {
                self.cpu_ms.push(f64::from(s) * 1e3);
            }
        }
        self.frames += 1;
        if self.frames == 2 {
            let in_proc = self.started.elapsed().as_secs_f64() * 1e3;
            let from_exec = self.exec_t0.map(|t0| (now_ns().saturating_sub(t0)) as f64 / 1e6);
            self.first_frame_ms = Some((in_proc, from_exec));
            tracing::info!(target: "rowl.editor", startup_ms = in_proc, "frame.first");
            #[cfg(target_os = "android")]
            log::info!("K41_FIRST_FRAME {in_proc:.1}");
            ctx.request_repaint();
        }
        if self.frames < 2 {
            ctx.request_repaint();
        }
        self.drive(ctx);
        let (undo, redo) = ctx.input(|i| {
            (
                i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                i.modifiers.command && i.key_pressed(egui::Key::Y),
            )
        });
        // Metin alanı odaktayken egui'nin kendi geri alması çalışır.
        if !ctx.egui_wants_keyboard_input() {
            if undo {
                self.panels.doc.undo();
            }
            if redo {
                self.panels.doc.redo();
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let phone = ui.ctx().content_rect().width() < PHONE_WIDTH
            || cfg!(target_os = "android");
        // Android'de durum çubuğu ve gezinme çubuğu içerikle çakışmasın.
        if cfg!(target_os = "android") {
            egui::Panel::top("inset").exact_size(36.0).show(ui, |_| {});
        }
        if phone {
            egui::Panel::top("tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for p in Panel::ALL {
                        if ui.selectable_label(self.phone_tab == p, p.title()).clicked() {
                            self.phone_tab = p;
                        }
                    }
                });
            });
            egui::CentralPanel::default().show(ui, |ui| {
                let tab = self.phone_tab;
                self.panels.panel(ui, tab);
            });
        } else {
            egui::Panel::top("bar").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Rowl mini editör (egui)");
                    if ui.button("Yerleşimi sıfırla").clicked() {
                        self.dock = default_layout();
                    }
                });
            });
            DockArea::new(&mut self.dock)
                .style(Style::from_egui(ui.style().as_ref()))
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(ui, &mut self.panels);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "dock", &self.dock);
        tracing::info!(target: "rowl.editor", "layout.saved");
    }
}

pub fn run(options: Options) -> eframe::Result {
    let started = Instant::now();
    if std::env::var("K41_TRACE").is_ok_and(|v| v == "1") {
        let _ = tracing_subscriber::fmt().json().with_writer(std::io::stderr).try_init();
    }
    let _ = &options;
    #[allow(unused_mut)]
    let mut native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("k41-egui")
            .with_app_id("k41-egui")
            .with_inner_size([1600.0, 900.0]),
        persist_window: false,
        ..Default::default()
    };
    // Ölçümde iki aday aynı pencere boyutunda (tam ekran) koşar.
    if std::env::var("K41_FULLSCREEN").is_ok_and(|v| v == "1") {
        native.viewport = native.viewport.with_fullscreen(true);
    }
    if let Ok(p) = std::env::var("K41_LAYOUT") {
        native.persistence_path = Some(p.into());
    }
    #[cfg(target_os = "android")]
    {
        native.android_app = options.android_app;
    }
    eframe::run_native("k41-egui", native, Box::new(move |cc| Ok(Box::new(App::new(cc, started)))))
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("k41"));
    if let Err(e) = run(Options { android_app: Some(app) }) {
        log::error!("{e}");
    }
}

//! Deterministic synthetic project and save-file generator (fixed seeds).

use crate::model::{
    ChoiceOption, Component, ComponentData, ComponentState, DialogueLine, DialogueStyle,
    Flow, FlowEdge, HistoryEntry, RollbackStep, SaveAudio, SaveFile, SaveLabel, SaveMusic,
    SavePosition, Scene, SceneObject, VarOp, VariableDecl, VariableValue,
};
use std::collections::BTreeMap;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    fn coin(&mut self) -> bool {
        self.below(2) == 0
    }

    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len() as u64) as usize]
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Deterministic UUIDv7-shaped text id (version nibble 7, variant 10xx).
pub fn uuid_v7(rng: &mut Rng) -> String {
    let mut b = [0u8; 16];
    for i in 0..2 {
        b[i * 8..i * 8 + 8].copy_from_slice(&rng.next_u64().to_be_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x70;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{}-{}-{}-{}-{}",
        hex(&b[0..4]),
        hex(&b[4..6]),
        hex(&b[6..8]),
        hex(&b[8..10]),
        hex(&b[10..16])
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSize {
    Small,
    Medium,
    Large,
}

impl ProjectSize {
    pub const ALL: [ProjectSize; 3] = [ProjectSize::Small, ProjectSize::Medium, ProjectSize::Large];

    pub fn scenes(self) -> usize {
        match self {
            ProjectSize::Small => 20,
            ProjectSize::Medium => 200,
            ProjectSize::Large => 1000,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ProjectSize::Small => "small",
            ProjectSize::Medium => "medium",
            ProjectSize::Large => "large",
        }
    }
}

const SPEAKERS: &[&str] = &["Elif", "Mert", "Zeynep", "Kaan", "Anlatıcı"];
const CHARACTERS: &[&str] = &["margot", "evelyn", "kaptan", "nine"];
const EXPRESSIONS: &[&str] = &["neutral", "smile", "serious", "surprised"];
const ENTERS: &[&str] = &["none", "fade", "slide_left", "slide_right"];
const BACKGROUNDS: &[&str] = &[
    "asset:images/meadow.jpg",
    "asset:images/valley.jpg",
    "asset:images/harbor.jpg",
    "asset:images/forest.jpg",
];
const MUSIC_TRACKS: &[&str] = &[
    "asset:audio/music/dawn.ogg",
    "asset:audio/music/valley.ogg",
    "asset:audio/music/harbor.ogg",
];
const TITLES: &[&str] = &[
    "Sabah Vakti", "Yol Ayrımı", "Eski Liman", "Orman Yolu", "Tepe Evi",
    "Pazar Yeri", "Sessiz Avlu", "Nehir Kıyısı",
];
const PLACES: &[&str] = &["vadi", "liman", "orman yolu", "pazar yeri", "nehir kıyısı"];
const TIMES: &[&str] = &["şafak sökerken", "akşam çökerken", "öğle sıcağında", "gece yarısı"];
const NAMES: &[&str] = &["Elif", "Mert", "Zeynep", "Kaan", "indigo şalı"];

fn sentence(rng: &mut Rng) -> String {
    let place = *rng.pick(PLACES);
    let time = *rng.pick(TIMES);
    let name = *rng.pick(NAMES);
    if rng.below(8) == 0 {
        return format!("{place} üzerinde {time}, {name} <b>sessizce</b> uzaklara bakıyor.");
    }
    match rng.below(4) {
        0 => format!("{place} üzerinde {time} çöküyor, {name} yavaş adımlarla ilerliyor."),
        1 => format!("{name}, {place} tarafına dönüp <i>dikkatle</i> etrafı dinliyor."),
        2 => format!("Rüzgâr {time} {place} boyunca esiyor, {name} beklemeye devam ediyor."),
        _ => format!("{name} derin bir nefes aldı, {place} her zamankinden daha sessizdi."),
    }
}

fn choice_text(rng: &mut Rng) -> String {
    match rng.below(4) {
        0 => "Çayıra doğru yürümek".to_string(),
        1 => "Tepeye tırmanmak".to_string(),
        2 => "Bir süre daha beklemek".to_string(),
        _ => "Liman yolunu izlemek".to_string(),
    }
}

fn transform(x: i32, y: i32, w: i32, h: i32, layer: i64) -> ComponentData {
    ComponentData {
        position: Some([x, y]),
        size: Some([w, h]),
        scale: Some(1.0),
        rotation: Some(0.0),
        layer: Some(layer),
        ..Default::default()
    }
}

fn sprite(image: String) -> ComponentData {
    ComponentData {
        image: Some(image),
        fit: Some("cover".to_string()),
        ..Default::default()
    }
}

fn character_data(definition: String, expression: &str, enter: &str) -> ComponentData {
    ComponentData {
        definition: Some(definition),
        expression: Some(expression.to_string()),
        enter: Some(enter.to_string()),
        visible: Some(true),
        ..Default::default()
    }
}

fn dialogue_data(speaker: String, lines: Vec<DialogueLine>, speed: f64, typewriter: bool) -> ComponentData {
    ComponentData {
        speaker: Some(speaker),
        typewriter_enabled: Some(typewriter),
        text_speed: Some(speed),
        auto_advance: Some(false),
        style: Some(DialogueStyle { font_size: 24 }),
        lines: Some(lines),
        ..Default::default()
    }
}

fn component(rng: &mut Rng, type_: &str, data: ComponentData) -> Component {
    Component {
        id: uuid_v7(rng),
        type_: type_.to_string(),
        enabled: rng.below(12) != 0,
        data,
    }
}

fn build_scene(rng: &mut Rng, idx: usize, ids: &[String], chapter_id: &str) -> Scene {
    let count = ids.len();
    let bg_id = uuid_v7(rng);
    let mut bg_components = vec![
        component(rng, "rowl.transform", transform(0, 0, 1920, 1080, 0)),
        component(
            rng,
            "rowl.sprite",
            sprite(BACKGROUNDS[idx % BACKGROUNDS.len()].to_string()),
        ),
    ];
    if idx % 2 == 0 {
        bg_components.push(component(
            rng,
            "rowl.music",
            ComponentData {
                track: Some(MUSIC_TRACKS[idx % MUSIC_TRACKS.len()].to_string()),
                transition: Some("fade".to_string()),
                duration_s: Some(1.5),
                looping: Some(true),
                gain: Some(0.8),
                ..Default::default()
            },
        ));
    }
    let background = SceneObject {
        id: bg_id.clone(),
        name: "Arka plan".to_string(),
        active: true,
        parent: None,
        components: bg_components,
    };
    let mut objects = vec![background];

    let char_count = 1 + rng.below(2) as usize;
    for c in 0..char_count {
        let name = CHARACTERS[(idx + c) % CHARACTERS.len()];
        let expression = *rng.pick(EXPRESSIONS);
        let enter = *rng.pick(ENTERS);
        let oid = uuid_v7(rng);
        objects.push(SceneObject {
            id: oid,
            name: format!("Karakter {}", c + 1),
            active: true,
            parent: if c == 0 { Some(bg_id.clone()) } else { None },
            components: vec![
                component(
                    rng,
                    "rowl.transform",
                    transform(220 + (c as i32) * 900, 340, 360, 540, 1),
                ),
                component(
                    rng,
                    "rowl.sprite",
                    sprite(format!("asset:images/{name}.jpg")),
                ),
                component(
                    rng,
                    "rowl.character",
                    character_data(format!("ref:character:{name}"), expression, enter),
                ),
            ],
        });
    }

    let line_count = 50 + rng.below(351) as usize;
    let mut lines = Vec::with_capacity(line_count);
    for _ in 0..line_count {
        lines.push(DialogueLine {
            content_id: uuid_v7(rng),
            text: sentence(rng),
            voice: if rng.below(5) == 0 {
                Some(format!("asset:audio/voice/line-{}.ogg", rng.below(100000)))
            } else {
                None
            },
        });
    }
    let speaker = (*rng.pick(SPEAKERS)).to_string();
    let speed = *rng.pick(&[30.0_f64, 45.0, 60.0]);
    let transform_c = component(rng, "rowl.transform", transform(80, 860, 1760, 180, 2));
    let coin = rng.coin();
    let mut dlg_components = vec![
        transform_c,
        component(rng, "rowl.dialogue", dialogue_data(speaker, lines, speed, coin)),
    ];

    if idx == 0 || rng.below(10) < 3 {
        let opt_count = 2 + rng.below(3) as usize;
        let mut options = Vec::with_capacity(opt_count);
        for j in 0..opt_count {
            let when = if j == 1 {
                Some("gold >= 10 and met_margot".to_string())
            } else {
                None
            };
            let if_false = if when.is_some() {
                Some(if j % 2 == 0 { "hidden" } else { "locked" }.to_string())
            } else {
                None
            };
            let locked_hint = if if_false.as_deref() == Some("locked") {
                Some("10 altın gerekir".to_string())
            } else {
                None
            };
            options.push(ChoiceOption {
                id: uuid_v7(rng),
                content_id: uuid_v7(rng),
                text: choice_text(rng),
                to: ids[(idx + 1 + j) % count].clone(),
                when,
                label: format!("secenek_{j}"),
                if_false,
                locked_hint,
                always: j == 0 && idx % 5 == 0,
            });
        }
        dlg_components.push(component(
            rng,
            "rowl.choice",
            ComponentData {
                options: Some(options),
                ..Default::default()
            },
        ));
    }

    if idx == 0 || rng.coin() {
        dlg_components.push(component(
            rng,
            "rowl.set_variables",
            ComponentData {
                ops: Some(vec![
                    VarOp {
                        var: "gold".to_string(),
                        op: "add".to_string(),
                        value: VariableValue::Int(5),
                    },
                    VarOp {
                        var: "met_margot".to_string(),
                        op: "toggle".to_string(),
                        value: VariableValue::Bool(true),
                    },
                ]),
                ..Default::default()
            },
        ));
    }

    objects.push(SceneObject {
        id: uuid_v7(rng),
        name: "Diyalog".to_string(),
        active: true,
        parent: None,
        components: dlg_components,
    });

    let mut next = vec![FlowEdge {
        id: uuid_v7(rng),
        to: ids[(idx + 1) % count].clone(),
        when: None,
    }];
    if idx % 3 == 0 {
        next.push(FlowEdge {
            id: uuid_v7(rng),
            to: ids[(idx + 2) % count].clone(),
            when: Some("gold >= 25".to_string()),
        });
    }

    Scene {
        format: "rowl.scene/1".to_string(),
        id: ids[idx].clone(),
        title: format!("Sahne {} — {}", idx + 1, *rng.pick(TITLES)),
        chapter: chapter_id.to_string(),
        objects,
        flow: Flow { next },
    }
}

pub fn generate_project(size: ProjectSize) -> Vec<Scene> {
    let count = size.scenes();
    let mut rng = Rng::new(0x5EED_0001 ^ (count as u64).wrapping_mul(0x1000_0000_01));
    let chapter_id = uuid_v7(&mut rng);
    let ids: Vec<String> = (0..count).map(|_| uuid_v7(&mut rng)).collect();
    (0..count)
        .map(|i| build_scene(&mut rng, i, &ids, &chapter_id))
        .collect()
}

pub fn generate_variables(count: usize, rng: &mut Rng) -> Vec<VariableDecl> {
    const TYPES: [&str; 4] = ["int", "bool", "string", "float"];
    (0..count)
        .map(|i| {
            let type_ = TYPES[i % 4];
            let default_value = match type_ {
                "int" => VariableValue::Int(0),
                "bool" => VariableValue::Bool(false),
                "string" => VariableValue::Text(String::new()),
                _ => VariableValue::Float(0.0),
            };
            VariableDecl {
                id: uuid_v7(rng),
                name: format!("var_{i:05}"),
                type_: type_.to_string(),
                default_value,
                scope: if i % 10 == 9 {
                    Some("persistent".to_string())
                } else {
                    None
                },
            }
        })
        .collect()
}

pub fn generate_save(scene_ids: &[String]) -> SaveFile {
    let mut rng = Rng::new(0x5A11_E5EED);
    let decls = generate_variables(10_000, &mut rng);
    let var_ids: Vec<String> = decls.iter().map(|d| d.id.clone()).collect();

    let mut variables = BTreeMap::new();
    for (i, decl) in decls.iter().enumerate() {
        let value = if i == 997 {
            VariableValue::List(vec![
                "anahtar".to_string(),
                "fener".to_string(),
                "harita".to_string(),
            ])
        } else if i == 1991 {
            VariableValue::Map(
                [("margot", 5_i64), ("evelyn", 3)]
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect(),
            )
        } else {
            match decl.type_.as_str() {
                "int" => VariableValue::Int(rng.below(2001) as i64 - 1000),
                "bool" => VariableValue::Bool(rng.coin()),
                "string" => VariableValue::Text((*rng.pick(NAMES)).to_string()),
                _ => VariableValue::Float((rng.below(10_000) as f64) / 10.0),
            }
        };
        variables.insert(decl.id.clone(), value);
    }

    let mut state = BTreeMap::new();
    for i in 0..500 {
        let key = uuid_v7(&mut rng);
        state.insert(
            key,
            ComponentState {
                visible: if i % 3 == 0 { None } else { Some(i % 2 == 0) },
                expression: if i % 2 == 0 {
                    Some((*rng.pick(EXPRESSIONS)).to_string())
                } else {
                    None
                },
            },
        );
    }

    let trail: Vec<String> = (0..5000)
        .map(|i| scene_ids[i % scene_ids.len()].clone())
        .collect();
    let history: Vec<HistoryEntry> = (0..5000)
        .map(|i| HistoryEntry {
            scene: scene_ids[i % scene_ids.len()].clone(),
            line: uuid_v7(&mut rng),
        })
        .collect();

    let mut rollback = Vec::with_capacity(50);
    for step in 0..50_i64 {
        let mut vars = BTreeMap::new();
        for k in 0..3 {
            vars.insert(
                var_ids[(step as usize) * 3 + k].clone(),
                VariableValue::Int(step * 3 + k as i64),
            );
        }
        let mut step_state = BTreeMap::new();
        if step % 5 == 0 {
            step_state.insert(
                uuid_v7(&mut rng),
                ComponentState {
                    visible: Some(false),
                    expression: Some("smile".to_string()),
                },
            );
        }
        rollback.push(RollbackStep {
            variables: vars,
            state: step_state,
        });
    }

    SaveFile {
        format: "rowl.save/1".to_string(),
        game_id: "3f9c2e8a-1b2c-4d5e-8f60-1234567890ab".to_string(),
        game_version: "1.2.0".to_string(),
        saved_at: "2026-11-29T18:04:11Z".to_string(),
        playtime_s: 4211.5,
        label: SaveLabel {
            chapter: "Sabah".to_string(),
            scene: "Yol Ayrımı".to_string(),
            line: "Şafak sökerken…".to_string(),
        },
        position: SavePosition {
            scene: scene_ids[0].clone(),
            line: history[0].line.clone(),
            line_index: 0,
        },
        variables,
        state,
        audio: SaveAudio {
            music: Some(SaveMusic {
                asset: "asset:audio/dawn.ogg".to_string(),
                position_s: 31.2,
            }),
        },
        trail,
        history,
        rollback,
    }
}

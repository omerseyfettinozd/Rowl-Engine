//! Field by field mapping of the old component types (docs/design/veri-modeli.md §6 and §11).

use rowl_schema::{Document, Style, Value, VarType};
use rowl_story::Condition as EngineCondition;
use rowl_util::Id;

use crate::fields::{Fields, Map, number_of, show};
use crate::report::Report;
use crate::scene::{Builder, Condition, OldComponent, OldEdge, OldObject, map, text};
use crate::story::{Story, node_id, old_number};

/// Look of the dialogue box; it goes into a style file.
const BOX_LOOK: [&str; 10] = [
    "font_size",
    "speaker_font_size",
    "text_color",
    "speaker_color",
    "text_alignment",
    "box_opacity",
    "box_color",
    "border_color",
    "border_thickness",
    "corner_radius",
];
/// Look of one choice button; images are handled apart.
const BUTTON_LOOK: [&str; 18] = [
    "style_preset",
    "font_size",
    "font_family",
    "text_color",
    "background_color",
    "hover_color",
    "disabled_color",
    "border_color",
    "border_thickness",
    "corner_radius",
    "width",
    "height",
    "padding",
    "text_alignment",
    "x",
    "y",
    "opacity",
    "anchor",
];
const BUTTON_IMAGES: [&str; 5] = [
    "normal_image",
    "hover_image",
    "pressed_image",
    "disabled_image",
    "background_image",
];

struct Speaking {
    sprite: String,
    blip: [Option<Value>; 4],
}

const BLIP_KEYS: [&str; 4] = [
    "voice_blip_sound",
    "voice_blip_pitch",
    "voice_blip_variance",
    "voice_blip_cadence",
];

fn is_default_blip(index: usize, value: &Value) -> bool {
    match index {
        0 => *value == text(""),
        1 => number_of(value) == Some(1.0),
        2 => number_of(value) == Some(0.08),
        _ => number_of(value) == Some(1.0),
    }
}

/// What the components of one node need to know about each other.
pub(crate) struct Context<'a> {
    node: u64,
    edges: &'a mut Vec<OldEdge>,
    /// Characters that run, for the voice the old engine lent to their lines.
    characters: Vec<Speaking>,
    voice_used: bool,
    /// Data of `speaker` and `dialogue_box` components, which override the first dialogue.
    overrides: Map,
    dialogue_seen: bool,
    pub(crate) condition: Option<Condition>,
}

impl<'a> Context<'a> {
    pub(crate) fn new(node: u64, objects: &[OldObject], edges: &'a mut Vec<OldEdge>) -> Self {
        let running = objects
            .iter()
            .filter(|object| object.active)
            .flat_map(|object| &object.components)
            .filter(|component| component.enabled);
        let mut characters = Vec::new();
        let mut overrides = Map::new();
        for component in running {
            let data = &component.data;
            match component.kind.as_str() {
                "character" => characters.push(Speaking {
                    sprite: match data.get("sprite") {
                        Some(Value::Text(sprite)) => sprite.clone(),
                        _ => String::new(),
                    },
                    blip: BLIP_KEYS.map(|key| data.get(key).cloned()),
                }),
                "speaker" => {
                    for key in ["speaker", "dialogue", "content_id"] {
                        if let Some(value) = data.get(key) {
                            overrides.insert(key.to_owned(), value.clone());
                        }
                    }
                }
                "dialogue_box" => {
                    for key in ["x", "y", "width", "height"] {
                        if let Some(value) = data.get(key) {
                            overrides.insert(key.to_owned(), value.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        Self {
            node,
            edges,
            characters,
            voice_used: false,
            overrides,
            dialogue_seen: false,
            condition: None,
        }
    }
}

pub(crate) fn convert(
    story: &mut Story<'_>,
    context: &mut Context<'_>,
    builder: &mut Builder,
    component: OldComponent,
    report: &mut Report,
) {
    let OldComponent {
        kind,
        id,
        enabled,
        mut data,
    } = component;
    let old = Old { id: &id, enabled };
    match kind.as_str() {
        "background" => background(story, builder, &old, &mut data, report),
        "character" => character(story, builder, &old, &mut data, report),
        "dialogue" => dialogue(story, context, builder, &old, &mut data, report),
        "choice" => choice(story, context, builder, &old, &mut data, report),
        "variable" => variable(story, builder, &old, &mut data, report),
        "audio" => audio(story, builder, &old, &mut data, report),
        "camera" => camera(story, builder, &old, &mut data, report),
        "transition" | "screen_fx" | "visual_fx" => {
            transition(story, builder, &old, &mut data, report);
        }
        "script" => script(story, builder, &old, &mut data, report),
        "condition" => condition(story, context, &mut data, report),
        "speaker" => {
            data.info(report, "", "merged into the dialogue of the scene");
            for key in ["speaker", "dialogue", "content_id"] {
                data.take(key);
            }
        }
        "dialogue_box" => {
            data.info(report, "", "merged into the dialogue of the scene");
            for key in ["x", "y", "width", "height"] {
                data.take(key);
            }
        }
        other => {
            let message = format!("component type `{other}` is unknown, not converted");
            data.warn(report, "", message);
        }
    }
    data.finish(report);
}

struct Old<'a> {
    id: &'a str,
    enabled: bool,
}

/// Position and size with the old engine's values for missing ones.
fn transform(data: &mut Fields, report: &mut Report, default: [i64; 4], layer: i64) -> Map {
    let [x, y, width, height] = ["x", "y", "width", "height"].map(|key| data.number(report, key));
    let [dx, dy, dw, dh] = default.map(Value::Int);
    let mut out = map([
        (
            "position",
            Value::List(vec![x.unwrap_or(dx), y.unwrap_or(dy)]),
        ),
        (
            "size",
            Value::List(vec![width.unwrap_or(dw), height.unwrap_or(dh)]),
        ),
    ]);
    if let Some(rotation) = data.number(report, "rotation") {
        out.insert("rotation".to_owned(), rotation);
    }
    if layer != 0 {
        out.insert("layer".to_owned(), Value::Int(layer));
    }
    out
}

fn scale(data: &mut Fields, report: &mut Report, transform: &mut Map, used_by_old: bool) {
    if let Some(scale) = data.number(report, "scale") {
        if !used_by_old && number_of(&scale) != Some(1.0) {
            let message = "the old engine ignored this scale; it now takes effect";
            data.warn(report, "scale", message);
        }
        transform.insert("scale".to_owned(), scale);
    }
}

fn background(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let mut place = transform(data, report, [0, 0, 1920, 1080], 0);
    scale(data, report, &mut place, false);
    let texture = data.text(report, "texture");
    let image = story
        .assets
        .reference(report, data, "texture", texture, "images");
    let mut sprite = map([("image", image), ("fit", text("stretch"))]);
    if let Some(opacity) = data.float(report, "opacity") {
        sprite.insert("opacity".to_owned(), Value::Float(opacity.clamp(0.0, 1.0)));
    }
    let [px, py] = [
        ("parallax_x", "parallaxFactorX"),
        ("parallax_y", "parallaxFactorY"),
    ]
    .map(|(key, alias)| {
        data.float(report, key)
            .or_else(|| data.float(report, alias))
    });
    if px.is_some() || py.is_some() {
        let pair = [px, py].map(|p| Value::Float(p.unwrap_or(1.0)));
        sprite.insert("parallax".to_owned(), Value::List(pair.to_vec()));
    }
    builder.place(story, "background", old.id, old.enabled, place);
    builder.add(story, "sprite", old.id, old.enabled, sprite);
}

/// The images of `layers` in drawing order with their opacity.
fn layers(data: &mut Fields, report: &mut Report) -> Vec<(String, f64)> {
    let path = data.at("layers");
    let value = match data.take("layers") {
        // The editor stores the object; a re-saved file may hold it as text.
        Some(Value::Text(raw)) => serde_json::from_str(&raw).ok(),
        other => other,
    };
    let Some(mut slots) = value.and_then(|v| Fields::of(v, &data.file, path, report)) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for slot in ["body", "face", "outfit", "accessory"] {
        match slots.take(slot) {
            Some(Value::Text(image)) => found.push((image, 1.0)),
            Some(value) => {
                let path = slots.at(slot);
                let Some(mut entry) = Fields::of(value, &slots.file, path, report) else {
                    continue;
                };
                let image = entry.text(report, "asset").unwrap_or_default();
                let opacity = entry.float(report, "opacity").unwrap_or(1.0);
                if entry.boolean(report, "visible").unwrap_or(true) {
                    found.push((image, opacity.clamp(0.0, 1.0)));
                }
                entry.finish(report);
            }
            None => {}
        }
    }
    slots.finish(report);
    found.retain(|(image, opacity)| !image.is_empty() && *opacity > 0.0);
    found
}

/// The cells of an image that are shown one after the other.
fn sheet(data: &mut Fields, report: &mut Report) -> Option<Map> {
    let numbers = ["sheet_cols", "sheet_rows", "sheet_fps", "sheet_start"];
    let [columns, rows, fps, start] = numbers.map(|key| data.float(report, key));
    let again = match data.take("sheet_loop") {
        Some(Value::Bool(again)) => again,
        Some(Value::Int(again)) => again != 0,
        _ => true,
    };
    if columns.is_none() && rows.is_none() && fps.is_none() {
        return None;
    }
    let (columns, rows) = (columns.unwrap_or(0.0), rows.unwrap_or(0.0));
    let fps = fps.unwrap_or(0.0);
    let good = [columns, rows]
        .iter()
        .all(|side| (1.0..=64.0).contains(side));
    if !good || columns * rows <= 1.0 || !(fps > 0.0 && fps <= 120.0) {
        let message = "the old engine showed the whole image, because the numbers make no sheet";
        data.warn(report, "sheet_cols", message);
        return None;
    }
    let whole = |number: f64| Value::Int(number as i64);
    let cells = columns.trunc() * rows.trunc();
    let start = start.unwrap_or(0.0).trunc().rem_euclid(cells);
    Some(map([
        ("columns", whole(columns)),
        ("rows", whole(rows)),
        ("fps", Value::Float(fps)),
        ("repeat", text(if again { "again" } else { "once" })),
        ("start", whole(start)),
    ]))
}

fn character(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let mut place = transform(data, report, [1440, 340, 360, 540], 1);
    let [sx, sy] = ["scale_x", "scale_y"].map(|key| data.float(report, key));
    let uniform = data.number(report, "scale");
    let base = uniform.as_ref().and_then(number_of).unwrap_or(1.0);
    let (sx, sy) = (sx.unwrap_or(base), sy.unwrap_or(base));
    if sx.to_bits() != sy.to_bits() {
        let message = format!("different width and height scale ({sx}, {sy}); {sx} used for both");
        data.warn(report, "scale_y", message);
    }
    if uniform.is_some() || sx.to_bits() != 1f64.to_bits() {
        place.insert("scale".to_owned(), Value::Float(sx));
    }

    let sprite = data.text(report, "sprite").unwrap_or_default();
    let mut images = layers(data, report);
    if images.is_empty() {
        images.push((sprite.clone(), 1.0));
    } else if images.first().is_some_and(|(first, _)| *first != sprite) && !sprite.is_empty() {
        let message = format!("the layers were drawn instead of this image, dropped: {sprite}");
        data.warn(report, "sprite", message);
    }
    if let Some(Value::List(expressions)) = data.take("expressions")
        && !expressions.is_empty()
    {
        let message = format!(
            "expressions have no character definition to live in, not converted: {}",
            show(&Value::List(expressions))
        );
        data.warn(report, "expressions", message);
    }
    data.ignore(&["position", "maintain_aspect_ratio"]);
    // Their effect is applied to the dialogue; see `Context`.
    data.ignore(&BLIP_KEYS);
    data.ignore(&["typewriter_sound"]);

    let book = sheet(data, report);
    for (index, (image, opacity)) in images.into_iter().enumerate() {
        let image = story
            .assets
            .reference(report, data, "sprite", Some(image), "images");
        let mut sprite = map([("image", image), ("fit", text("contain"))]);
        if opacity < 1.0 {
            sprite.insert("opacity".to_owned(), Value::Float(opacity));
        }
        if let (0, Some(book)) = (index, &book) {
            sprite.insert("flipbook".to_owned(), Value::Map(book.clone()));
        }
        let old_id = if index == 0 {
            old.id.to_owned()
        } else {
            data.info(report, "layers", "each further layer became its own object");
            format!("{}:layer{index}", old.id)
        };
        builder.place(story, "character", &old_id, old.enabled, place.clone());
        builder.add(story, "sprite", &old_id, old.enabled, sprite);
        if index == 0 {
            let definition = map([("definition", Value::Null)]);
            builder.add(story, "character", &old_id, old.enabled, definition);
        }
    }
}

/// A content id that is kept as it is, or a new one.
fn content_id(
    story: &mut Story<'_>,
    data: &Fields,
    report: &mut Report,
    old: Option<String>,
    name: &str,
    line: &str,
) -> Value {
    let kept = old.filter(|id| !id.is_empty()).and_then(|id| {
        let parsed = id.parse::<Id>().ok();
        if parsed.is_none() {
            let message = format!("not a content id, replaced: {id}");
            data.warn(report, "content_id", message);
        }
        parsed.map(|parsed| (id, parsed))
    });
    let (written, id) = kept.unwrap_or_else(|| {
        let id = story.id(name);
        (id.to_string(), id)
    });
    if story
        .lines
        .insert(id, line.to_owned())
        .is_some_and(|other| other != line)
    {
        let message = format!("content id {written} is used for different texts");
        data.warn(report, "content_id", message);
    }
    Value::Text(written)
}

fn style(story: &mut Story<'_>, kind: &'static str, look: Map) -> Value {
    if look.is_empty() {
        return Value::Null;
    }
    let key = (kind, serde_json::to_string(&look).unwrap_or_default());
    if let Some(id) = story.styles.get(&key) {
        return text(id.to_string());
    }
    let number = story.styles.keys().filter(|(k, _)| *k == kind).count() + 1;
    let id = story.id(&format!("style:{kind}:{}", key.1));
    let style = Style {
        id,
        name: format!("{kind} {number}"),
        extra: look,
    };
    story.out.insert(
        format!("styles/{kind}-{number}.style.json"),
        style.to_json(),
    );
    story.styles.insert(key, id);
    text(id.to_string())
}

/// Takes the look fields out of `data` into `look`; returns their names.
fn take_look(data: &mut Fields, keys: &[&str], look: &mut Map) -> Vec<String> {
    let mut moved = Vec::new();
    for key in keys {
        if let Some(value) = data.take(key) {
            look.insert((*key).to_owned(), value);
            moved.push((*key).to_owned());
        }
    }
    moved
}

fn take_image(
    story: &Story<'_>,
    data: &mut Fields,
    report: &mut Report,
    key: &str,
    look: &mut Map,
) -> bool {
    let image = data.text(report, key);
    let image = story.assets.reference(report, data, key, image, "images");
    let found = image != Value::Null;
    if found {
        look.insert(key.to_owned(), image);
    }
    found
}

fn dialogue(
    story: &mut Story<'_>,
    context: &mut Context<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let first = !std::mem::replace(&mut context.dialogue_seen, true);
    let mut overrides = if first {
        std::mem::take(&mut context.overrides)
    } else {
        Map::new()
    };
    let replaced =
        |key: &str, own: Option<Value>, overrides: &mut Map| overrides.remove(key).or(own);
    for key in [
        "x",
        "y",
        "width",
        "height",
        "speaker",
        "dialogue",
        "content_id",
    ] {
        let own = data.take(key);
        if let Some(value) = replaced(key, own, &mut overrides) {
            data.put(key, value);
        }
    }

    let mut place = transform(data, report, [80, 860, 1760, 180], 2);
    scale(data, report, &mut place, false);
    let speaker = data.text(report, "speaker").unwrap_or_else(|| {
        data.warn(
            report,
            "speaker",
            "missing; the old engine showed `Evelyn`, left empty",
        );
        String::new()
    });
    let line = data.text(report, "dialogue").unwrap_or_default();
    let old_content = data.text(report, "content_id");
    let name = format!("line:{}:{}", context.node, old.id);
    let content = content_id(story, data, report, old_content, &name, &line);

    let mut out = map([("speaker", text(&speaker))]);
    let lines = map([("content_id", content), ("text", text(line))]);
    out.insert("lines".to_owned(), Value::List(vec![Value::Map(lines)]));
    for key in ["typewriter_enabled", "auto_advance"] {
        if let Some(value) = data.boolean(report, key) {
            out.insert(key.to_owned(), Value::Bool(value));
        }
    }
    if let Some(delay) = data.number(report, "auto_advance_delay") {
        out.insert("auto_advance_delay".to_owned(), delay);
    }
    // Milliseconds per letter become letters per second; the old engine clamped to 1..=1000.
    let old_speed = data.float(report, "text_speed").unwrap_or(30.0);
    let speed = 1000.0 / old_speed.trunc().clamp(1.0, 1000.0);
    out.insert("text_speed".to_owned(), Value::Float(speed));

    let typewriter = data.text(report, "typewriter_sound");
    let own_blip = data.text(report, "voice_blip_sound");
    let has_sound = typewriter
        .as_ref()
        .or(own_blip.as_ref())
        .is_some_and(|s| !s.is_empty());
    let mut blip_sound = if typewriter.is_some() {
        if own_blip.as_ref().is_some_and(|s| !s.is_empty()) {
            data.warn(
                report,
                "voice_blip_sound",
                "the old engine used typewriter_sound, dropped",
            );
        }
        None
    } else {
        own_blip
    };
    let mut numbers = [
        ("voice_blip_pitch", "pitch"),
        ("voice_blip_variance", "variance"),
        ("voice_blip_cadence", "cadence"),
    ]
    .map(|(key, new)| (new, data.number(report, key)));

    // The old engine lent a character's voice to the line when its own was the default.
    let alone = context.characters.len() == 1;
    let speaking = context.characters.iter().find(|c| {
        alone
            || (!speaker.is_empty()
                && !c.sprite.is_empty()
                && (c.sprite.contains(&speaker) || speaker.contains(&c.sprite)))
    });
    if let Some(Speaking {
        blip: [sound, rest @ ..],
        ..
    }) = speaking
    {
        if !has_sound && let Some(Value::Text(sound)) = sound {
            blip_sound = Some(sound.clone());
        }
        for (index, ((_, own), lent)) in numbers.iter_mut().zip(rest).enumerate() {
            let own_is_default = own.as_ref().is_none_or(|v| is_default_blip(index + 1, v));
            if own_is_default
                && let Some(lent) = lent.as_ref().filter(|v| number_of(v).is_some())
                && !is_default_blip(index + 1, lent)
            {
                *own = Some(lent.clone());
            }
        }
        context.voice_used = true;
    }

    let typewriter = story
        .assets
        .reference(report, data, "typewriter_sound", typewriter, "audio");
    out.insert("typewriter_sound".to_owned(), typewriter);
    let blip_sound = story
        .assets
        .reference(report, data, "voice_blip_sound", blip_sound, "audio");
    let mut blip = map([("sound", blip_sound)]);
    for (key, value) in numbers {
        if let Some(value) = value {
            blip.insert(key.to_owned(), value);
        }
    }
    if let Some(skip) = data.boolean(report, "voice_blip_skip_punctuation") {
        blip.insert("skip_punctuation".to_owned(), Value::Bool(skip));
    }
    if let Some(gain) = data.float(report, "voice_blip_volume") {
        blip.insert("gain".to_owned(), Value::Float(gain.clamp(0.0, 1.0)));
    }
    out.insert("voice_blip".to_owned(), Value::Map(blip));

    let channel = data.number(report, "voice_blip_channel");
    let channel_name = data.text(report, "voice_blip_channel_name");
    if channel.as_ref().and_then(number_of) == Some(2.0)
        || channel_name
            .as_ref()
            .is_some_and(|n| n.eq_ignore_ascii_case("sfx"))
    {
        data.warn(
            report,
            "voice_blip_channel",
            "the sfx channel cannot be chosen any more",
        );
    } else if channel.is_some() || channel_name.is_some() {
        data.info(
            report,
            "voice_blip_channel",
            "always the voice channel now, dropped",
        );
    }

    let mut look = Map::new();
    let mut moved = take_look(data, &BOX_LOOK, &mut look);
    if take_image(story, data, report, "custom_box_texture", &mut look) {
        moved.push("custom_box_texture".to_owned());
    }
    if !moved.is_empty() {
        let message = format!("moved to a style file: {}", moved.join(", "));
        data.info(report, "", message);
    }
    out.insert("box_style".to_owned(), style(story, "dialogue", look));

    builder.place(story, "dialogue", old.id, old.enabled, place);
    builder.add(story, "dialogue", old.id, old.enabled, out);
}

/// Old condition text is Luau and stays as it is; the report says when it may not work.
fn condition_text(
    story: &Story<'_>,
    data: &Fields,
    report: &mut Report,
    key: &str,
    old: &str,
) -> String {
    match old.trim() {
        "" | "true" | "1" => return String::new(),
        "false" | "0" => return "false".to_owned(),
        _ => {}
    }
    if EngineCondition::parse(old).is_err() {
        let message = format!("condition needs checking, kept as it is: {old}");
        data.warn(report, key, message);
        return old.to_owned();
    }
    for name in names_in(old) {
        if !story.variables.values().any(|v| v.name == name) {
            let message = format!("condition uses `{name}`, which no scene sets: {old}");
            data.warn(report, key, message);
        }
    }
    old.to_owned()
}

/// Variable names of a condition the engine can read.
fn names_in(condition: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut quote = None;
    let mut start = None;
    let mut before = ' ';
    for (at, c) in condition.char_indices().chain([(condition.len(), ' ')]) {
        if let Some(open) = quote {
            if c == open {
                quote = None;
            }
        } else if c.is_ascii_alphanumeric() || c == '_' {
            start.get_or_insert(at);
            continue;
        } else if let Some(from) = start.take() {
            let word = &condition[from..at];
            let keyword = ["and", "or", "not", "true", "false", "nil", "has"].contains(&word);
            if !keyword && before != '.' && !word.starts_with(|c: char| c.is_ascii_digit()) {
                found.push(word);
            }
        }
        if quote.is_none() && (c == '"' || c == '\'') {
            quote = Some(c);
        }
        if !c.is_whitespace() {
            before = c;
        }
    }
    found
}

fn choice(
    story: &mut Story<'_>,
    context: &mut Context<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let mut look = Map::new();
    if let Some(layout) = data.take("layout") {
        look.insert("layout".to_owned(), layout);
        data.info(report, "layout", "moved to a style file");
    }
    if let Some(title) = data.text(report, "title") {
        let message = format!("never shown by the old engine, dropped: {title}");
        data.info(report, "title", message);
    }
    let path = data.at("options");
    let list = data.list(report, "options").unwrap_or_default();
    let mut options = Vec::new();
    let mut buttons = Vec::new();
    for (index, value) in list.into_iter().enumerate() {
        let at = format!("{path}[{index}]");
        let Some(mut option) = Fields::of(value, &data.file, at, report) else {
            continue;
        };
        let label = option.text(report, "option_id").unwrap_or_default();
        if label.is_empty() {
            let message = format!(
                "no option_id, the old engine never showed it, dropped: {}",
                show(&option.take("text").unwrap_or(Value::Null))
            );
            option.warn(report, "", message);
            option.finish(report);
            continue;
        }
        let line = option
            .text(report, "text")
            .unwrap_or_else(|| "Choice".to_owned());
        let edge = context.edges.iter_mut().find(|edge| edge.option == label);
        let mut to = edge.map(|edge| {
            edge.used = true;
            if !edge.label.is_empty() && edge.label != line {
                let message = format!(
                    "edge label differs from the option, dropped: {}",
                    edge.label
                );
                report.info(&option.file, &edge.path, message);
            }
            edge.to
        });
        let named = option.take("target_node_id");
        let named = named.as_ref().and_then(node_id);
        match (to, named) {
            (Some(to), Some(named)) if to != named => {
                let message =
                    format!("node {named} differs from the edge to {to}; the edge is used");
                option.warn(report, "target_node_id", message);
            }
            (None, Some(named)) if story.nodes.contains(&named) => {
                let message = "no edge, the old game would have stayed here; target used";
                option.warn(report, "target_node_id", message);
                to = Some(named);
            }
            _ => {}
        }
        if to.is_none() {
            option.warn(report, "", "option leads to no existing node");
        }

        let condition = option.text(report, "condition").unwrap_or_default();
        let mut when = condition_text(story, &option, report, "condition", &condition);
        if !option.boolean(report, "enabled").unwrap_or(true) {
            option.info(
                report,
                "enabled",
                "switched off option became a condition that never holds",
            );
            when = "false".to_owned();
        }
        // The old engine showed such an option, greyed out.
        let if_false = if when.is_empty() { "default" } else { "locked" };

        let name = format!("opt:{}:{}:{label}", context.node, old.id);
        let id = story.id(&name);
        let old_content = option.text(report, "content_id");
        let name = format!("line:{}:{}:{index}", context.node, old.id);
        let content = content_id(story, &option, report, old_content, &name, &line);

        let mut button = Map::new();
        let mut moved = take_look(&mut option, &BUTTON_LOOK, &mut button);
        for key in BUTTON_IMAGES {
            if take_image(story, &mut option, report, key, &mut button) {
                moved.push(key.to_owned());
            }
        }
        if !moved.is_empty() {
            let message = format!("moved to a style file: {}", moved.join(", "));
            option.info(report, "", message);
        }
        buttons.push(Value::Map(button));
        option.finish(report);

        let to = to.map_or(Value::Null, |to| text(story.scene_id(to).to_string()));
        options.push(Value::Map(map([
            ("id", text(id.to_string())),
            ("content_id", content),
            ("text", text(line)),
            ("to", to),
            ("when", text(when)),
            ("label", text(label)),
            ("if_false", text(if_false)),
        ])));
    }
    if buttons.iter().any(|b| *b != Value::Map(Map::new())) {
        look.insert("buttons".to_owned(), Value::List(buttons));
    }
    let out = map([
        ("options", Value::List(options)),
        ("box_style", style(story, "choice", look)),
    ]);
    builder.add(story, "choice", old.id, old.enabled, out);
}

fn variable(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let key = data.text(report, "key").unwrap_or_default();
    let value = data.take("value").unwrap_or_else(|| text(""));
    let operation = data
        .text(report, "operation")
        .unwrap_or_else(|| "set".to_owned());
    let Some(variable) = story.variables.get(&key) else {
        data.warn(report, "key", "variable without a name, component dropped");
        return;
    };
    let op = if operation == "add" { "add" } else { "set" };
    if op != operation {
        let message = format!("unknown operation `{operation}`, the old engine set the value");
        data.warn(report, "operation", message);
    }
    if op == "add" && old_number(&value).is_none() {
        let message = format!("cannot add {}, component dropped", show(&value));
        data.warn(report, "value", message);
        return;
    }
    let raw = match &value {
        Value::Text(raw) => raw.clone(),
        other => show(other),
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "int variables hold small whole numbers"
    )]
    let typed = match (&variable.type_name, old_number(&value)) {
        (VarType::Int, Some(number)) => Value::Int(number as i64),
        (VarType::Float, Some(number)) => Value::Float(number),
        (VarType::Text, _) => Value::Text(raw),
        _ => {
            let message = format!("not a number: {raw}; component dropped");
            data.warn(report, "value", message);
            return;
        }
    };
    if op == "add" && variable.type_name == VarType::Text {
        data.warn(
            report,
            "operation",
            "adding does not work on a string variable any more",
        );
    }
    let entry = map([
        ("var", text(variable.id.to_string())),
        ("op", text(op)),
        ("value", typed),
    ]);
    let out = map([("ops", Value::List(vec![Value::Map(entry)]))]);
    builder.add(story, "set_variables", old.id, old.enabled, out);
}

fn audio(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let bgm = data.text(report, "bgm_track").unwrap_or_default();
    let sfx = data.text(report, "sfx_track").unwrap_or_default();
    let volume = data.float(report, "volume").unwrap_or(1.0).clamp(0.0, 1.0);
    let dsp = data
        .text(report, "dsp_filter")
        .filter(|d| d != "Normal")
        .unwrap_or_default();
    let transition = data.text(report, "bgm_transition");
    let duration = data
        .float(report, "bgm_transition_duration_seconds")
        .filter(|seconds| *seconds > 0.0 && *seconds <= 60.0)
        .unwrap_or(story.music.1);
    let new_transition = match transition.as_deref() {
        None | Some("project_default") => story.music.0,
        Some("instant") => "none",
        Some("fade") => "fade",
        Some("crossfade") => "crossfade",
        Some(other) => {
            let message = format!("unknown transition `{other}`, the old engine switched at once");
            data.warn(report, "bgm_transition", message);
            "none"
        }
    };
    let music = !bgm.is_empty() || !dsp.is_empty() || volume < 1.0;
    if music {
        if bgm.is_empty() {
            data.warn(
                report,
                "bgm_track",
                "volume or filter without a track: check this music",
            );
        }
        let track = story
            .assets
            .reference(report, data, "bgm_track", Some(bgm), "audio");
        let out = map([
            ("track", track),
            ("transition", text(new_transition)),
            ("duration", Value::Float(duration)),
            ("gain", Value::Float(volume)),
            ("dsp_filter", text(dsp)),
        ]);
        builder.add(story, "music", old.id, old.enabled, out);
    }
    if !sfx.is_empty() {
        let track = story
            .assets
            .reference(report, data, "sfx_track", Some(sfx), "audio");
        builder.add(story, "sound", old.id, old.enabled, map([("track", track)]));
    } else if !music {
        data.info(
            report,
            "",
            "audio component without a track or setting, dropped",
        );
    }
}

/// Intensity, duration, frequency, damping and direction of the old shake presets.
fn preset(name: &str) -> (f64, f64, f64, f64, [f64; 2]) {
    match name.to_ascii_lowercase().as_str() {
        "subtle" => (5.0, 0.4, 16.0, 1.0, [0.7, 0.7]),
        "earthquake" => (16.0, 1.2, 11.0, 0.7, [1.0, 0.2]),
        "explosion" => (32.0, 0.7, 30.0, 2.2, [1.0, 1.0]),
        "heartbeat" | "pulse" => (12.0, 1.5, 2.0, 0.5, [0.15, 1.0]),
        _ => (10.0, 0.5, 25.0, 2.0, [1.0, 1.0]),
    }
}

fn camera(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let x = data.float(report, "x").unwrap_or(960.0);
    let y = data.float(report, "y").unwrap_or(540.0);
    let position = vec![Value::Float(x - 960.0), Value::Float(y - 540.0)];
    let mut out = map([("position", Value::List(position))]);
    for key in ["zoom", "rotation", "pan_duration", "zoom_duration"] {
        if let Some(value) = data.number(report, key) {
            out.insert(key.to_owned(), value);
        }
    }
    if let Some(easing) = data.text(report, "easing") {
        let known = [
            "linear",
            "ease_in",
            "ease_out",
            "ease_in_out",
            "smooth_step",
        ];
        if known.contains(&easing.as_str()) {
            out.insert("easing".to_owned(), text(easing));
        } else {
            let message = format!("unknown easing `{easing}`, ease_in_out used");
            data.warn(report, "easing", message);
        }
    }

    let name = data.text(report, "shake_preset").unwrap_or_default();
    let multiplier = data.float(report, "shake_intensity_multiplier");
    let duration_override = data.float(report, "shake_duration_override");
    let intensity = data.float(report, "shake_intensity");
    let duration = data.float(report, "shake_duration");
    let frequency = data.float(report, "shake_frequency");
    let damping = data.float(report, "shake_damping");
    let direction = [
        data.float(report, "shake_dir_x").unwrap_or(1.0),
        data.float(report, "shake_dir_y").unwrap_or(1.0),
    ];
    let named = !name.is_empty() && !name.eq_ignore_ascii_case("none");
    let custom = |damping_default, duration_default| {
        (
            intensity.unwrap_or(0.0),
            duration.unwrap_or(duration_default),
            frequency.unwrap_or(25.0),
            damping.unwrap_or(damping_default),
            direction,
        )
    };
    let mut beats = false;
    let shake = if named && intensity.is_some_and(|i| i > 0.0) {
        Some(custom(1.0, 0.5))
    } else if named {
        let (strength, length, frequency, damping, direction) = preset(&name);
        let multiplier = multiplier.filter(|m| *m > 0.0).unwrap_or(1.0);
        let length = duration_override.filter(|d| *d > 0.0).unwrap_or(length);
        data.info(
            report,
            "shake_preset",
            format!("preset `{name}` written out as numbers"),
        );
        beats = matches!(name.to_ascii_lowercase().as_str(), "heartbeat" | "pulse");
        Some((strength * multiplier, length, frequency, damping, direction))
    } else if intensity.is_some() && duration.is_some() {
        Some(custom(2.0, 0.0))
    } else {
        if intensity.is_some() || duration.is_some() {
            data.info(
                report,
                "shake_intensity",
                "incomplete shake, never played, dropped",
            );
        }
        None
    };
    if let Some((intensity, duration, frequency, damping, direction)) = shake {
        let mut shake = map([
            ("intensity", Value::Float(intensity)),
            ("duration", Value::Float(duration)),
            ("frequency", Value::Float(frequency)),
            ("damping", Value::Float(damping)),
            (
                "direction",
                Value::List(direction.map(Value::Float).to_vec()),
            ),
        ]);
        if beats {
            shake.insert("beats".to_owned(), Value::Bool(true));
        }
        out.insert("shake".to_owned(), Value::Map(shake));
    }
    builder.add(story, "camera", old.id, old.enabled, out);
}

fn color(data: &mut Fields, report: &mut Report, key: &str, default: &str) -> Value {
    let Some(written) = data.text(report, key) else {
        return text(default);
    };
    let valid = written.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    });
    if valid {
        text(written)
    } else {
        data.warn(
            report,
            key,
            format!("not a color, {default} used: {written}"),
        );
        text(default)
    }
}

fn transition(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let kind = data.text(report, "kind");
    let duration = data.float(report, "duration").unwrap_or(1.0);
    let base = color(data, report, "color", "#000000");
    let mapped = match kind.as_deref() {
        None | Some("none") => None,
        Some("crossfade" | "fade") => Some(("dissolve", None, None)),
        Some("dissolve") => Some(("blocks", None, None)),
        Some("fade_black" | "black") => Some(("fade", None, Some(text("#000000")))),
        Some("fade_white" | "white") => Some(("fade", None, Some(text("#ffffff")))),
        Some("fade_color" | "color") => Some(("fade", None, Some(base))),
        Some("wipe_left") => Some(("wipe", Some("left"), None)),
        Some("wipe_right") => Some(("wipe", Some("right"), None)),
        Some("push" | "push_left") => Some(("uncover", Some("left"), None)),
        Some("push_right") => Some(("uncover", Some("right"), None)),
        Some("push_up") => Some(("uncover", Some("up"), None)),
        Some("push_down") => Some(("uncover", Some("down"), None)),
        Some("iris" | "iris_in") => Some(("iris", None, None)),
        Some("iris_out") => Some(("shrink", None, None)),
        Some(other) => {
            let message = format!("unknown kind `{other}`, the old engine showed nothing");
            data.warn(report, "kind", message);
            None
        }
    };
    let mapped = mapped.filter(|_| duration > 0.0);
    let mut out = Map::new();
    let shown = mapped.is_some();
    if let Some((effect, direction, color)) = mapped {
        out.insert("effect".to_owned(), text(effect));
        out.insert("duration".to_owned(), Value::Float(duration.min(60.0)));
        if let Some(direction) = direction {
            out.insert("direction".to_owned(), text(direction));
        }
        if let Some(color) = color {
            out.insert("color".to_owned(), color);
        }
    }

    let flash_on = data.boolean(report, "flash_enabled").unwrap_or(false);
    let flash_duration = data.float(report, "flash_duration");
    let flash_color = color(data, report, "flash_color", "#FFFFFF");
    let flash_intensity = data.float(report, "flash_intensity").unwrap_or(1.0);
    if flash_on || flash_duration.is_some_and(|d| d > 0.0) {
        let flash = map([
            ("color", flash_color),
            (
                "duration",
                Value::Float(flash_duration.unwrap_or(0.5).max(0.0)),
            ),
            ("intensity", Value::Float(flash_intensity.clamp(0.0, 1.0))),
        ]);
        out.insert("flash".to_owned(), Value::Map(flash));
    }
    data.ignore(&["tint_enabled", "vignette_enabled"]);
    let tint_color = color(data, report, "tint_color", "#000000");
    let tint_opacity = data.float(report, "tint_opacity").unwrap_or(0.0);
    if tint_opacity > 0.001 {
        let tint = map([
            ("color", tint_color),
            ("opacity", Value::Float(tint_opacity.min(1.0))),
        ]);
        out.insert("tint".to_owned(), Value::Map(tint));
    }
    let vignette_color = color(data, report, "vignette_color", "#000000");
    let intensity = data.float(report, "vignette_intensity").unwrap_or(0.0);
    let radius = data.float(report, "vignette_radius").unwrap_or(0.75);
    if intensity > 0.0 {
        let vignette = map([
            ("color", vignette_color),
            ("intensity", Value::Float(intensity.min(1.0))),
            ("radius", Value::Float(radius.clamp(0.0, 1.0))),
        ]);
        out.insert("vignette".to_owned(), Value::Map(vignette));
    }
    if out.is_empty() {
        data.info(report, "", "transition without any effect, dropped");
        return;
    }
    if !shown {
        out.insert("duration".to_owned(), Value::Float(0.0));
        data.info(
            report,
            "",
            "screen effects only: kept as a transition of no length",
        );
    }
    builder.add(story, "transition", old.id, old.enabled, out);
}

fn script(
    story: &mut Story<'_>,
    builder: &mut Builder,
    old: &Old<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let path = data.text(report, "path");
    let code = data.text(report, "code").unwrap_or_default();
    let file = story
        .assets
        .reference(report, data, "path", path, "scripts");
    data.warn(
        report,
        "",
        "script kept as it is; it runs as Luau now, which differs from Lua 5.4 in places",
    );
    let out = map([("file", file), ("code", text(code))]);
    builder.add(story, "script", old.id, old.enabled, out);
}

fn condition(
    story: &mut Story<'_>,
    context: &mut Context<'_>,
    data: &mut Fields,
    report: &mut Report,
) {
    let expression = data.text(report, "expression").unwrap_or_default();
    let fail = data
        .take("fail_target_node_id")
        .or_else(|| data.take("failTargetNodeId"));
    let fail = fail
        .as_ref()
        .and_then(old_number)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = n.max(0.0) as u64;
            n
        })
        .filter(|n| story.nodes.contains(n));
    let when = condition_text(story, data, report, "expression", &expression);
    data.warn(
        report,
        "",
        "became conditions on the edges; the old engine never ran this component, so the \
         story may now take another way",
    );
    if context.condition.is_some() {
        data.warn(report, "", "second condition in one scene, not converted");
        return;
    }
    context.condition = Some(Condition {
        when: (!when.is_empty()).then_some(when),
        fail,
        path: data.path.clone(),
    });
}

/// What could not be placed while the components were read.
pub(crate) fn finish(story: &mut Story<'_>, context: &mut Context<'_>, report: &mut Report) {
    if !context.overrides.is_empty() {
        let message = format!(
            "node {} has no dialogue, this was dropped: {}",
            context.node,
            show(&Value::Map(std::mem::take(&mut context.overrides)))
        );
        report.warn(&story.file, "", message);
    }
    let lent = context.characters.iter().any(|c| {
        c.blip
            .iter()
            .enumerate()
            .any(|(i, v)| v.as_ref().is_some_and(|v| !is_default_blip(i, v)))
    });
    if lent && !context.voice_used {
        let message = format!(
            "node {}: a character voice that no line used was dropped",
            context.node
        );
        report.warn(&story.file, "", message);
    }
}

//! Old save slots (format 1 to 4, `engine/src/state/game_state.cpp`).

use std::collections::BTreeMap;

use rowl_schema::{
    HistoryEntry, Playing, Position, ProjectFile, ProjectSet, Save, SaveLabel, Scene, Value,
    Variable,
};
use rowl_util::Id;

use crate::assets::{asset_name, safe_path};
use crate::error::ConvertError;
use crate::fields::{Fields, show};
use crate::project::parse;
use crate::report::{Report, ReportLine};
use crate::story::node_id;

const FILE: &str = "save";

fn line_ids(scene: &Scene) -> Vec<Id> {
    let dialogues = scene
        .objects
        .iter()
        .flat_map(|object| &object.components)
        .filter(|c| c.type_name.as_str() == "rowl.dialogue");
    dialogues
        .filter_map(|c| match c.data.get("lines") {
            Some(Value::List(lines)) => Some(lines),
            _ => None,
        })
        .flatten()
        .filter_map(|line| match line {
            Value::Map(line) => match line.get("content_id") {
                Some(Value::Text(id)) => id.parse().ok(),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The converted asset of an old audio path: the music of the project that names it.
fn track(project: &ProjectSet, old: &str) -> Option<String> {
    let wanted = asset_name(old.strip_prefix("Assets/").unwrap_or(old));
    let tracks = project.files().filter_map(|(_, file)| match file {
        ProjectFile::Scene(scene) => Some(scene),
        _ => None,
    });
    tracks
        .flat_map(|scene| &scene.objects)
        .flat_map(|object| &object.components)
        .filter(|c| c.type_name.as_str() == "rowl.music")
        .find_map(|c| match c.data.get("track") {
            Some(Value::Text(track))
                if track == &format!("asset:{wanted}")
                    || track == &format!("asset:audio/{wanted}") =>
            {
                Some(track.clone())
            }
            _ => None,
        })
}

/// `2026-11-29T18:04:11Z` from seconds since 1970 (Howard Hinnant's civil-from-days).
fn utc(seconds: i64) -> String {
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// Converts one old save slot for the converted project of the same game.
///
/// The old slot does not say which game it belongs to; the caller has to know.
pub fn convert_save(
    old: &[u8],
    project: &ProjectSet,
) -> Result<(Save, Vec<ReportLine>), ConvertError> {
    let mut report = Report::default();
    let game = project
        .project()
        .ok_or(ConvertError::Missing("project.rowl.json"))?;
    let Value::Map(map) = parse(FILE, old)? else {
        return Err(ConvertError::invalid(FILE, "not a JSON object"));
    };
    let mut slot = Fields::new(map, FILE, "");
    let version = slot.float(&mut report, "version").unwrap_or(1.0);
    if version > 4.0 {
        let reason = format!("save format {version} is newer than 4");
        return Err(ConvertError::invalid(FILE, reason));
    }
    let node = slot
        .take("active_node_id")
        .as_ref()
        .and_then(node_id)
        .ok_or_else(|| ConvertError::invalid(FILE, "no active node"))?;
    let scene_id = Id::v5(game.id, &format!("node:{node}"));
    let scene = project.scene(scene_id);
    if scene.is_none() {
        let message = format!("node {node} is not in the story; loading will fall back");
        slot.warn(&mut report, "active_node_id", message);
    }

    let declared: Vec<&Variable> = project
        .files()
        .filter_map(|(_, file)| match file {
            ProjectFile::Variables(file) => Some(&file.variables),
            _ => None,
        })
        .flatten()
        .collect();
    let mut variables = BTreeMap::new();
    let path = slot.at("variables");
    if let Some(value) = slot.take("variables")
        && let Some(old) = Fields::of(value, FILE, path, &mut report)
    {
        variables_of(old, &declared, &mut variables, &mut report);
    }

    let mut history = Vec::new();
    let mut trail = Vec::new();
    let entries = slot
        .list(&mut report, "dialogue_history")
        .unwrap_or_default();
    for (index, value) in entries.into_iter().enumerate() {
        let path = format!("dialogue_history[{index}]");
        let Some(mut entry) = Fields::of(value, FILE, path, &mut report) else {
            continue;
        };
        let node = entry.take("node_id").as_ref().and_then(node_id);
        let content = entry.text(&mut report, "content_id").unwrap_or_default();
        entry.ignore(&["speaker", "dialogue", "read"]);
        let found = node.map(|n| Id::v5(game.id, &format!("node:{n}")));
        let found = found.and_then(|id| project.scene(id));
        let line = content
            .parse()
            .ok()
            .or_else(|| found.and_then(|scene| line_ids(scene).first().copied()));
        match (found, line) {
            (Some(scene), Some(line)) => {
                if trail.last() != Some(&scene.id) {
                    trail.push(scene.id);
                }
                history.push(HistoryEntry {
                    scene: scene.id,
                    line,
                    extra: BTreeMap::new(),
                });
            }
            _ => entry.warn(
                &mut report,
                "",
                "its scene or line no longer exists, dropped",
            ),
        }
        entry.finish(&mut report);
    }

    let mut audio = BTreeMap::new();
    let music = slot.text(&mut report, "active_bgm").unwrap_or_default();
    let playing = slot.boolean(&mut report, "bgm_playing");
    if !music.is_empty() && playing.unwrap_or(true) {
        let asset = track(project, &music).or_else(|| {
            let message = format!("no scene plays this music, path guessed: {music}");
            slot.warn(&mut report, "active_bgm", message);
            safe_path(&music).then(|| format!("asset:{}", asset_name(&music)))
        });
        if let Some(asset) = asset {
            audio.insert(
                "music".to_owned(),
                Playing {
                    asset,
                    position_s: 0.0,
                    gain: 1.0,
                    looped: true,
                    filter: String::new(),
                    extra: BTreeMap::new(),
                },
            );
        }
    }
    for key in ["master_volume", "sfx_volume", "voice_volume", "bgm_volume"] {
        if let Some(value) = slot.take(key) {
            let message = format!(
                "volumes belong to the player profile now, not converted: {}",
                show(&value)
            );
            slot.warn(&mut report, key, message);
        }
    }
    if slot.take("history").is_some() {
        slot.warn(
            &mut report,
            "history",
            "the steps for going back are not converted",
        );
    }
    if let Some(filter) = slot.text(&mut report, "dsp_filter")
        && filter != "Normal"
    {
        let message = format!("sound filter is not part of a save, dropped: {filter}");
        slot.warn(&mut report, "dsp_filter", message);
    }
    if slot
        .text(&mut report, "thumbnail_png_base64")
        .is_some_and(|png| !png.is_empty())
    {
        slot.warn(
            &mut report,
            "thumbnail_png_base64",
            "thumbnail is not converted",
        );
    }

    let chapter = scene.map(|scene| scene.chapter);
    let label = SaveLabel {
        chapter: slot
            .text(&mut report, "chapter_title")
            .filter(|title| !title.is_empty())
            .or_else(|| {
                chapter
                    .and_then(|id| project.chapter(id))
                    .map(|c| c.title.clone())
            })
            .unwrap_or_default(),
        scene: scene.map(|scene| scene.title.clone()).unwrap_or_default(),
        line: slot.text(&mut report, "summary").unwrap_or_default(),
        extra: BTreeMap::new(),
    };
    let playtime = slot.float(&mut report, "playtime_seconds").unwrap_or(0.0);
    let timestamp = slot.float(&mut report, "timestamp");
    let saved_at = slot
        .text(&mut report, "saved_at")
        .filter(|at| !at.is_empty())
        .unwrap_or_else(|| {
            if timestamp.is_none() {
                slot.warn(&mut report, "saved_at", "no time of saving, 1970 used");
            }
            #[allow(clippy::cast_possible_truncation, reason = "seconds since 1970")]
            let seconds = timestamp.unwrap_or(0.0).clamp(0.0, 1e12) as i64;
            utc(seconds)
        });
    slot.ignore(&[
        "step_id",
        "typewriter_index",
        "active_background",
        "graph_id",
        "history_format",
        "chapter_id",
        "thumbnail_width",
        "thumbnail_height",
    ]);
    slot.finish(&mut report);

    // Equal old bytes give equal ids, so converting a slot twice does not make two saves.
    let id = |name: &str| Id::v5(game.id, name);
    let save = Save {
        save_id: id(&format!("save:{}", String::from_utf8_lossy(old))),
        device_id: id("device:converted"),
        game_id: game.id,
        game_version: game.version.clone(),
        saved_at,
        playtime_s: playtime.max(0.0),
        label,
        mods: Vec::new(),
        position: Position {
            chapter,
            scene: scene_id,
            line: scene.and_then(|scene| line_ids(scene).first().copied()),
            line_index: 0,
            extra: BTreeMap::new(),
        },
        variables,
        state: BTreeMap::new(),
        audio,
        trail,
        history,
        rollback: Vec::new(),
        modified: false,
        signature: None,
        extra: BTreeMap::new(),
    };
    Ok((save, report.0))
}

/// Old values are all text, by name; new ones are typed, by id.
fn variables_of(
    mut old: Fields,
    declared: &[&Variable],
    out: &mut BTreeMap<Id, Value>,
    report: &mut Report,
) {
    for variable in declared {
        let Some(value) = old.take(&variable.name) else {
            continue;
        };
        match variable.type_name.convert(&value) {
            Some(value) => {
                out.insert(variable.id, value);
            }
            None => {
                let message = format!(
                    "does not fit {}, dropped: {}",
                    variable.type_name,
                    show(&value)
                );
                old.warn(report, &variable.name, message);
            }
        }
    }
    old.finish(report);
}

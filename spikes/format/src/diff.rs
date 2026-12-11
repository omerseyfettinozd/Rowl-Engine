//! Git-diff locality (text formats only) and hand-edit robustness probes.

use crate::codec::{decode, encode, Format};
use crate::model::{ChoiceOption, ComponentData, DialogueLine, Scene};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct GitDiffEntry {
    pub format: String,
    pub one_line_changed: usize,
    pub add_option_changed: usize,
    pub add_field_changed: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HandCase {
    pub case: String,
    pub parsed_ok: bool,
    pub error_has_line_col: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HandEditEntry {
    pub format: String,
    pub comment_supported: bool,
    pub cases: Vec<HandCase>,
}

fn text_of(fmt: Format, scene: &Scene) -> Result<String, String> {
    let bytes = encode(fmt, scene)?;
    String::from_utf8(bytes).map_err(|e| format!("utf8 çevirimi: {e}"))
}

/// Lines that differ between a and b, via a line-level LCS length:
/// deletions + insertions = len(a) + len(b) - 2 * lcs.
fn changed_lines(a: &str, b: &str) -> usize {
    let a_lines: Vec<&str> = a.lines().collect();
    let b_lines: Vec<&str> = b.lines().collect();
    let mut prev = vec![0u32; b_lines.len() + 1];
    let mut curr = vec![0u32; b_lines.len() + 1];
    for i in 0..a_lines.len() {
        for j in 0..b_lines.len() {
            curr[j + 1] = if a_lines[i] == b_lines[j] {
                prev[j] + 1
            } else {
                prev[j + 1].max(curr[j])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let lcs = prev[b_lines.len()] as usize;
    a_lines.len() + b_lines.len() - 2 * lcs
}

fn find_lines_mut(scene: &mut Scene) -> Option<&mut Vec<DialogueLine>> {
    scene
        .objects
        .iter_mut()
        .find_map(|o| o.components.iter_mut().find_map(|c| c.data.lines.as_mut()))
}

fn find_options_mut(scene: &mut Scene) -> Option<&mut Vec<ChoiceOption>> {
    scene
        .objects
        .iter_mut()
        .find_map(|o| o.components.iter_mut().find_map(|c| c.data.options.as_mut()))
}

fn find_sprite_mut(scene: &mut Scene) -> Option<&mut ComponentData> {
    scene.objects.iter_mut().find_map(|o| {
        o.components
            .iter_mut()
            .find_map(|c| if c.data.image.is_some() { Some(&mut c.data) } else { None })
    })
}

fn mutate_one_line(base: &Scene) -> Option<Scene> {
    let mut scene = base.clone();
    let lines = find_lines_mut(&mut scene)?;
    let first = lines.first_mut()?;
    first.text.push_str(" (düzeltildi)");
    Some(scene)
}

fn mutate_add_option(base: &Scene) -> Option<Scene> {
    let mut scene = base.clone();
    let options = find_options_mut(&mut scene)?;
    options.push(ChoiceOption {
        id: "0193a4c2-7b1e-7f00-8000-0000000000aa".to_string(),
        content_id: "0193a4c2-7b1e-7f00-8000-0000000000ab".to_string(),
        text: "Yeni yol: çayıra doğru yürümek".to_string(),
        to: base.id.clone(),
        when: Some("gold >= 25".to_string()),
        label: "yeni_yol".to_string(),
        if_false: Some("locked".to_string()),
        locked_hint: Some("25 altın gerekir".to_string()),
        always: false,
    });
    Some(scene)
}

fn mutate_add_field(base: &Scene) -> Option<Scene> {
    let mut scene = base.clone();
    let data = find_sprite_mut(&mut scene)?;
    data.tint = Some("#7a5a3a".to_string());
    Some(scene)
}

pub fn git_diff(scenes: &[Scene]) -> Vec<GitDiffEntry> {
    let base = &scenes[0];
    let mut entries = Vec::new();
    let mutated_line = mutate_one_line(base);
    let mutated_option = mutate_add_option(base);
    let mutated_field = mutate_add_field(base);
    for fmt in [Format::Json, Format::Ron, Format::Toml] {
        let mut entry = GitDiffEntry {
            format: fmt.name().to_string(),
            one_line_changed: 0,
            add_option_changed: 0,
            add_field_changed: 0,
            error: None,
        };
        let compute = |from: &Scene, to: &Scene| -> Result<usize, String> {
            Ok(changed_lines(&text_of(fmt, from)?, &text_of(fmt, to)?))
        };
        match (
            mutated_line.as_ref(),
            mutated_option.as_ref(),
            mutated_field.as_ref(),
        ) {
            (Some(m1), Some(m2), Some(m3)) => {
                match (compute(base, m1), compute(base, m2), compute(base, m3)) {
                    (Ok(c1), Ok(c2), Ok(c3)) => {
                        entry.one_line_changed = c1;
                        entry.add_option_changed = c2;
                        entry.add_field_changed = c3;
                    }
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                        entry.error = Some(e);
                    }
                }
            }
            _ => {
                entry.error = Some("mutasyon bir bileşene uygulanamadı".to_string());
            }
        }
        entries.push(entry);
    }
    entries
}

fn inject_trailing_comma(fmt: Format, text: &str) -> String {
    match fmt {
        Format::Toml => format!("{text},"),
        _ => {
            let mut s = text.trim_end().to_string();
            if s.ends_with('}') {
                s.pop();
                s.push_str(",}");
            }
            s
        }
    }
}

fn inject_comment(fmt: Format, text: &str) -> String {
    match fmt {
        Format::Toml => format!("# elle düzenleme yorumu\n{text}"),
        _ => format!("// elle düzenleme yorumu\n{text}"),
    }
}

fn inject_bad_quote(text: &str) -> String {
    let mut s = text.to_string();
    if let Some(pos) = s.find('"') {
        s.remove(pos);
    }
    s
}

fn has_line_col(msg: &str) -> bool {
    let l = msg.to_lowercase();
    let word_ok = l.contains("line") || l.contains("satir") || l.contains("satır");
    let digit_ok = l.chars().any(|c| c.is_ascii_digit());
    if word_ok && digit_ok {
        return true;
    }
    // Span rendered as "line:col" without the word "line", e.g. 12:4.
    let chars: Vec<char> = l.chars().collect();
    chars.windows(3).any(|w| w[0].is_ascii_digit() && w[1] == ':' && w[2].is_ascii_digit())
}

pub fn hand_edit(scenes: &[Scene]) -> Vec<HandEditEntry> {
    let base = &scenes[0];
    let mut entries = Vec::new();
    for fmt in [Format::Json, Format::Ron, Format::Toml] {
        let base_text = match text_of(fmt, base) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let probes: Vec<(&str, String)> = vec![
            ("trailing_comma", inject_trailing_comma(fmt, &base_text)),
            ("comment", inject_comment(fmt, &base_text)),
            ("bad_quote", inject_bad_quote(&base_text)),
        ];
        let mut cases = Vec::new();
        for (name, mutated) in probes {
            match decode::<Scene>(fmt, mutated.as_bytes()) {
                Ok(_) => cases.push(HandCase {
                    case: name.to_string(),
                    parsed_ok: true,
                    error_has_line_col: false,
                    error: None,
                }),
                Err(e) => cases.push(HandCase {
                    case: name.to_string(),
                    parsed_ok: false,
                    error_has_line_col: has_line_col(&e),
                    error: Some(e),
                }),
            }
        }
        let comment_supported = cases
            .iter()
            .find(|c| c.case == "comment")
            .map(|c| c.parsed_ok)
            .unwrap_or(false);
        entries.push(HandEditEntry {
            format: fmt.name().to_string(),
            comment_supported,
            cases,
        });
    }
    entries
}

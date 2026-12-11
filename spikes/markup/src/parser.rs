//! Rich Text Markup Parser — Rust port with exact C++ behavioral parity.
//! See docs/RICH_TEXT_MARKUP_CONTRACT.md and engine/include/rowl/text/markup_parser.hpp.

use std::fmt::Write;

/// Maximum markup input size in bytes (256 KiB).
pub const MAX_MARKUP_BYTES: usize = 256 * 1024;
/// Maximum stored diagnostics (warnings).
pub const MAX_STORED_DIAGNOSTICS: usize = 128;

/// Font size range [1, 512].
const MIN_FONT_SIZE: f32 = 1.0;
const MAX_FONT_SIZE: f32 = 512.0;

/// Speed multiplier range (0, 100].
const MIN_SPEED_MULTIPLIER: f32 = 0.0001;
const MAX_SPEED_MULTIPLIER: f32 = 100.0;

/// Pause range [0, 60] seconds.
const MIN_PAUSE_SECONDS: f32 = 0.0;
const MAX_PAUSE_SECONDS: f32 = 60.0;

/// Effect parameter range [0, 100].
const MIN_EFFECT_PARAM: f32 = 0.0;
const MAX_EFFECT_PARAM: f32 = 100.0;

/// Unicode replacement character.
const REPLACEMENT_CHAR: u32 = 0xFFFD;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Default for Rgba {
    fn default() -> Self {
        Self { r: 255, g: 255, b: 255, a: 255 }
    }
}

#[derive(Debug, Clone)]
pub struct MarkupChar {
    pub text: String,
    pub line_break: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub has_color: bool,
    pub color: Rgba,
    pub has_size: bool,
    pub size: f32,
    pub speed: f32,
    pub pause_before: f32,
    pub shake: bool,
    pub shake_intensity: f32,
    pub wave: bool,
    pub wave_speed: f32,
    pub wave_amplitude: f32,
}

impl Default for MarkupChar {
    fn default() -> Self {
        Self {
            text: String::new(),
            line_break: false,
            bold: false,
            italic: false,
            underline: false,
            has_color: false,
            color: Rgba::default(),
            has_size: false,
            size: 0.0,
            speed: 1.0,
            pause_before: 0.0,
            shake: false,
            shake_intensity: 0.0,
            wave: false,
            wave_speed: 0.0,
            wave_amplitude: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MarkupDiagnostic {
    pub message: String,
    pub source_offset: u32,
    pub source_length: u32,
}

#[derive(Debug, Clone, Default)]
pub struct MarkupDocument {
    pub plain_text: String,
    pub chars: Vec<MarkupChar>,
    pub diagnostics: Vec<MarkupDiagnostic>,
    pub trailing_pause: f64,
    pub omitted_diagnostics: usize,
}

/// Parse markup from raw bytes (may contain invalid UTF-8).
pub fn parse_markup(markup: &[u8]) -> MarkupDocument {
    if markup.len() > MAX_MARKUP_BYTES {
        let mut doc = MarkupDocument::default();
        doc.plain_text = String::from_utf8_lossy(markup).into_owned();
        let diag = MarkupDiagnostic {
            message: "input exceeds 256 KiB limit; kept as plain text".to_string(),
            source_offset: 0,
            source_length: markup.len().min(u32::MAX as usize) as u32,
        };
        doc.diagnostics.push(diag);
        doc.chars.reserve(markup.len());
        for &b in markup {
            let mut ch = MarkupChar::default();
            ch.text = String::from_utf8_lossy(&[b]).into_owned();
            doc.chars.push(ch);
        }
        return doc;
    }


    let parser = MarkupParser::new(markup);
    parser.run()
}

/// Strip markup, returning only plain text.
pub fn strip_markup(markup: &[u8]) -> String {
    parse_markup(markup).plain_text
}

/// Serialize document to JSON (byte-for-byte compatible with C++ output).
pub fn markup_document_to_json(doc: &MarkupDocument) -> String {
    let mut out = String::new();
    out.reserve(doc.plain_text.len() + doc.chars.len() * 96 + 256);

    out.push_str("{\"plain_text\":\"");
    append_json_escaped(&mut out, &doc.plain_text);
    out.push_str("\",\"char_count\":");
    write!(&mut out, "{}", doc.chars.len()).unwrap();
    out.push_str(",\"chars\":[");
    for (i, ch) in doc.chars.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"text\":\"");
        append_json_escaped(&mut out, &ch.text);
        out.push_str("\",\"line_break\":");
        out.push_str(if ch.line_break { "true" } else { "false" });
        out.push_str(",\"bold\":");
        out.push_str(if ch.bold { "true" } else { "false" });
        out.push_str(",\"italic\":");
        out.push_str(if ch.italic { "true" } else { "false" });
        out.push_str(",\"underline\":");
        out.push_str(if ch.underline { "true" } else { "false" });
        out.push_str(",\"color\":");
        if ch.has_color {
            out.push('"');
            out.push_str(&color_to_hex(&ch.color));
            out.push('"');
        } else {
            out.push_str("null");
        }
        out.push_str(",\"size\":");
        if ch.has_size {
            append_json_number(&mut out, ch.size as f64);
        } else {
            out.push_str("null");
        }
        out.push_str(",\"speed\":");
        append_json_number(&mut out, ch.speed as f64);
        out.push_str(",\"pause_before\":");
        append_json_number(&mut out, ch.pause_before as f64);
        out.push_str(",\"shake\":");
        out.push_str(if ch.shake { "true" } else { "false" });
        out.push_str(",\"shake_intensity\":");
        if ch.shake {
            append_json_number(&mut out, ch.shake_intensity as f64);
        } else {
            out.push_str("null");
        }
        out.push_str(",\"wave\":");
        out.push_str(if ch.wave { "true" } else { "false" });
        out.push_str(",\"wave_speed\":");
        if ch.wave {
            append_json_number(&mut out, ch.wave_speed as f64);
        } else {
            out.push_str("null");
        }
        out.push_str(",\"wave_amplitude\":");
        if ch.wave {
            append_json_number(&mut out, ch.wave_amplitude as f64);
        } else {
            out.push_str("null");
        }
        out.push('}');
    }
    out.push_str("],\"diagnostics\":[");
    for (i, diag) in doc.diagnostics.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"message\":\"");
        append_json_escaped(&mut out, &diag.message);
        out.push_str("\",\"offset\":");
        write!(&mut out, "{}", diag.source_offset).unwrap();
        out.push_str(",\"length\":");
        write!(&mut out, "{}", diag.source_length).unwrap();
        out.push('}');
    }
    out.push_str("],\"trailing_pause\":");
    append_json_number(&mut out, doc.trailing_pause);
    out.push_str(",\"omitted_diagnostics\":");
    write!(&mut out, "{}", doc.omitted_diagnostics).unwrap();
    out.push('}');
    out
}

/// Convert RGBA to "#RRGGBB" hex string.
pub fn color_to_hex(c: &Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// Try parse named color (case-insensitive). Returns None if unknown.
pub fn try_parse_named_color(name: &str) -> Option<Rgba> {
    let lowered = name.trim().to_ascii_lowercase();
    if lowered.is_empty() || lowered.len() > 32 {
        return None;
    }
    for entry in NAMED_COLORS {
        if lowered == entry.name {
            return Some(Rgba { r: entry.r, g: entry.g, b: entry.b, a: 255 });
        }
    }
    None
}

/// Try parse hex color (#RGB or #RRGGBB). Returns None if invalid.
/// Alpha is always 255. #RGBA/#RRGGBBAA are rejected.
pub fn try_parse_hex_color(value: &str) -> Option<Rgba> {
    let text = value.trim();
    if text.is_empty() || !text.starts_with('#') {
        return None;
    }
    let digits = &text[1..];
    if digits.len() != 3 && digits.len() != 6 {
        return None;
    }
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let expand = |c: char| -> u8 {
        let nibble = c.to_digit(16).unwrap() as u8;
        nibble * 17
    };
    let byte_at = |hi: char, lo: char| -> u8 {
        let hi_val = hi.to_digit(16).unwrap() as u8;
        let lo_val = lo.to_digit(16).unwrap() as u8;
        (hi_val << 4) | lo_val
    };
    let (r, g, b) = if digits.len() == 3 {
        (expand(digits.chars().nth(0).unwrap()),
         expand(digits.chars().nth(1).unwrap()),
         expand(digits.chars().nth(2).unwrap()))
    } else {
        let chars: Vec<char> = digits.chars().collect();
        (byte_at(chars[0], chars[1]),
         byte_at(chars[2], chars[3]),
         byte_at(chars[4], chars[5]))
    };
    Some(Rgba { r, g, b, a: 255 })
}

// ============================================================================
// Internal parser implementation
// ============================================================================

struct NamedColorEntry {
    name: &'static str,
    r: u8,
    g: u8,
    b: u8,
}

const NAMED_COLORS: &[NamedColorEntry] = &[
    NamedColorEntry { name: "black", r: 0x00, g: 0x00, b: 0x00 },
    NamedColorEntry { name: "white", r: 0xFF, g: 0xFF, b: 0xFF },
    NamedColorEntry { name: "red", r: 0xFF, g: 0x00, b: 0x00 },
    NamedColorEntry { name: "green", r: 0x00, g: 0xFF, b: 0x00 },
    NamedColorEntry { name: "blue", r: 0x00, g: 0x00, b: 0xFF },
    NamedColorEntry { name: "yellow", r: 0xFF, g: 0xFF, b: 0x00 },
    NamedColorEntry { name: "cyan", r: 0x00, g: 0xFF, b: 0xFF },
    NamedColorEntry { name: "aqua", r: 0x00, g: 0xFF, b: 0xFF },
    NamedColorEntry { name: "magenta", r: 0xFF, g: 0x00, b: 0xFF },
    NamedColorEntry { name: "fuchsia", r: 0xFF, g: 0x00, b: 0xFF },
    NamedColorEntry { name: "gray", r: 0x80, g: 0x80, b: 0x80 },
    NamedColorEntry { name: "grey", r: 0x80, g: 0x80, b: 0x80 },
    NamedColorEntry { name: "orange", r: 0xFF, g: 0xA5, b: 0x00 },
    NamedColorEntry { name: "purple", r: 0x80, g: 0x00, b: 0x80 },
    NamedColorEntry { name: "pink", r: 0xFF, g: 0xC0, b: 0xCB },
    NamedColorEntry { name: "brown", r: 0xA5, g: 0x2A, b: 0x2A },
    NamedColorEntry { name: "lime", r: 0x00, g: 0xFF, b: 0x00 },
    NamedColorEntry { name: "navy", r: 0x00, g: 0x00, b: 0x80 },
    NamedColorEntry { name: "teal", r: 0x00, g: 0x80, b: 0x80 },
    NamedColorEntry { name: "olive", r: 0x80, g: 0x80, b: 0x00 },
];

struct OpenFrame {
    kind: String,
    offset: usize,
    length: usize,
}

struct ColorFrame { color: Rgba }
struct SizeFrame { size: f32 }
struct SpeedFrame { value: f32 }
struct ShakeFrame { intensity: f32 }
struct WaveFrame { speed: f32, amplitude: f32 }

struct Utf8Decode {
    bytes: String,
    length: usize,
    valid: bool,
    warn_message: Option<&'static str>,
    warn_length: usize,
}

struct MarkupParser<'a> {
    source_bytes: &'a [u8],
    document: MarkupDocument,
    pending_pause: f64,
    bold_depth: i32,
    italic_depth: i32,
    underline_depth: i32,
    color_stack: Vec<ColorFrame>,
    size_stack: Vec<SizeFrame>,
    speed_stack: Vec<SpeedFrame>,
    shake_stack: Vec<ShakeFrame>,
    wave_stack: Vec<WaveFrame>,
    opens: Vec<OpenFrame>,
}

impl<'a> MarkupParser<'a> {
    fn new(source: &'a [u8]) -> Self {
        Self {
            source_bytes: source,
            document: MarkupDocument::default(),
            pending_pause: 0.0,
            bold_depth: 0,
            italic_depth: 0,
            underline_depth: 0,
            color_stack: Vec::new(),
            size_stack: Vec::new(),
            speed_stack: Vec::new(),
            shake_stack: Vec::new(),
            wave_stack: Vec::new(),
            opens: Vec::new(),
        }
    }

    fn run(mut self) -> MarkupDocument {
        let mut i = 0;
        let n = self.source_bytes.len();
        while i < n {
            if self.source_bytes[i] != b'<' {
                self.consume_text_run(&mut i);
                continue;
            }
            self.consume_tag(&mut i);
        }
        self.flush_pending_pause_to_trailing();
        self.report_unclosed();
        self.document
    }

    // Diagnostics
    fn warn(&mut self, message: String, offset: usize, length: usize) {
        if self.document.diagnostics.len() >= MAX_STORED_DIAGNOSTICS {
            self.document.omitted_diagnostics += 1;
            return;
        }
        self.document.diagnostics.push(MarkupDiagnostic {
            message,
            source_offset: offset.min(u32::MAX as usize) as u32,
            source_length: length.min(u32::MAX as usize) as u32,
        });
    }

    // Current style snapshot
    fn current_style(&self, ch: &mut MarkupChar) {
        ch.bold = self.bold_depth > 0;
        ch.italic = self.italic_depth > 0;
        ch.underline = self.underline_depth > 0;
        if let Some(frame) = self.color_stack.last() {
            ch.has_color = true;
            ch.color = frame.color;
        }
        if let Some(frame) = self.size_stack.last() {
            ch.has_size = true;
            ch.size = frame.size;
        }
        ch.speed = self.speed_stack.last().map(|f| f.value).unwrap_or(1.0);
        if let Some(frame) = self.shake_stack.last() {
            ch.shake = true;
            ch.shake_intensity = frame.intensity;
        }
        if let Some(frame) = self.wave_stack.last() {
            ch.wave = true;
            ch.wave_speed = frame.speed;
            ch.wave_amplitude = frame.amplitude;
        }
    }

    fn emit_char(&mut self, bytes: String, line_break: bool) {
        let mut ch = MarkupChar::default();
        ch.text = bytes;
        ch.line_break = line_break;
        self.current_style(&mut ch);
        ch.pause_before = self.pending_pause as f32;
        self.pending_pause = 0.0;
        self.document.plain_text.push_str(&ch.text);
        self.document.chars.push(ch);
    }

    fn flush_pending_pause_to_trailing(&mut self) {
        if self.pending_pause > 0.0 {
            self.document.trailing_pause += self.pending_pause;
            self.pending_pause = 0.0;
        }
    }

    // Text consumption
    fn consume_text_run(&mut self, i: &mut usize) {
        let n = self.source_bytes.len();
        while *i < n && self.source_bytes[*i] != b'<' {
            let c = self.source_bytes[*i];
            // Escape sequence: \< -> literal '<'
            if c == b'\\' && *i + 1 < n && self.source_bytes[*i + 1] == b'<' {
                self.emit_char("<".to_string(), false);
                *i += 2;
                continue;
            }
            // CR / CRLF / LF -> single '\n'
            if c == b'\r' {
                if *i + 1 < n && self.source_bytes[*i + 1] == b'\n' {
                    *i += 2;
                } else {
                    *i += 1;
                }
                self.emit_char("\n".to_string(), true);
                continue;
            }
            if c == b'\n' {
                *i += 1;
                self.emit_char("\n".to_string(), true);
                continue;
            }
            // ASCII
            if c < 0x80 {
                self.emit_char(String::from_utf8_lossy(&[c]).into_owned(), false);
                *i += 1;
                continue;
            }
            // UTF-8 sequence
            self.consume_utf8_sequence(i);
        }
    }

    fn decode_utf8_at(src: &[u8], pos: usize) -> Utf8Decode {
        let n = src.len();
        let lead = src[pos];
        let (want, min, mut value) = if (lead & 0xE0) == 0xC0 {
            (2, 0x80, (lead & 0x1F) as u32)
        } else if (lead & 0xF0) == 0xE0 {
            (3, 0x800, (lead & 0x0F) as u32)
        } else if (lead & 0xF8) == 0xF0 {
            (4, 0x10000, (lead & 0x07) as u32)
        } else {
            // Continuation byte or overlong lead
            let mut out = Utf8Decode {
                bytes: String::new(),
                length: 1,
                valid: false,
                warn_message: Some("invalid UTF-8 sequence replaced with U+FFFD"),
                warn_length: 1,
            };
            append_code_point_utf8(&mut out.bytes, REPLACEMENT_CHAR);
            return out;
        };

        if pos + want > n {
            let mut out = Utf8Decode {
                bytes: String::new(),
                length: n - pos,
                valid: false,
                warn_message: Some("truncated UTF-8 sequence replaced with U+FFFD"),
                warn_length: n - pos,
            };
            append_code_point_utf8(&mut out.bytes, REPLACEMENT_CHAR);
            return out;
        }

        for k in 1..want {
            let cont = src[pos + k];
            if (cont & 0xC0) != 0x80 {
                let mut out = Utf8Decode {
                    bytes: String::new(),
                    length: k,
                    valid: false,
                    warn_message: Some("invalid UTF-8 sequence replaced with U+FFFD"),
                    warn_length: k,
                };
                append_code_point_utf8(&mut out.bytes, REPLACEMENT_CHAR);
                return out;
            }
            value = (value << 6) | (cont & 0x3F) as u32;
        }

        if value < min || value > 0x10FFFF || (value >= 0xD800 && value <= 0xDFFF) {
            let mut out = Utf8Decode {
                bytes: String::new(),
                length: want,
                valid: false,
                warn_message: Some("invalid UTF-8 sequence replaced with U+FFFD"),
                warn_length: want,
            };
            append_code_point_utf8(&mut out.bytes, REPLACEMENT_CHAR);
            return out;
        }

        let bytes = String::from_utf8_lossy(&src[pos..pos + want]).into_owned();
        Utf8Decode {
            bytes,
            length: want,
            valid: true,
            warn_message: None,
            warn_length: 0,
        }
    }

    fn consume_utf8_sequence(&mut self, i: &mut usize) {
        let decoded = Self::decode_utf8_at(self.source_bytes, *i);
        if !decoded.valid {
            if let Some(msg) = decoded.warn_message {
                self.warn(msg.to_string(), *i, decoded.warn_length);
            }
        }
        self.emit_char(decoded.bytes, false);
        *i += decoded.length;
    }

    // Tag consumption
    fn consume_tag(&mut self, i: &mut usize) {
        let n = self.source_bytes.len();
        // Look at character after '<'
        if *i + 1 < n {
            let next = self.source_bytes[*i + 1];
            // Not a tag start: letter, '/', or '>'
            if next != b'/' && next != b'>' && !is_ascii_alpha(next) {
                self.emit_char("<".to_string(), false);
                *i += 1;
                return;
            }
        } else {
            // Lone '<' at end
            self.emit_char("<".to_string(), false);
            *i += 1;
            return;
        }

        // Find closing '>'
        let mut close = None;
        for k in (*i + 1)..n {
            if self.source_bytes[k] == b'>' {
                close = Some(k);
                break;
            }
            if self.source_bytes[k] == b'<' {
                break; // Unterminated
            }
        }

        let close = match close {
            Some(c) => c,
            None => {
                self.warn(
                    "unterminated tag; '<' kept as literal text".to_string(),
                    *i,
                    n - *i,
                );
                self.emit_char("<".to_string(), false);
                *i += 1;
                return;
            }
        };

        let tag_offset = *i;
        let tag_length = close - *i + 1;
        let inner_bytes = &self.source_bytes[tag_offset + 1..close];
        let inner = String::from_utf8_lossy(inner_bytes).into_owned();
        *i = close + 1;

        let trimmed_inner = trim_view(&inner);
        if !self.apply_tag(&trimmed_inner, tag_offset, tag_length) {
            // Failed: emit raw tag bytes as literal text
            self.emit_literal_text(&self.source_bytes[tag_offset..close + 1], tag_offset);
        }
    }

    fn apply_tag(&mut self, inner: &str, offset: usize, length: usize) -> bool {
        if inner.is_empty() {
            self.warn(
                "malformed empty tag <>; kept as literal text".to_string(),
                offset,
                length,
            );
            return false;
        }

        if inner.starts_with('/') {
            return self.apply_closing_tag(&trim_view(&inner[1..]), offset, length);
        }

        // Parse tag name
        let mut name_end = 0;
        while name_end < inner.len() && is_ascii_alpha(inner.as_bytes()[name_end]) {
            name_end += 1;
        }
        if name_end == 0 {
            self.warn(
                "malformed tag; kept as literal text".to_string(),
                offset,
                length,
            );
            return false;
        }

        let name = inner[..name_end].to_ascii_lowercase();
        let mut tail = trim_view(&inner[name_end..]);

        // Self-closing slash only tolerated for <br> and <pause>
        let self_closed = tail.ends_with('/');
        if self_closed && (name == "br" || name == "pause") {
            tail = trim_view(&tail[..tail.len() - 1]);
        }

        match name.as_str() {
            "b" | "i" | "u" => {
                if !tail.is_empty() {
                    self.warn(
                        format!("tag <{}> takes no attributes; kept literal", name),
                        offset,
                        length,
                    );
                    return false;
                }
                self.push_open(name.clone(), offset, length);
                match name.as_str() {
                    "b" => self.bold_depth += 1,
                    "i" => self.italic_depth += 1,
                    "u" => self.underline_depth += 1,
                    _ => unreachable!(),
                }
                true
            }
            "br" => {
                if !tail.is_empty() {
                    self.warn(
                        "tag <br> takes no attributes; kept literal".to_string(),
                        offset,
                        length,
                    );
                    return false;
                }
                self.emit_char("\n".to_string(), true);
                true
            }
            "color" => {
                let mut color = Rgba::default();
                if !self.parse_equals_value(&tail, &mut color, offset, length) {
                    return false;
                }
                self.color_stack.push(ColorFrame { color });
                self.push_open(name, offset, length);
                true
            }
            "size" => {
                let mut size = 0.0f32;
                if !self.parse_equals_float(&tail, &mut size, offset, length, "size") {
                    return false;
                }
                if !in_range(size, MIN_FONT_SIZE, MAX_FONT_SIZE) {
                    self.warn(
                        "tag <size> value out of range [1, 512]; kept literal".to_string(),
                        offset,
                        length,
                    );
                    return false;
                }
                self.size_stack.push(SizeFrame { size });
                self.push_open(name, offset, length);
                true
            }
            "speed" => {
                let mut speed = 1.0f32;
                if !self.parse_equals_float(&tail, &mut speed, offset, length, "speed") {
                    return false;
                }
                if !(speed.is_finite() && speed > 0.0 && speed <= MAX_SPEED_MULTIPLIER) {
                    self.warn(
                        "tag <speed> value out of range (0, 100]; kept literal".to_string(),
                        offset,
                        length,
                    );
                    return false;
                }
                self.speed_stack.push(SpeedFrame { value: speed });
                self.push_open(name, offset, length);
                true
            }
            "pause" => {
                let mut seconds = 0.0f32;
                if !self.parse_equals_float(&tail, &mut seconds, offset, length, "pause") {
                    return false;
                }
                if !in_range(seconds, MIN_PAUSE_SECONDS, MAX_PAUSE_SECONDS) {
                    self.warn(
                        "tag <pause> value out of range [0, 60]; kept literal".to_string(),
                        offset,
                        length,
                    );
                    return false;
                }
                self.pending_pause += seconds as f64;
                true
            }
            "shake" => {
                let mut intensity = 0.0f32;
                if !self.parse_effect_params(
                    &tail,
                    &mut [("intensity", &mut intensity)],
                    offset,
                    length,
                    "shake",
                ) {
                    return false;
                }
                if !in_range(intensity, MIN_EFFECT_PARAM, MAX_EFFECT_PARAM) {
                    self.warn(
                        "tag <shake> intensity out of range [0, 100]; kept literal".to_string(),
                        offset,
                        length,
                    );
                    return false;
                }
                self.shake_stack.push(ShakeFrame { intensity });
                self.push_open(name, offset, length);
                true
            }
            "wave" => {
                let mut speed = 0.0f32;
                let mut amplitude = 0.0f32;
                if !self.parse_effect_params(
                    &tail,
                    &mut [("speed", &mut speed), ("amplitude", &mut amplitude)],
                    offset,
                    length,
                    "wave",
                ) {
                    return false;
                }
                if !in_range(speed, MIN_EFFECT_PARAM, MAX_EFFECT_PARAM)
                    || !in_range(amplitude, MIN_EFFECT_PARAM, MAX_EFFECT_PARAM)
                {
                    self.warn(
                        "tag <wave> params out of range [0, 100]; kept literal".to_string(),
                        offset,
                        length,
                    );
                    return false;
                }
                self.wave_stack.push(WaveFrame { speed, amplitude });
                self.push_open(name, offset, length);
                true
            }
            _ => {
                self.warn(
                    "unknown tag; kept as literal text".to_string(),
                    offset,
                    length,
                );
                false
            }
        }
    }

    fn apply_closing_tag(&mut self, body: &str, offset: usize, length: usize) -> bool {
        let mut name_end = 0;
        while name_end < body.len() && is_ascii_alpha(body.as_bytes()[name_end]) {
            name_end += 1;
        }
        let name = body[..name_end].to_ascii_lowercase();
        let rest = trim_view(&body[name_end..]);

        let closable = matches!(
            name.as_str(),
            "b" | "i" | "u" | "color" | "size" | "speed" | "shake" | "wave"
        );

        if name_end == 0 || !closable || !rest.is_empty() {
            self.warn(
                "malformed closing tag; kept as literal text".to_string(),
                offset,
                length,
            );
            return false;
        }

        if !self.pop_open(&name) {
            self.warn(
                format!("stray closing tag </{}> with no open <{}>; kept as literal text", name, name),
                offset,
                length,
            );
            return false;
        }

        match name.as_str() {
            "b" => self.bold_depth -= 1,
            "i" => self.italic_depth -= 1,
            "u" => self.underline_depth -= 1,
            "color" => { self.color_stack.pop(); }
            "size" => { self.size_stack.pop(); }
            "speed" => { self.speed_stack.pop(); }
            "shake" => { self.shake_stack.pop(); }
            "wave" => { self.wave_stack.pop(); }
            _ => unreachable!(),
        }
        true
    }

    // Value parsers
    fn parse_equals_value(&mut self, tail: &str, out: &mut Rgba, offset: usize, length: usize) -> bool {
        let tail = trim_view(tail);
        if tail.is_empty() || !tail.starts_with('=') {
            self.warn(
                "tag <color> needs a value (<color=#RRGGBB|#RGB|named>); kept literal".to_string(),
                offset,
                length,
            );
            return false;
        }
        let value = trim_view(strip_one_quote_pair(trim_view(&tail[1..])));
        if value.is_empty() {
            self.warn(
                "tag <color> has an empty value; kept literal".to_string(),
                offset,
                length,
            );
            return false;
        }
        if value.starts_with('#') {
            if let Some(color) = try_parse_hex_color(value) {
                *out = color;
                return true;
            }
            self.warn(
                format!("tag <color> has an invalid hex value '{}'; kept literal", value),
                offset,
                length,
            );
            return false;
        }
        if let Some(color) = try_parse_named_color(value) {
            *out = color;
            return true;
        }
        self.warn(
            format!("tag <color> has an unknown color name '{}'; kept literal", value),
            offset,
            length,
        );
        false
    }

    fn parse_equals_float(
        &mut self,
        tail: &str,
        out: &mut f32,
        offset: usize,
        length: usize,
        tag_name: &str,
    ) -> bool {
        let tail = trim_view(tail);
        if tail.is_empty() || !tail.starts_with('=') {
            self.warn(
                format!("tag <{}> needs a value; kept literal", tag_name),
                offset,
                length,
            );
            return false;
        }
        let value = trim_view(strip_one_quote_pair(trim_view(&tail[1..])));
        match parse_ascii_float(value) {
            Some(v) => {
                *out = v;
                true
            }
            None => {
                self.warn(
                    format!("tag <{}> has an invalid number '{}'; kept literal", tag_name, value),
                    offset,
                    length,
                );
                false
            }
        }
    }

    fn parse_effect_params(
        &mut self,
        tail: &str,
        slots: &mut [(&str, &mut f32)],
        offset: usize,
        length: usize,
        tag_name: &str,
    ) -> bool {
        let tokens = match split_attribute_tokens(trim_view(tail)) {
            Some(t) => t,
            None => {
                self.warn(
                    format!("tag <{}> has unbalanced quotes; kept literal", tag_name),
                    offset,
                    length,
                );
                return false;
            }
        };

        if tokens.len() != slots.len() {
            self.warn(
                format!(
                    "tag <{}> needs exactly {} parameter(s); kept literal",
                    tag_name,
                    slots.len()
                ),
                offset,
                length,
            );
            return false;
        }

        let mut keys = Vec::new();
        for token in &tokens {
            let attr = match parse_attribute(token) {
                Some(a) => a,
                None => {
                    self.warn(
                        format!("tag <{}> has a malformed parameter '{}'; kept literal", tag_name, token),
                        offset,
                        length,
                    );
                    return false;
                }
            };
            keys.push(attr.key.clone());
            let mut known = false;
            for (slot_key, slot_out) in slots.iter_mut() {
                if attr.key == *slot_key {
                    match parse_ascii_float(&attr.value) {
                        Some(v) => **slot_out = v,
                        None => {
                            self.warn(
                                format!("tag <{}> param '{}' is not a number; kept literal", tag_name, attr.key),
                                offset,
                                length,
                            );
                            return false;
                        }
                    }
                    known = true;
                    break;
                }
            }
            if !known {
                self.warn(
                    format!("tag <{}> has an unexpected parameter '{}'; kept literal", tag_name, attr.key),
                    offset,
                    length,
                );
                return false;
            }
        }

        // Check for duplicate keys
        keys.sort();
        for k in 1..keys.len() {
            if keys[k] == keys[k - 1] {
                self.warn(
                    format!("tag <{}> repeats parameter '{}'; kept literal", tag_name, keys[k]),
                    offset,
                    length,
                );
                return false;
            }
        }
        true
    }

    // Open frame registry
    fn push_open(&mut self, kind: String, offset: usize, length: usize) {
        self.opens.push(OpenFrame { kind, offset, length });
    }

    fn pop_open(&mut self, kind: &str) -> bool {
        for i in (0..self.opens.len()).rev() {
            if self.opens[i].kind == kind {
                self.opens.remove(i);
                return true;
            }
        }
        false
    }

    fn report_unclosed(&mut self) {
        let opens = std::mem::take(&mut self.opens);
        for open in &opens {
            self.warn(
                format!("unclosed <{}> applies to end of input; kept styling", open.kind),
                open.offset,
                open.length,
            );
        }
        self.opens.clear();
    }

    // Emit raw bytes as literal text with current styles
    fn emit_literal_text(&mut self, raw: &[u8], base_offset: usize) {
        let mut k = 0;
        while k < raw.len() {
            let c = raw[k];
            if c == b'\r' {
                if k + 1 < raw.len() && raw[k + 1] == b'\n' {
                    k += 2;
                } else {
                    k += 1;
                }
                self.emit_char("\n".to_string(), true);
                continue;
            }
            if c == b'\n' {
                k += 1;
                self.emit_char("\n".to_string(), true);
                continue;
            }
            if c < 0x80 {
                self.emit_char(String::from_utf8_lossy(&[c]).into_owned(), false);
                k += 1;
                continue;
            }
            let absolute = base_offset + k;
            let decoded = Self::decode_utf8_at(raw, k);
            if !decoded.valid {
                if let Some(msg) = decoded.warn_message {
                    self.warn(msg.to_string(), absolute, decoded.warn_length);
                }
            }
            let mut ch = MarkupChar::default();
            ch.text = decoded.bytes;
            self.current_style(&mut ch);
            ch.pause_before = self.pending_pause as f32;
            self.pending_pause = 0.0;
            self.document.plain_text.push_str(&ch.text);
            self.document.chars.push(ch);
            k += decoded.length;
        }
    }
}

// ============================================================================
// Helpers
// ============================================================================

fn is_ascii_alpha(c: u8) -> bool {
    (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z')
}

fn is_ascii_alnum(c: u8) -> bool {
    is_ascii_alpha(c) || (c >= b'0' && c <= b'9')
}

fn trim_view(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut start = 0;
    while start < bytes.len() && matches!(bytes[start], b' ' | b'\t' | b'\n' | b'\r') {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && matches!(bytes[end - 1], b' ' | b'\t' | b'\n' | b'\r') {
        end -= 1;
    }
    &s[start..end]
}

fn strip_one_quote_pair(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &s[1..s.len() - 1];
        }
    }
    s
}

#[derive(Debug)]
struct Attribute {
    key: String,
    value: String,
}

fn parse_attribute(token: &str) -> Option<Attribute> {
    let eq = token.find('=')?;
    if eq == 0 || eq + 1 >= token.len() {
        return None;
    }
    let key = trim_view(&token[..eq]);
    let value = trim_view(strip_one_quote_pair(trim_view(&token[eq + 1..])));
    if key.is_empty() || value.is_empty() {
        return None;
    }
    for c in key.chars() {
        let b = c as u8;
        if !is_ascii_alnum(b) && c != '_' && c != '-' {
            return None;
        }
    }
    Some(Attribute {
        key: key.to_ascii_lowercase(),
        value: value.to_string(),
    })
}

fn split_attribute_tokens(tail: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;

    for c in tail.chars() {
        if let Some(q) = quote {
            current.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
            current.push(c);
            in_token = true;
            continue;
        }
        if c.is_whitespace() {
            if in_token {
                tokens.push(std::mem::take(&mut current));
                in_token = false;
            }
            continue;
        }
        current.push(c);
        in_token = true;
    }
    if quote.is_some() {
        return None;
    }
    if in_token {
        tokens.push(current);
    }
    Some(tokens)
}

fn append_code_point_utf8(out: &mut String, code_point: u32) {
    out.push(char::from_u32(code_point).unwrap_or('\u{FFFD}'));
}

// Locale-independent ASCII float parser.
// Accepts: [+-]? digits [. digits]? ([eE] [+-]? digits)?
// Rejects: whitespace, "nan", "inf", trailing garbage.
fn parse_ascii_float(text: &str) -> Option<f32> {
    let text = trim_view(text);
    if text.is_empty() || text.len() > 64 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }
    let mut digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        digits = true;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            digits = true;
        }
    }
    if !digits {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            exp_digits = true;
        }
        if !exp_digits {
            return None;
        }
    }
    if i != bytes.len() {
        return None;
    }
    // Parse with std::str::FromStr (locale-independent for ASCII)
    let val: f64 = text.parse().ok()?;
    if !val.is_finite() {
        return None;
    }
    if val > 3.402823466e+38 || val < -3.402823466e+38 {
        return None;
    }
    Some(val as f32)
}

fn in_range(value: f32, lo: f32, hi: f32) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

// JSON escaping and number formatting (matching C++ std::to_chars behavior)
fn append_json_escaped(out: &mut String, text: &str) {
    const HEX: &[u8] = b"0123456789abcdef";
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let b = c as usize;
                out.push_str("\\u00");
                out.push(HEX[b >> 4] as char);
                out.push(HEX[b & 0xF] as char);
            }
            c => out.push(c),
        }
    }
}

fn append_json_number(out: &mut String, value: f64) {
    if !value.is_finite() {
        out.push('0');
        return;
    }
    // std::to_chars(double): shortest round-trip digits, the shorter of fixed and scientific
    // (fixed wins a tie); scientific exponent has a sign and at least two digits ("1e-07").
    let fixed = format!("{}", value);
    let sci = format!("{:e}", value);
    let (mantissa, exp) = sci.split_once('e').unwrap();
    let e: i32 = exp.parse().unwrap();
    let sci = format!("{mantissa}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    out.push_str(if sci.len() < fixed.len() { &sci } else { &fixed });
}

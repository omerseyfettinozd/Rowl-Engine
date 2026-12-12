//! Format-preserving replacement of a dialogue line's `text` value.
//!
//! The scanner validates the whole document and records byte spans, but the
//! output is the input with only the matched `text` value span replaced by
//! the newly encoded string. Key order, indentation, line endings and
//! single-line objects therefore stay byte-for-byte identical outside that
//! span, so a one-line edit produces a one-line diff.

/// Outcome of [`replace_line_text`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaceLineText {
    /// No object with this `content_id` and a `text` field was found.
    NotFound,
    /// More than one object matched; the count is the number of matches.
    Ambiguous(usize),
    /// The replaced document. When the new text decodes to the old text the
    /// bytes are the input unchanged, whatever escape style it used.
    Replaced(Vec<u8>),
}

const MAX_DEPTH: usize = 128;

struct Value {
    start: usize,
    end: usize,
    kind: Kind,
}

enum Kind {
    String(String),
    Object(Vec<(String, Value)>),
    Array(Vec<Value>),
    Other,
}

struct TextMatch {
    start: usize,
    end: usize,
    old_text: Option<String>,
}

/// Replaces the `text` value of the (unique) object whose string
/// `content_id` equals `line_id`, anywhere in the JSON document.
///
/// This mirrors the old tree-edit semantics: an object matches when its
/// `content_id` is the given string and it has a `text` field (duplicate
/// keys: the last occurrence wins, as with a map). The whole document is
/// validated first; on any JSON error nothing is produced and the caller's
/// input bytes are untouched.
pub fn replace_line_text(
    source: &[u8],
    line_id: &str,
    text: &str,
) -> Result<ReplaceLineText, String> {
    let src =
        std::str::from_utf8(source).map_err(|e| format!("JSON hatası: geçersiz UTF-8: {e}"))?;
    let root = Parser::new(src).parse_document()?;
    let mut matches = Vec::new();
    collect_matches(&root, line_id, &mut matches);
    match matches.len() {
        0 => Ok(ReplaceLineText::NotFound),
        1 => {
            let m = &matches[0];
            if m.old_text.as_deref() == Some(text) {
                return Ok(ReplaceLineText::Replaced(source.to_vec()));
            }
            // serde_json encodes quotes, backslashes and control characters
            // and leaves non-ASCII (e.g. Turkish) characters as UTF-8.
            let encoded = serde_json::to_string(text)
                .map_err(|e| format!("JSON hatası: metin yazılamadı: {e}"))?;
            let mut out = Vec::with_capacity(source.len() - (m.end - m.start) + encoded.len());
            out.extend_from_slice(&source[..m.start]);
            out.extend_from_slice(encoded.as_bytes());
            out.extend_from_slice(&source[m.end..]);
            Ok(ReplaceLineText::Replaced(out))
        }
        n => Ok(ReplaceLineText::Ambiguous(n)),
    }
}

fn collect_matches(value: &Value, line_id: &str, out: &mut Vec<TextMatch>) {
    match &value.kind {
        Kind::Object(entries) => {
            let content_id = entries.iter().rev().find(|(k, _)| k == "content_id");
            let matched = matches!(content_id, Some((_, v)) if matches!(&v.kind, Kind::String(s) if s == line_id));
            if matched {
                if let Some((_, text_value)) = entries.iter().rev().find(|(k, _)| k == "text") {
                    out.push(TextMatch {
                        start: text_value.start,
                        end: text_value.end,
                        old_text: match &text_value.kind {
                            Kind::String(s) => Some(s.clone()),
                            _ => None,
                        },
                    });
                }
            }
            for (_, child) in entries {
                collect_matches(child, line_id, out);
            }
        }
        Kind::Array(items) => {
            for child in items {
                collect_matches(child, line_id, out);
            }
        }
        _ => {}
    }
}

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn err(&self, msg: &str) -> String {
        format!("JSON hatası: {msg} (bayt {})", self.pos)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn parse_document(&mut self) -> Result<Value, String> {
        self.skip_ws();
        if self.peek().is_none() {
            return Err(self.err("boş girdi, kök değer yok"));
        }
        let value = self.parse_value(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(self.err("kök değerden sonra içerik var"));
        }
        Ok(value)
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(self.err("iç içe geçme sınırı aşıldı"));
        }
        self.skip_ws();
        let start = self.pos;
        match self.peek() {
            None => Err(self.err("değer bekleniyordu, girdi bitti")),
            Some(b'{') => self.parse_object(start, depth),
            Some(b'[') => self.parse_array(start, depth),
            Some(b'"') => {
                let s = self.parse_string()?;
                Ok(Value {
                    start,
                    end: self.pos,
                    kind: Kind::String(s),
                })
            }
            Some(b't') => self.parse_literal("true", start),
            Some(b'f') => self.parse_literal("false", start),
            Some(b'n') => self.parse_literal("null", start),
            Some(b'-' | b'0'..=b'9') => self.parse_number(start),
            Some(_) => Err(self.err("beklenmeyen karakter, değer değil")),
        }
    }

    fn parse_object(&mut self, start: usize, depth: usize) -> Result<Value, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value {
                start,
                end: self.pos,
                kind: Kind::Object(entries),
            });
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("nesne anahtarı metin olmalı"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("anahtardan sonra ':' bekleniyordu"));
            }
            self.pos += 1;
            let value = self.parse_value(depth + 1)?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value {
                        start,
                        end: self.pos,
                        kind: Kind::Object(entries),
                    });
                }
                _ => return Err(self.err("nesnede ',' ya da '}' bekleniyordu")),
            }
        }
    }

    fn parse_array(&mut self, start: usize, depth: usize) -> Result<Value, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value {
                start,
                end: self.pos,
                kind: Kind::Array(items),
            });
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value {
                        start,
                        end: self.pos,
                        kind: Kind::Array(items),
                    });
                }
                _ => return Err(self.err("dizide ',' ya da ']' bekleniyordu")),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1; // opening quote
        let mut out = String::new();
        loop {
            let b = self.peek().ok_or_else(|| self.err("kapanmamış metin"))?;
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    self.push_escape(&mut out)?;
                }
                0x00..=0x1f => return Err(self.err("metinde kaçışsız kontrol karakteri")),
                _ => {
                    let ch = self.src[self.pos..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.err("kapanmamış metin"))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn push_escape(&mut self, out: &mut String) -> Result<(), String> {
        let esc = self.peek().ok_or_else(|| self.err("yarım kaçış"))?;
        self.pos += 1;
        match esc {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{8}'),
            b'f' => out.push('\u{c}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let cp = self.parse_hex4()?;
                if (0xd800..=0xdbff).contains(&cp) {
                    // High surrogate: a "\uDC00..\uDFFF" escape must follow.
                    if !self.src[self.pos..].starts_with("\\u") {
                        return Err(self.err("eşsiz yüksek surrogate"));
                    }
                    self.pos += 2;
                    let lo = self.parse_hex4()?;
                    if !(0xdc00..=0xdfff).contains(&lo) {
                        return Err(self.err("surrogate çifti bozuk"));
                    }
                    let scalar = 0x1_0000 + ((cp - 0xd800) << 10) + (lo - 0xdc00);
                    out.push(
                        char::from_u32(scalar)
                            .ok_or_else(|| self.err("geçersiz unicode kaçışı"))?,
                    );
                } else if (0xdc00..=0xdfff).contains(&cp) {
                    return Err(self.err("eşsiz düşük surrogate"));
                } else {
                    out.push(
                        char::from_u32(cp).ok_or_else(|| self.err("geçersiz unicode kaçışı"))?,
                    );
                }
            }
            _ => return Err(self.err("geçersiz kaçış")),
        }
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let b = self.peek().ok_or_else(|| self.err("kısa \\u kaçışı"))?;
            let digit = (b as char)
                .to_digit(16)
                .ok_or_else(|| self.err("geçersiz \\u kaçışı"))?;
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    fn parse_literal(&mut self, word: &str, start: usize) -> Result<Value, String> {
        if self.src[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(Value {
                start,
                end: self.pos,
                kind: Kind::Other,
            })
        } else {
            Err(self.err("geçersiz sabit"))
        }
    }

    fn parse_number(&mut self, start: usize) -> Result<Value, String> {
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.err("sayı bozuk")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("ondalık kısım boş"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("üs kısmı boş"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(Value {
            start,
            end: self.pos,
            kind: Kind::Other,
        })
    }
}

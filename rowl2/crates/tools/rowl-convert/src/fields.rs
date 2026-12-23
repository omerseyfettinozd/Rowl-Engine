//! Reading old JSON objects so that nothing in them can be forgotten: every field is taken out
//! when it is used, and whatever is left at the end is reported.

use std::collections::BTreeMap;

use rowl_schema::Value;

use crate::report::Report;

pub(crate) type Map = BTreeMap<String, Value>;

/// The start of a value, short enough for a report line.
pub(crate) fn show(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_default();
    match text.char_indices().nth(200) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

pub(crate) fn number_of(value: &Value) -> Option<f64> {
    #[allow(clippy::cast_precision_loss, reason = "old numbers are small")]
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::UInt(n) => Some(*n as f64),
        Value::Float(n) if n.is_finite() => Some(*n),
        _ => None,
    }
}

/// One old object being read. Call [`Fields::finish`] when done with it.
#[must_use]
pub(crate) struct Fields {
    map: Map,
    pub(crate) file: String,
    pub(crate) path: String,
    ignored: Vec<String>,
}

impl Fields {
    pub(crate) fn new(map: Map, file: &str, path: impl Into<String>) -> Self {
        Self {
            map,
            file: file.to_owned(),
            path: path.into(),
            ignored: Vec::new(),
        }
    }

    /// `None`, with a warning, when the value is not an object.
    pub(crate) fn of(
        value: Value,
        file: &str,
        path: impl Into<String>,
        report: &mut Report,
    ) -> Option<Self> {
        let path = path.into();
        match value {
            Value::Map(map) => Some(Self::new(map, file, path)),
            other => {
                let message = format!("expected an object, not converted: {}", show(&other));
                report.warn(file, &path, message);
                None
            }
        }
    }

    /// The fields not taken yet.
    pub(crate) fn values(&self) -> impl Iterator<Item = &Value> {
        self.map.values()
    }

    /// Looks at a field without using it up.
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        self.map.get(key).filter(|value| **value != Value::Null)
    }

    /// Puts a value in place of one taken out, to be read like the rest.
    pub(crate) fn put(&mut self, key: &str, value: Value) {
        self.map.insert(key.to_owned(), value);
    }

    pub(crate) fn at(&self, key: &str) -> String {
        if key.is_empty() {
            self.path.clone()
        } else if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        }
    }

    /// Takes a field; `null` counts as absent.
    pub(crate) fn take(&mut self, key: &str) -> Option<Value> {
        self.map.remove(key).filter(|value| *value != Value::Null)
    }

    pub(crate) fn warn(&self, report: &mut Report, key: &str, message: impl AsRef<str>) {
        report.warn(&self.file, &self.at(key), message);
    }

    pub(crate) fn info(&self, report: &mut Report, key: &str, message: impl AsRef<str>) {
        report.info(&self.file, &self.at(key), message);
    }

    fn wrong(&self, report: &mut Report, key: &str, expected: &str, found: &Value) {
        let message = format!("expected {expected}, ignored: {}", show(found));
        self.warn(report, key, message);
    }

    pub(crate) fn text(&mut self, report: &mut Report, key: &str) -> Option<String> {
        match self.take(key)? {
            Value::Text(text) => Some(text),
            other => {
                self.wrong(report, key, "text", &other);
                None
            }
        }
    }

    /// A finite number, kept as integer or float as it was written.
    pub(crate) fn number(&mut self, report: &mut Report, key: &str) -> Option<Value> {
        let value = self.take(key)?;
        if number_of(&value).is_some() {
            Some(value)
        } else {
            self.wrong(report, key, "a number", &value);
            None
        }
    }

    pub(crate) fn float(&mut self, report: &mut Report, key: &str) -> Option<f64> {
        self.number(report, key).as_ref().and_then(number_of)
    }

    pub(crate) fn boolean(&mut self, report: &mut Report, key: &str) -> Option<bool> {
        match self.take(key)? {
            Value::Bool(value) => Some(value),
            other => {
                self.wrong(report, key, "true or false", &other);
                None
            }
        }
    }

    pub(crate) fn list(&mut self, report: &mut Report, key: &str) -> Option<Vec<Value>> {
        match self.take(key)? {
            Value::List(items) => Some(items),
            other => {
                self.wrong(report, key, "a list", &other);
                None
            }
        }
    }

    /// Fields the new format has no use for; [`Fields::finish`] names them in one line.
    pub(crate) fn ignore(&mut self, keys: &[&str]) {
        for key in keys {
            if self.take(key).is_some() {
                self.ignored.push((*key).to_owned());
            }
        }
    }

    /// Counts a field already taken as one of those that [`Fields::finish`] names.
    pub(crate) fn ignored(&mut self, key: &str) {
        self.ignored.push(key.to_owned());
    }

    pub(crate) fn finish(self, report: &mut Report) {
        if !self.ignored.is_empty() {
            let names = self.ignored.join(", ");
            let message = format!("not needed in the new format, dropped: {names}");
            report.info(&self.file, &self.path, message);
        }
        for (key, value) in &self.map {
            if *value != Value::Null {
                let message = format!("unknown field, not converted: {}", show(value));
                report.warn(&self.file, &self.at(key), message);
            }
        }
    }
}

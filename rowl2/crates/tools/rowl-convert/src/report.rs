use std::fmt;

/// How much attention a [`ReportLine`] needs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Severity {
    /// Something moved or was dropped without changing how the game behaves.
    Info,
    /// Something was lost, changed or is doubtful; the author should look.
    Warn,
}

/// One thing the author should know about the conversion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReportLine {
    /// How much attention it needs.
    pub severity: Severity,
    /// The file of the old project.
    pub file: String,
    /// The place inside the file, such as `nodes[2].objects[0]`; empty for the whole file.
    pub path: String,
    /// What happened.
    pub message: String,
}

impl fmt::Display for ReportLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Info => "info",
            Severity::Warn => "warn",
        };
        write!(f, "{severity}: {}", self.file)?;
        if !self.path.is_empty() {
            write!(f, ": {}", self.path)?;
        }
        write!(f, ": {}", self.message)
    }
}

/// Old text goes into the report; a line break in it must not fake another line.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[derive(Default)]
pub(crate) struct Report(pub(crate) Vec<ReportLine>);

impl Report {
    fn add(&mut self, severity: Severity, file: &str, path: &str, message: &str) {
        self.0.push(ReportLine {
            severity,
            file: one_line(file),
            path: one_line(path),
            message: one_line(message),
        });
    }

    pub(crate) fn info(&mut self, file: &str, path: &str, message: impl AsRef<str>) {
        self.add(Severity::Info, file, path, message.as_ref());
    }

    pub(crate) fn warn(&mut self, file: &str, path: &str, message: impl AsRef<str>) {
        self.add(Severity::Warn, file, path, message.as_ref());
    }
}

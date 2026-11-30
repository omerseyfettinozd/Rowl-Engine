//! Otomatik ölçüm senaryosu (K41_BENCH=1). Avalonia tarafı aynı adımları aynı sayıda yapar.
//!
//! Gecikme tanımı: girdinin uygulamaya verildiği kare başından, o girdiyi işleyen
//! karenin ekrana gönderilip bir sonraki karenin başladığı ana kadar.

use std::time::Instant;

pub const WARMUP: u32 = 60;
pub const SELECTS: u32 = 60;
pub const KEYS: u32 = 100;
pub const FIELDS: u32 = 100;
pub const SCROLLS: u32 = 300;
pub const UNDOS: u32 = 40;
/// Ölçümler arasında bekleme karesi.
const GAP: u32 = 3;
/// Aşama değişiminde yerleşim otursun diye bekleme.
const SETTLE: u32 = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Warmup,
    Select(u32),
    Key(u32),
    Field(u32),
    Undo(u32),
    Scroll(u32),
    Done,
}

pub struct Bench {
    pub step: Step,
    wait: u32,
    started: Option<Instant>,
    last_frame: Option<Instant>,
    pub select_ms: Vec<f64>,
    pub key_ms: Vec<f64>,
    pub field_ms: Vec<f64>,
    pub undo_ms: Vec<f64>,
    pub scroll_ms: Vec<f64>,
}

impl Bench {
    pub fn new() -> Self {
        Bench {
            step: Step::Warmup,
            wait: WARMUP,
            started: None,
            last_frame: None,
            select_ms: vec![],
            key_ms: vec![],
            field_ms: vec![],
            undo_ms: vec![],
            scroll_ms: vec![],
        }
    }

    /// Bu karede tuş girdisi verilecek mi? Girdi `tick`ten önce eklenir.
    pub fn key_fires(&self) -> bool {
        matches!(self.step, Step::Key(_)) && self.started.is_none() && self.wait == 0
    }

    fn advance(&mut self) {
        let (next, wait) = match self.step {
            Step::Warmup => (Step::Select(0), GAP),
            Step::Select(n) if n + 1 < SELECTS => (Step::Select(n + 1), GAP),
            Step::Select(_) => (Step::Key(0), SETTLE),
            Step::Key(n) if n + 1 < KEYS => (Step::Key(n + 1), GAP),
            Step::Key(_) => (Step::Field(0), SETTLE),
            Step::Field(n) if n + 1 < FIELDS => (Step::Field(n + 1), GAP),
            Step::Field(_) => (Step::Undo(0), SETTLE),
            Step::Undo(n) if n + 1 < UNDOS => (Step::Undo(n + 1), GAP),
            Step::Undo(_) => (Step::Scroll(0), SETTLE),
            Step::Scroll(n) if n + 1 < SCROLLS => (Step::Scroll(n + 1), 0),
            _ => (Step::Done, SETTLE),
        };
        self.step = next;
        self.wait = wait;
    }

    /// Her kare başında çağrılır; bu karede yapılacak eylemi döndürür.
    pub fn tick(&mut self) -> Option<Step> {
        let now = Instant::now();
        let last = self.last_frame.replace(now);
        // Bir önceki karede verilen girdinin süresi.
        if let Some(t) = self.started.take() {
            let ms = (now - t).as_secs_f64() * 1e3;
            match self.step {
                Step::Select(_) => self.select_ms.push(ms),
                Step::Key(_) => self.key_ms.push(ms),
                Step::Field(_) => self.field_ms.push(ms),
                Step::Undo(_) => self.undo_ms.push(ms),
                _ => {}
            }
            self.advance();
            return None;
        }
        if self.wait > 0 {
            self.wait -= 1;
            if self.step == Step::Warmup && self.wait == 0 {
                self.advance();
            }
            return None;
        }
        let step = self.step;
        match step {
            Step::Scroll(n) => {
                if let (true, Some(l)) = (n > 0, last) {
                    self.scroll_ms.push((now - l).as_secs_f64() * 1e3);
                }
                self.advance();
            }
            Step::Done => {}
            _ => self.started = Some(now),
        }
        Some(step)
    }
}

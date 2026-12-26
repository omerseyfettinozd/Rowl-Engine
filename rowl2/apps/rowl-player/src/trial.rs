use std::path::PathBuf;
use std::time::{Duration, Instant};

use rowl_platform::reader::Told;
use rowl_platform::window::{Key, Next, Window, WindowApp, WindowInput};

use rowl_stage::Player;

/// How often something is pressed.
const PRESSES: usize = 80;
/// The time from one to the next: long enough for some letters, too short for most lines.
const PAUSE: Duration = Duration::from_millis(230);
/// How long to wait for a picture before the story counts as over.
const NOTHING: Duration = Duration::from_millis(800);
/// How long the window is watched while nothing should happen in it.
const REST: Duration = Duration::from_secs(3);
/// How long a scene may take to come to rest.
const RESTLESS: Duration = Duration::from_secs(15);

enum Stage {
    /// Pressing keys; the time is that of the next one.
    Press(Duration),
    /// The last press was at this time.
    Settle(Duration),
    /// Nothing may be drawn from this time on; the number is that of the pictures before.
    Rest(Duration, u64),
}

/// Plays a game by itself and measures how fast it answers. Give the game a memory for saves that
/// is thrown away.
pub struct Trial {
    player: Player,
    /// When the program was started.
    started: Instant,
    report: Option<PathBuf>,
    stage: Stage,
    first: Option<Duration>,
    /// When the key was pressed whose picture is still to come.
    pressed: Option<Instant>,
    answers: Vec<Duration>,
    /// How long each picture took that was drawn.
    drawing: Vec<Duration>,
    silent: usize,
}

/// The middle one, the one that 99 of 100 stay under, and the longest, in milliseconds.
fn summary(mut times: Vec<Duration>) -> String {
    times.sort();
    let at = |part: usize| {
        let place = (times.len() * part).div_ceil(100).saturating_sub(1);
        let time = times.get(place).copied().unwrap_or_default();
        format!("{:.2}", time.as_secs_f64() * 1000.0)
    };
    format!(
        r#"{{"count":{},"p50":{},"p99":{},"max":{}}}"#,
        times.len(),
        at(50),
        at(99),
        at(100)
    )
}

/// The most memory that the program had so far, where the system tells.
fn memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    line.trim().strip_suffix("kB")?.trim().parse().ok()
}

impl Trial {
    /// Will play this. `started` is when the program was; the result goes to the log, and to a file
    /// if there is one.
    pub fn new(player: Player, started: Instant, report: Option<PathBuf>) -> Self {
        Self {
            player,
            started,
            report,
            stage: Stage::Press(Duration::ZERO),
            first: None,
            pressed: None,
            answers: Vec::new(),
            drawing: Vec::new(),
            silent: 0,
        }
    }

    fn press(&mut self, window: &Window, now: Duration, code: &str) {
        self.pressed = Some(Instant::now());
        let key = Key {
            code: code.to_owned(),
            down: true,
            repeat: false,
            text: None,
        };
        self.player.input(window, now, WindowInput::Key(key));
    }

    fn end(&mut self, resting: Option<u64>) {
        let resting = resting.map_or("null".to_owned(), |count| count.to_string());
        let report = format!(
            r#"{{"graphics":{:?},"first_picture_ms":{:.1},"answer_ms":{},"draw_ms":{},"pictures_at_rest":{resting},"presses_without_picture":{},"memory_peak_kb":{}}}"#,
            self.player.graphics(),
            self.first.unwrap_or_default().as_secs_f64() * 1000.0,
            summary(std::mem::take(&mut self.answers)),
            summary(std::mem::take(&mut self.drawing)),
            self.silent,
            memory().map_or("null".to_owned(), |most| most.to_string()),
        );
        tracing::info!("trial: {report}");
        if let Some(file) = &self.report
            && let Err(error) = std::fs::write(file, report + "\n")
        {
            tracing::error!("{}: {error}", file.display());
        }
    }

    /// What to do now; how long until the next.
    fn go_on(&mut self, window: &Window, now: Duration, mut next: Next) -> Next {
        if self.first.is_none() {
            return next;
        }
        if next == Next::End {
            self.end(None);
            return Next::End;
        }
        let pictures = self.player.pictures();
        match self.stage {
            Stage::Press(time) if self.answers.len() + self.silent >= PRESSES => {
                self.stage = Stage::Settle(now.max(time));
            }
            Stage::Press(time) if now >= time => {
                let mut code = "Enter";
                if time == Duration::ZERO {
                    code = "F5";
                } else if let Some(at) = self.pressed {
                    if at.elapsed() < NOTHING {
                        return Next::After(NOTHING - at.elapsed());
                    }
                    // Nothing came of it, so the story is over: from the start again.
                    self.silent += 1;
                    code = "F9";
                }
                if code == "Enter" {
                    self.player.choose_any();
                }
                self.press(window, now, code);
                if code != "Enter" {
                    self.pressed = None;
                }
                self.stage = Stage::Press(now + PAUSE);
                // As with a real key, the player sees at once what came of it.
                next = self.player.update(window, now);
            }
            Stage::Press(_) => {}
            Stage::Settle(_) if next == Next::Wait && self.player.idle() => {
                self.stage = Stage::Rest(now, pictures);
            }
            Stage::Settle(since) if now > since + RESTLESS => {
                self.end(None);
                return Next::End;
            }
            Stage::Settle(_) => {}
            Stage::Rest(since, before) if now >= since + REST => {
                self.end(Some(pictures - before));
                return Next::End;
            }
            Stage::Rest(..) => {}
        }
        let own = match self.stage {
            Stage::Press(time) => time.saturating_sub(now),
            Stage::Settle(_) => PAUSE,
            Stage::Rest(since, _) => (since + REST).saturating_sub(now),
        };
        match next {
            Next::End => {
                self.end(None);
                Next::End
            }
            Next::After(time) => Next::After(time.min(own)),
            Next::Wait => Next::After(own),
        }
    }
}

impl WindowApp for Trial {
    fn opened(&mut self, window: &Window) {
        self.player.opened(window);
    }

    fn closed(&mut self) {
        self.player.closed();
    }

    /// What the player does would disturb it, so only what the system says is passed on.
    fn input(&mut self, window: &Window, now: Duration, input: WindowInput) {
        if let WindowInput::Resized | WindowInput::Close | WindowInput::Focused(_) = input {
            self.player.input(window, now, input);
        }
    }

    fn update(&mut self, window: &Window, now: Duration) -> Next {
        let next = self.player.update(window, now);
        self.go_on(window, now, next)
    }

    fn draw(&mut self, window: &Window) {
        let (before, from) = (self.player.pictures(), Instant::now());
        self.player.draw(window);
        if self.player.pictures() == before {
            return;
        }
        self.drawing.push(from.elapsed());
        self.first.get_or_insert_with(|| self.started.elapsed());
        if let Some(at) = self.pressed.take() {
            self.answers.push(at.elapsed());
        }
    }

    fn told(&mut self, window: &Window) -> Told {
        self.player.told(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_counts_from_the_top() {
        let times = |count: u64| (1..=count).rev().map(Duration::from_millis).collect();
        assert_eq!(
            summary(times(200)),
            r#"{"count":200,"p50":100.00,"p99":198.00,"max":200.00}"#
        );
        assert_eq!(
            summary(times(1)),
            r#"{"count":1,"p50":1.00,"p99":1.00,"max":1.00}"#
        );
        assert_eq!(
            summary(Vec::new()),
            r#"{"count":0,"p50":0.00,"p99":0.00,"max":0.00}"#
        );
    }
}

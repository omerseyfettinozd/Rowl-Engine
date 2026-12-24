//! Game controllers: what their buttons and sticks are as keys.
//!
//! The four directions are the arrow keys, whether they come from the cross or the left stick, and
//! come again while they are held. The other buttons have names by their place, since each maker
//! prints other letters on them: `GamepadSouth` is the lowest of the four.

use std::time::Duration;

use crate::window::Key;

/// How long a direction is held until it comes again, and from then on.
const AGAIN: [Duration; 2] = [Duration::from_millis(420), Duration::from_millis(110)];
/// A stick counts as pushed from here on, and as let go only when it is well back.
const PUSHED: f32 = 0.6;
const BACK: f32 = 0.4;

/// What a controller tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Told {
    /// A button is down, or no longer.
    Button(&'static str, bool),
    /// The left stick, to the right and up from -1 to 1.
    Side(f32),
    Up(f32),
    /// No controller is there any more that could let its buttons go.
    Gone,
}

/// One controller.
#[derive(Debug, Default)]
pub(crate) struct Pad {
    /// What is down, and whether the stick does it. Both that and the cross may hold a direction.
    down: Vec<(&'static str, bool)>,
    /// Where the stick is pushed to, for each of its axes.
    stick: [Option<&'static str>; 2],
    /// The direction that is held, and when it comes again.
    held: Option<(&'static str, Duration)>,
}

fn key(code: &str, down: bool, repeat: bool) -> Key {
    Key {
        code: code.to_owned(),
        down,
        repeat,
        text: None,
    }
}

impl Pad {
    /// The keys for this.
    pub(crate) fn told(&mut self, now: Duration, told: Told) -> Vec<Key> {
        let mut keys = Vec::new();
        match told {
            Told::Button(code, down) => self.turn(now, (code, false), down, &mut keys),
            Told::Side(at) => self.push(now, 0, at, ["ArrowLeft", "ArrowRight"], &mut keys),
            Told::Up(at) => self.push(now, 1, at, ["ArrowDown", "ArrowUp"], &mut keys),
            Told::Gone => {
                self.stick = [None; 2];
                for one in self.down.clone() {
                    self.turn(now, one, false, &mut keys);
                }
            }
        }
        keys
    }

    fn is_down(&self, code: &str) -> bool {
        self.down.iter().any(|(other, _)| *other == code)
    }

    fn turn(&mut self, now: Duration, one: (&'static str, bool), down: bool, keys: &mut Vec<Key>) {
        let code = one.0;
        let before = self.is_down(code);
        self.down.retain(|other| *other != one);
        if down {
            self.down.push(one);
        }
        if self.is_down(code) == before {
            return;
        }
        keys.push(key(code, down, false));
        // The direction that was taken last, of those that are held.
        let mut arrows = self.down.iter().map(|(code, _)| *code);
        let last = arrows.rfind(|code| code.starts_with("Arrow"));
        if last != self.held.map(|(held, _)| held) {
            self.held = last.map(|code| (code, now + AGAIN[0]));
        }
    }

    fn push(
        &mut self,
        now: Duration,
        axis: usize,
        at: f32,
        ways: [&'static str; 2],
        keys: &mut Vec<Key>,
    ) {
        let way = ways[usize::from(at > 0.0)];
        let before = self.stick[axis];
        let far = if before == Some(way) { BACK } else { PUSHED };
        let to = (at.abs() >= far).then_some(way);
        if to == before {
            return;
        }
        self.stick[axis] = to;
        if let Some(before) = before {
            self.turn(now, (before, true), false, keys);
        }
        if let Some(to) = to {
            self.turn(now, (to, true), true, keys);
        }
    }

    /// The direction that comes again now, if one does.
    pub(crate) fn again(&mut self, now: Duration) -> Option<Key> {
        let (code, time) = self.held.as_mut().filter(|(_, time)| now >= *time)?;
        // After a pause of the program it does not come many times at once.
        *time = now + AGAIN[1];
        Some(key(code, true, true))
    }

    /// How long nothing comes by itself.
    pub(crate) fn wait(&self, now: Duration) -> Option<Duration> {
        self.held.map(|(_, time)| time.saturating_sub(now))
    }
}

/// All controllers of this computer. Android gives their buttons to the window instead.
#[cfg(not(target_os = "android"))]
mod real {
    use std::time::Duration;

    use std::collections::BTreeMap;

    use gilrs::{Axis, Button, Event, EventType, Gilrs};
    use web_time::Instant;

    use super::{Pad, Told};
    use crate::window::Key;

    fn name(button: Button) -> Option<&'static str> {
        Some(match button {
            Button::DPadUp => "ArrowUp",
            Button::DPadDown => "ArrowDown",
            Button::DPadLeft => "ArrowLeft",
            Button::DPadRight => "ArrowRight",
            Button::South => "GamepadSouth",
            Button::East => "GamepadEast",
            Button::West => "GamepadWest",
            Button::North => "GamepadNorth",
            Button::LeftTrigger => "GamepadLeftShoulder",
            Button::RightTrigger => "GamepadRightShoulder",
            Button::LeftTrigger2 => "GamepadLeftTrigger",
            Button::RightTrigger2 => "GamepadRightTrigger",
            Button::Start => "GamepadStart",
            Button::Select => "GamepadSelect",
            _ => return None,
        })
    }

    struct Pads {
        all: Gilrs,
        pads: BTreeMap<usize, Pad>,
        started: Instant,
    }

    impl Pads {
        fn open() -> Option<Self> {
            let all = Gilrs::new()
                .inspect_err(|error| tracing::info!("no game controllers: {error}"))
                .ok()?;
            Some(Self {
                all,
                pads: BTreeMap::new(),
                started: Instant::now(),
            })
        }

        /// How long nothing comes by itself.
        fn wait(&self) -> Option<Duration> {
            let now = self.started.elapsed();
            self.pads.values().filter_map(|pad| pad.wait(now)).min()
        }

        /// The keys for this event, or for none.
        fn keys(&mut self, event: Option<Event>) -> Vec<Key> {
            let now = self.started.elapsed();
            let from = event.map_or(0, |event| event.id.into());
            let told = event.and_then(|event| match event.event {
                EventType::ButtonPressed(button, _) => Some(Told::Button(name(button)?, true)),
                EventType::ButtonReleased(button, _) => Some(Told::Button(name(button)?, false)),
                EventType::AxisChanged(Axis::LeftStickX, at, _) => Some(Told::Side(at)),
                EventType::AxisChanged(Axis::LeftStickY, at, _) => Some(Told::Up(at)),
                EventType::Connected => {
                    let name = self.all.gamepad(event.id).name().to_owned();
                    tracing::info!("game controller: {name}");
                    None
                }
                EventType::Disconnected => Some(Told::Gone),
                _ => None,
            });
            let told = told.map(|told| self.pads.entry(from).or_default().told(now, told));
            let mut keys = told.unwrap_or_default();
            keys.extend(self.pads.values_mut().filter_map(|pad| pad.again(now)));
            keys
        }
    }

    /// Tells of all controllers from now on, in a thread of its own, until `tell` wants no more.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn listen(mut tell: impl FnMut(Key) -> bool + Send + 'static) {
        const LONGEST: Duration = Duration::from_secs(60);
        let work = move || {
            let Some(mut pads) = Pads::open() else {
                return;
            };
            loop {
                // It takes no pause that is empty.
                let wait = pads.wait().unwrap_or(LONGEST);
                let wait = wait.max(Duration::from_millis(1));
                let event = pads.all.next_event_blocking(Some(wait));
                if !pads.keys(event).into_iter().all(&mut tell) {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("rowl-pads".to_owned());
        if let Err(error) = thread.spawn(work) {
            tracing::warn!("no game controllers: {error}");
        }
    }

    /// Tells of all controllers from now on, until `tell` wants no more. A browser has to be asked
    /// again and again.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn listen(mut tell: impl FnMut(Key) -> bool + 'static) {
        const OFTEN: f64 = 16.0;
        const SELDOM: f64 = 1000.0;
        wasm_bindgen_futures::spawn_local(async move {
            let Some(mut pads) = Pads::open() else {
                return;
            };
            loop {
                while let Some(event) = pads.all.next_event() {
                    if !pads.keys(Some(event)).into_iter().all(&mut tell) {
                        return;
                    }
                }
                if !pads.keys(None).into_iter().all(&mut tell) {
                    return;
                }
                let here = pads.all.gamepads().next().is_some();
                if sleep(if here { OFTEN } else { SELDOM }).await.is_none() {
                    return;
                }
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    async fn sleep(milliseconds: f64) -> Option<()> {
        use js_sys::{Function, Promise, Reflect, global};
        use wasm_bindgen::JsCast;

        let set = Reflect::get(&global(), &"setTimeout".into()).ok()?;
        let set: Function = set.dyn_into().ok()?;
        let done = Promise::new(&mut |done, _| {
            let _ = set.call2(&global(), &done, &milliseconds.into());
        });
        let done = wasm_bindgen_futures::JsFuture::from(done).await;
        done.ok().map(drop)
    }
}

#[cfg(not(target_os = "android"))]
pub(crate) use real::listen;

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(time: u64) -> Duration {
        Duration::from_millis(time)
    }

    /// `+` for down, `-` for up and `=` for once more.
    fn short(keys: impl IntoIterator<Item = Key>) -> String {
        let one = |key: Key| {
            let sign = match (key.down, key.repeat) {
                (true, false) => '+',
                (true, true) => '=',
                (false, _) => '-',
            };
            format!("{sign}{}", key.code)
        };
        keys.into_iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_direction_comes_again_while_it_is_held() {
        let mut pad = Pad::default();
        assert_eq!((pad.wait(ms(0)), pad.again(ms(0))), (None, None));
        let mut told = |time, told| short(pad.told(ms(time), told));
        assert_eq!(told(1000, Told::Button("ArrowUp", true)), "+ArrowUp");
        assert_eq!(told(1010, Told::Button("ArrowUp", true)), "");
        assert_eq!(pad.wait(ms(1020)), Some(ms(400)));
        assert_eq!(pad.again(ms(1419)), None);
        assert_eq!(short(pad.again(ms(1420))), "=ArrowUp");
        assert_eq!(pad.again(ms(1529)), None);
        // It comes only once after a long time.
        assert_eq!(short(pad.again(ms(9000))), "=ArrowUp");
        assert_eq!(
            (pad.again(ms(9001)), pad.wait(ms(9010))),
            (None, Some(ms(100)))
        );
        // Another button takes nothing away from it, and does not come again itself.
        let mut told = |time, told| short(pad.told(ms(time), told));
        assert_eq!(
            told(9020, Told::Button("GamepadSouth", true)),
            "+GamepadSouth"
        );
        assert_eq!(
            told(9030, Told::Button("GamepadSouth", false)),
            "-GamepadSouth"
        );
        assert_eq!(short(pad.again(ms(9110))), "=ArrowUp");
        assert_eq!(
            short(pad.told(ms(9120), Told::Button("ArrowUp", false))),
            "-ArrowUp"
        );
        assert_eq!((pad.wait(ms(9130)), pad.again(ms(99_999))), (None, None));
    }

    #[test]
    fn a_direction_is_held_until_nothing_holds_it() {
        let mut pad = Pad::default();
        let mut told = |time, told| short(pad.told(ms(time), told));
        assert_eq!(told(0, Told::Side(1.0)), "+ArrowRight");
        assert_eq!(told(10, Told::Button("ArrowRight", true)), "");
        assert_eq!(told(20, Told::Side(0.0)), "");
        assert_eq!(told(30, Told::Button("ArrowDown", true)), "+ArrowDown");
        assert_eq!(short(pad.again(ms(450))), "=ArrowDown");
        // The other one goes on.
        let mut told = |time, told| short(pad.told(ms(time), told));
        assert_eq!(told(460, Told::Button("ArrowDown", false)), "-ArrowDown");
        assert_eq!(pad.again(ms(879)), None);
        assert_eq!(short(pad.again(ms(880))), "=ArrowRight");
        assert_eq!(short(pad.told(ms(890), Told::Gone)), "-ArrowRight");
        assert_eq!(pad.wait(ms(900)), None);
    }

    #[test]
    fn a_stick_is_a_cross_that_does_not_tremble() {
        let mut pad = Pad::default();
        let mut told = |told| short(pad.told(ms(0), told));
        assert_eq!(told(Told::Side(0.59)), "");
        assert_eq!(told(Told::Side(0.6)), "+ArrowRight");
        assert_eq!(told(Told::Side(0.41)), "");
        assert_eq!(told(Told::Side(0.39)), "-ArrowRight");
        assert_eq!(told(Told::Side(0.5)), "");
        assert_eq!(told(Told::Side(-1.0)), "+ArrowLeft");
        assert_eq!(told(Told::Side(1.0)), "-ArrowLeft +ArrowRight");
        assert_eq!(told(Told::Up(1.0)), "+ArrowUp");
        assert_eq!(told(Told::Up(-0.7)), "-ArrowUp +ArrowDown");
        assert_eq!(told(Told::Gone), "-ArrowRight -ArrowDown");
        assert_eq!(told(Told::Gone), "");
        assert_eq!(told(Told::Side(1.0)), "+ArrowRight");
    }
}

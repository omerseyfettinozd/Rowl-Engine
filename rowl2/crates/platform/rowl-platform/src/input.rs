//! Pointer gestures from raw events.

use std::time::Duration;

/// The speed at the end of a drag is that of the last moment.
const SPEED_WINDOW: Duration = Duration::from_millis(100);

/// The kind of a physical pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    /// A mouse pointer.
    Mouse,
    /// A touch pointer.
    Touch,
    /// A pen pointer.
    Pen,
}

/// A pointer button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The primary button.
    Main,
    /// The secondary button.
    Second,
    /// The middle button.
    Middle,
}

/// A physical pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    /// The pointer identifier.
    pub id: u64,
    /// The pointer kind.
    pub kind: PointerKind,
}

/// One raw pointer event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Raw {
    /// A pointer goes down.
    Down {
        /// The pointer.
        pointer: Pointer,
        /// The pressed button.
        button: Button,
        /// The press position.
        at: [f32; 2],
    },
    /// A pointer moves.
    Move {
        /// The pointer.
        pointer: Pointer,
        /// The new position.
        at: [f32; 2],
    },
    /// A pointer goes up.
    Up {
        /// The pointer.
        pointer: Pointer,
        /// The released button.
        button: Button,
        /// The release position.
        at: [f32; 2],
    },
    /// The platform cancels one pointer.
    Cancel {
        /// The pointer.
        pointer: Pointer,
    },
    /// The wheel turns.
    Wheel {
        /// The wheel position.
        at: [f32; 2],
        /// The wheel movement in lines.
        lines: [f32; 2],
    },
    /// The platform takes focus away.
    FocusLost,
}

/// One translated gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// The pointer moves without a press.
    Hover {
        /// The hover position.
        at: [f32; 2],
    },
    /// A short press ends.
    Tap {
        /// The pointer kind.
        kind: PointerKind,
        /// The pressed button.
        button: Button,
        /// The press position.
        at: [f32; 2],
    },
    /// A long press begins; not with a mouse.
    HoldStart {
        /// The pointer kind.
        kind: PointerKind,
        /// The press position.
        at: [f32; 2],
    },
    /// A long press ends.
    HoldEnd,
    /// A drag begins.
    DragStart {
        /// The pointer kind.
        kind: PointerKind,
        /// The pressed button.
        button: Button,
        /// The press position.
        from: [f32; 2],
    },
    /// A drag step.
    Drag {
        /// The current position.
        at: [f32; 2],
        /// Movement from the prior position.
        delta: [f32; 2],
    },
    /// A drag ends.
    DragEnd {
        /// The ending velocity in units per second.
        velocity: [f32; 2],
    },
    /// A drag is cancelled.
    DragCancel,
    /// A pinch begins.
    PinchStart {
        /// The pinch center.
        center: [f32; 2],
    },
    /// A pinch step.
    Pinch {
        /// The current center.
        center: [f32; 2],
        /// Center movement from the prior step.
        delta: [f32; 2],
        /// Scale from the prior step.
        scale: f32,
    },
    /// A pinch ends.
    PinchEnd,
    /// The wheel turns.
    Scroll {
        /// The wheel position.
        at: [f32; 2],
        /// The wheel movement in lines.
        lines: [f32; 2],
    },
}

/// Thresholds for gesture translation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Distance from the press point before a drag begins.
    pub slop: f32,
    /// Press duration before a hold begins.
    pub hold: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            slop: 8.0,
            hold: Duration::from_millis(500),
        }
    }
}

#[derive(Debug, Clone)]
struct Single {
    pointer: Pointer,
    button: Button,
    start_at: [f32; 2],
    start_time: Duration,
    last_at: [f32; 2],
    dragging: bool,
    holding: bool,
    samples: Vec<(Duration, [f32; 2])>,
}

impl Single {
    fn new(pointer: Pointer, button: Button, now: Duration, at: [f32; 2]) -> Self {
        Self {
            pointer,
            button,
            start_at: at,
            start_time: now,
            last_at: at,
            dragging: false,
            holding: false,
            samples: vec![(now, at)],
        }
    }
}

#[derive(Debug, Clone)]
struct Pinch {
    first_pointer: Pointer,
    first_at: [f32; 2],
    second_pointer: Pointer,
    second_at: [f32; 2],
    prev_center: [f32; 2],
    prev_dist: f32,
}

/// A stateful translator from raw events to gestures.
#[derive(Debug, Clone)]
pub struct Gestures {
    settings: Settings,
    single: Option<Single>,
    pinch: Option<Pinch>,
    waiting: Vec<Pointer>,
    ignored: Vec<Pointer>,
}

impl Gestures {
    /// Creates a translator with the given settings.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            single: None,
            pinch: None,
            waiting: Vec::new(),
            ignored: Vec::new(),
        }
    }

    /// Feeds one raw event at the given time.
    pub fn feed(&mut self, now: Duration, raw: Raw, out: &mut Vec<Gesture>) {
        self.check_hold(now, out);
        match raw {
            Raw::Down {
                pointer,
                button,
                at,
            } => self.on_down(now, pointer, button, at, out),
            Raw::Move { pointer, at } => self.on_move(now, pointer, at, out),
            Raw::Up {
                pointer,
                button,
                at,
            } => self.on_up(now, pointer, button, at, out),
            Raw::Cancel { pointer } => self.on_cancel(pointer, out),
            Raw::Wheel { at, lines } => {
                if is_finite_point(at) && is_finite_point(lines) {
                    out.push(Gesture::Scroll { at, lines });
                }
            }
            Raw::FocusLost => self.on_focus_lost(out),
        }
    }

    /// Advances time without a raw event.
    pub fn tick(&mut self, now: Duration, out: &mut Vec<Gesture>) {
        self.check_hold(now, out);
    }

    fn check_hold(&mut self, now: Duration, out: &mut Vec<Gesture>) {
        let hold = self.settings.hold;
        if let Some(single) = self.single.as_mut() {
            let due = now.saturating_sub(single.start_time) >= hold;
            // A slow click is still a click, and a mouse has a second button.
            let holds = single.pointer.kind != PointerKind::Mouse;
            if due && holds && !single.dragging && !single.holding {
                single.holding = true;
                out.push(Gesture::HoldStart {
                    kind: single.pointer.kind,
                    at: single.start_at,
                });
            }
        }
    }

    fn single_pointer(&self) -> Option<Pointer> {
        self.single.as_ref().map(|single| single.pointer)
    }

    fn pinch_side(&self, pointer: Pointer) -> Option<bool> {
        match self.pinch.as_ref() {
            Some(pinch) if pointer == pinch.first_pointer => Some(true),
            Some(pinch) if pointer == pinch.second_pointer => Some(false),
            _ => None,
        }
    }

    fn forget_ignored(&mut self, pointer: Pointer) {
        self.ignored.retain(|held| *held != pointer);
    }

    fn drain_after_pinch(&mut self, other: Pointer) {
        if !self.waiting.contains(&other) {
            self.waiting.push(other);
        }
        let extras = std::mem::take(&mut self.ignored);
        for pointer in extras {
            if !self.waiting.contains(&pointer) {
                self.waiting.push(pointer);
            }
        }
    }

    fn on_down(
        &mut self,
        now: Duration,
        pointer: Pointer,
        button: Button,
        at: [f32; 2],
        out: &mut Vec<Gesture>,
    ) {
        if !is_finite_point(at) || self.ignored.contains(&pointer) {
            return;
        }
        if !self.waiting.is_empty() {
            if !self.waiting.contains(&pointer) {
                self.waiting.push(pointer);
            }
            return;
        }
        if self.pinch.is_some() {
            if self.pinch_side(pointer).is_none() {
                self.ignored.push(pointer);
            }
            return;
        }
        let Some(existing) = self.single_pointer() else {
            self.single = Some(Single::new(pointer, button, now, at));
            return;
        };
        if existing == pointer {
            let pressed_button = match self.single.as_ref() {
                Some(single) => single.button,
                None => return,
            };
            if existing.kind != PointerKind::Touch && button != pressed_button {
                return;
            }
            if let Some(old) = self.single.take() {
                push_phase_cancel(&old, out);
            }
            self.single = Some(Single::new(pointer, button, now, at));
            return;
        }
        if existing.kind == PointerKind::Touch && pointer.kind == PointerKind::Touch {
            if let Some(old) = self.single.take() {
                push_phase_cancel(&old, out);
                let center = midpoint(old.last_at, at);
                let dist = distance(old.last_at, at);
                self.pinch = Some(Pinch {
                    first_pointer: old.pointer,
                    first_at: old.last_at,
                    second_pointer: pointer,
                    second_at: at,
                    prev_center: center,
                    prev_dist: dist,
                });
                out.push(Gesture::PinchStart { center });
            }
            return;
        }
        self.ignored.push(pointer);
    }

    fn on_move(&mut self, now: Duration, pointer: Pointer, at: [f32; 2], out: &mut Vec<Gesture>) {
        if !is_finite_point(at) || !self.waiting.is_empty() {
            return;
        }
        if self.pinch.is_some() {
            let side = self.pinch_side(pointer);
            if let (Some(first), Some(pinch)) = (side, self.pinch.as_mut()) {
                pinch_step(pinch, first, at, out);
            }
            return;
        }
        if self.single.is_some() {
            let same = match self.single.as_ref() {
                Some(single) => single.pointer == pointer,
                None => false,
            };
            if same {
                let slop = self.settings.slop;
                if let Some(single) = self.single.as_mut() {
                    apply_position(single, now, at, slop, out, true);
                }
            }
            return;
        }
        if pointer.kind != PointerKind::Touch && !self.ignored.contains(&pointer) {
            out.push(Gesture::Hover { at });
        }
    }

    fn on_up(
        &mut self,
        now: Duration,
        pointer: Pointer,
        button: Button,
        at: [f32; 2],
        out: &mut Vec<Gesture>,
    ) {
        if self.pinch.is_some() {
            if let Some(first) = self.pinch_side(pointer) {
                if let Some(mut pinch) = self.pinch.take() {
                    let known = if first {
                        pinch.first_at
                    } else {
                        pinch.second_at
                    };
                    let effective = if is_finite_point(at) { at } else { known };
                    if effective != known {
                        pinch_step(&mut pinch, first, effective, out);
                    }
                    let other = if first {
                        pinch.second_pointer
                    } else {
                        pinch.first_pointer
                    };
                    out.push(Gesture::PinchEnd);
                    self.drain_after_pinch(other);
                }
            } else {
                self.forget_ignored(pointer);
            }
            return;
        }
        if !self.waiting.is_empty() {
            self.waiting.retain(|held| *held != pointer);
            return;
        }
        if self.single.is_some() {
            let Some(mut single) = self.single.take() else {
                return;
            };
            if single.pointer != pointer {
                self.forget_ignored(pointer);
                self.single = Some(single);
                return;
            }
            if single.button != button {
                self.single = Some(single);
                return;
            }
            let effective = if is_finite_point(at) {
                at
            } else {
                single.last_at
            };
            let slop = self.settings.slop;
            apply_position(&mut single, now, effective, slop, out, false);
            if single.holding {
                out.push(Gesture::HoldEnd);
            } else if single.dragging {
                let ending_velocity = velocity(&single.samples, now, effective);
                out.push(Gesture::DragEnd {
                    velocity: ending_velocity,
                });
            } else {
                out.push(Gesture::Tap {
                    kind: single.pointer.kind,
                    button: single.button,
                    at: single.start_at,
                });
            }
            return;
        }
        self.forget_ignored(pointer);
    }

    fn on_cancel(&mut self, pointer: Pointer, out: &mut Vec<Gesture>) {
        if self.pinch.is_some() {
            if let Some(first) = self.pinch_side(pointer) {
                if let Some(pinch) = self.pinch.take() {
                    let other = if first {
                        pinch.second_pointer
                    } else {
                        pinch.first_pointer
                    };
                    out.push(Gesture::PinchEnd);
                    self.drain_after_pinch(other);
                }
            } else {
                self.forget_ignored(pointer);
            }
            return;
        }
        if !self.waiting.is_empty() {
            self.waiting.retain(|held| *held != pointer);
            return;
        }
        if let Some(single) = self.single.take() {
            if single.pointer == pointer {
                push_phase_cancel(&single, out);
            } else {
                self.forget_ignored(pointer);
                self.single = Some(single);
            }
            return;
        }
        self.forget_ignored(pointer);
    }

    fn on_focus_lost(&mut self, out: &mut Vec<Gesture>) {
        if self.pinch.take().is_some() {
            out.push(Gesture::PinchEnd);
        } else if let Some(single) = self.single.take() {
            push_phase_cancel(&single, out);
        }
        self.waiting.clear();
        self.ignored.clear();
    }
}

fn push_phase_cancel(single: &Single, out: &mut Vec<Gesture>) {
    if single.dragging {
        out.push(Gesture::DragCancel);
    } else if single.holding {
        out.push(Gesture::HoldEnd);
    }
}

fn apply_position(
    single: &mut Single,
    now: Duration,
    at: [f32; 2],
    slop: f32,
    out: &mut Vec<Gesture>,
    always_drag: bool,
) {
    let previous = single.last_at;
    // Older ones have no part in the speed.
    let oldest = now.saturating_sub(SPEED_WINDOW);
    single.samples.retain(|(time, _)| *time >= oldest);
    single.samples.push((now, at));
    single.last_at = at;
    if single.holding {
        return;
    }
    if single.dragging {
        if always_drag || at != previous {
            out.push(Gesture::Drag {
                at,
                delta: sub(at, previous),
            });
        }
        return;
    }
    if distance(at, single.start_at) > slop {
        single.dragging = true;
        out.push(Gesture::DragStart {
            kind: single.pointer.kind,
            button: single.button,
            from: single.start_at,
        });
        out.push(Gesture::Drag {
            at,
            delta: sub(at, single.start_at),
        });
    }
}

fn pinch_step(pinch: &mut Pinch, first: bool, at: [f32; 2], out: &mut Vec<Gesture>) {
    if first {
        pinch.first_at = at;
    } else {
        pinch.second_at = at;
    }
    let center = midpoint(pinch.first_at, pinch.second_at);
    let delta = sub(center, pinch.prev_center);
    let dist = distance(pinch.first_at, pinch.second_at);
    let scale = pinch_scale(pinch.prev_dist, dist);
    pinch.prev_center = center;
    pinch.prev_dist = dist;
    out.push(Gesture::Pinch {
        center,
        delta,
        scale,
    });
}

fn velocity(samples: &[(Duration, [f32; 2])], now: Duration, end: [f32; 2]) -> [f32; 2] {
    let window_start = now.saturating_sub(SPEED_WINDOW);
    let recent = samples.iter().filter(|(time, _)| *time >= window_start);
    let Some((time, point)) = recent.min_by_key(|(time, _)| *time) else {
        return [0.0, 0.0];
    };
    let seconds = now.saturating_sub(*time).as_secs_f32();
    let speed = sub(end, *point).map(|way| way / seconds);
    // No time passed: there is no speed to speak of.
    if is_finite_point(speed) {
        speed
    } else {
        [0.0, 0.0]
    }
}

fn pinch_scale(previous: f32, current: f32) -> f32 {
    let scale = current / previous;
    // Fingers on one spot have no distance to compare with.
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn is_finite_point(point: [f32; 2]) -> bool {
    let [x, y] = point;
    x.is_finite() && y.is_finite()
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let [ax, ay] = a;
    let [bx, by] = b;
    [ax - bx, ay - by]
}

fn midpoint(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let [x, y] = a;
    let [dx, dy] = sub(b, a);
    [x + dx / 2.0, y + dy / 2.0]
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let [x, y] = sub(a, b);
    x.hypot(y)
}

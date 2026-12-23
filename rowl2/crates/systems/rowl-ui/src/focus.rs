//! What a pointer or a key leads to.

use rowl_frame::Rect;

use crate::page::Action;
use crate::page::{Page, Piece};
use crate::sheet::Kind;

/// Where to go from a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To the one on the left.
    Left,
    /// To the one on the right.
    Right,
    /// To the one above.
    Up,
    /// To the one below.
    Down,
    /// To the next one in the order of the screen. This way every button is reached.
    Next,
    /// To the one before.
    Back,
}

/// Seen so that the way always goes to the right: from, to, and both edges across.
fn turned(area: Rect, way: Way) -> [f32; 4] {
    let Rect { x, y, w, h } = area;
    match way {
        Way::Left => [-x - w, -x, y, y + h],
        Way::Up => [-y - h, -y, x, x + w],
        Way::Down => [y, y + h, x, x + w],
        Way::Right | Way::Next | Way::Back => [x, x + w, y, y + h],
    }
}

impl Page {
    /// What a slider does when a key moves it. `None` for all others, and for other keys.
    pub fn slide(&self, at: Option<usize>, way: Way) -> Option<Action> {
        let piece = self
            .pieces
            .get(at?)
            .filter(|it| it.kind == Kind::Slider && it.enabled);
        match way {
            Way::Left => piece?.step(false),
            Way::Right => piece?.step(true),
            Way::Up | Way::Down | Way::Next | Way::Back => None,
        }
    }

    /// What a slider does when its knob is put at a place.
    pub fn slide_to(&self, at: Option<usize>, x: f32) -> Option<Action> {
        let piece = self.pieces.get(at?)?;
        (piece.kind == Kind::Slider && piece.enabled)
            .then(|| piece.slide_to(x))
            .flatten()
    }

    /// The button at a place, the topmost one. It may be one that cannot be used.
    pub fn at(&self, place: [f32; 2]) -> Option<usize> {
        let hit = |piece: &Piece| {
            piece.kind.takes() && piece.seen().is_some_and(|area| area.contains(place))
        };
        self.pieces.iter().rposition(hit)
    }

    /// The button that a key leads to, from another one or, without one, from outside. `None` only
    /// when there is no button that can be used.
    pub fn go(&self, from: Option<usize>, way: Way) -> Option<usize> {
        let open = |at: &usize| self.pieces[*at].open();
        let all: Vec<usize> = (0..self.pieces.len()).filter(open).collect();
        let first = all.first().copied();
        let Some((from, start)) = from.and_then(|at| Some((at, self.pieces.get(at)?))) else {
            return if way == Way::Back {
                all.last().copied()
            } else {
                first
            };
        };
        match way {
            Way::Next => {
                let next = all.iter().find(|at| **at > from);
                return next.copied().or(first);
            }
            Way::Back => {
                let before = all.iter().rev().find(|at| **at < from);
                return before.or(all.last()).copied();
            }
            Way::Left | Way::Right | Way::Up | Way::Down => {}
        }
        let [near, far, low, high] = turned(start.area, way);
        let middle = f32::midpoint(near, far);
        // Ahead in the same row or column, around to its other end, or else ahead anywhere.
        let mut best: [Option<(f32, usize)>; 3] = [None; 3];
        for at in all.into_iter().filter(|at| *at != from) {
            let [n, f, l, h] = turned(self.pieces[at].area, way);
            let straight = l < high && h > low;
            let off = (f32::midpoint(l, h) - f32::midpoint(low, high)).abs();
            let (which, cost) = if n >= middle {
                let along = (n - far).max(0.0);
                if straight {
                    (0, along + off * 0.01)
                } else {
                    let aside = (l - high).max(low - h);
                    (2, along + aside * 3.0)
                }
            } else if straight && f32::midpoint(n, f) < middle {
                (1, n + off * 0.01)
            } else {
                continue;
            };
            if best[which].is_none_or(|(least, _)| cost < least) {
                best[which] = Some((cost, at));
            }
        }
        let found = best.into_iter().flatten().next().map(|(_, at)| at);
        found.or(if start.open() { Some(from) } else { first })
    }
}

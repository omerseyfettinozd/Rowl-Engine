//! Parts whose content is higher than they are.

use rowl_frame::Rect;

use crate::page::{Page, Piece};

/// How far the content of a piece is moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    /// So much of the content is above the piece.
    pub at: f32,
    /// The largest value of `at`: what of the content has no room.
    pub most: f32,
    /// It begins at the end of its content.
    pub(crate) end: bool,
    /// It was laid out before, so it stays where it is.
    pub(crate) known: bool,
}

/// The part of both. `None` when they do not meet.
fn both(a: Rect, b: Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (w, h) = (
        (a.x + a.w).min(b.x + b.w) - x,
        (a.y + a.h).min(b.y + b.h) - y,
    );
    (w > 0.0 && h > 0.0).then(|| Rect::new(x, y, w, h))
}

impl Piece {
    /// What can be seen of it. `None` when all of it is scrolled away.
    pub fn seen(&self) -> Option<Rect> {
        match self.clip {
            Some(clip) => both(self.area, clip),
            None => Some(self.area),
        }
    }
}

impl Page {
    /// The number of the first piece after a piece and all that is in it.
    pub fn end_of(&self, at: usize) -> usize {
        let rest = self.pieces.iter().skip(at + 1);
        let inside = rest.take_while(|piece| piece.parent.is_some_and(|parent| parent >= at));
        at + 1 + inside.count()
    }

    fn move_content(&mut self, at: usize, by: f32) {
        let end = self.end_of(at);
        for piece in &mut self.pieces[at + 1..end] {
            piece.area.y += by;
            piece.inner.y += by;
        }
    }

    fn clip(&mut self) {
        for at in 0..self.pieces.len() {
            let parent = self.pieces[at].parent.map(|parent| &self.pieces[parent]);
            let clip = parent.and_then(|parent| match (parent.scroll, parent.clip) {
                (Some(_), None) => Some(parent.area),
                // Nothing can be seen in what is not seen itself.
                (Some(_), Some(clip)) => Some(both(parent.area, clip).unwrap_or_default()),
                (None, clip) => clip,
            });
            self.pieces[at].clip = clip;
        }
    }

    /// Everything was laid out as if nothing were moved.
    pub(crate) fn place_scrolled(&mut self) {
        for at in 0..self.pieces.len() {
            let Some(mut scroll) = self.pieces[at].scroll else {
                continue;
            };
            let (area, inner) = (self.pieces[at].area, self.pieces[at].inner);
            let (mut top, mut bottom) = (inner.y, inner.y);
            let end = self.end_of(at);
            let mut next = at + 1;
            while next < end {
                let piece = &self.pieces[next];
                top = top.min(piece.area.y);
                bottom = bottom.max(piece.area.y + piece.area.h);
                // What has no room in a piece that scrolls too is its own affair.
                next = if piece.scroll.is_some() {
                    self.end_of(next)
                } else {
                    next + 1
                };
            }
            let was_at_end = scroll.known && scroll.end && scroll.at >= scroll.most;
            // Rounding must not make something scroll.
            let most = bottom - top - inner.h;
            scroll.most = if most > 0.5 { most } else { 0.0 };
            scroll.at = if was_at_end || (scroll.end && !scroll.known) {
                scroll.most
            } else {
                scroll.at.clamp(0.0, scroll.most)
            };
            // Before there is any room nothing is known.
            scroll.known = area.h > 0.0;
            self.pieces[at].scroll = Some(scroll);
            // Content that is centered or at the end would begin above, where nobody gets.
            let begin = if scroll.most > 0.0 {
                inner.y - top
            } else {
                0.0
            };
            self.move_content(at, begin - scroll.at);
        }
        self.clip();
    }

    /// Everything stays as far moved as it was in the page before this one.
    pub fn keep_scrolled(&mut self, before: &Self) {
        for old in before.pieces.iter().filter(|old| old.scroll.is_some()) {
            if let Some(at) = self.find(&old.key)
                && self.pieces[at].scroll.is_some()
            {
                self.pieces[at].scroll = old.scroll;
            }
        }
    }

    /// What begins at the end of its content is there again.
    pub fn show_ends(&mut self) {
        let scrolls = self.pieces.iter_mut().filter_map(|own| own.scroll.as_mut());
        for scroll in scrolls.filter(|scroll| scroll.end) {
            scroll.known = false;
        }
    }

    /// Moves the content of a piece up, or down when it is less than zero. Tells how far it went.
    pub fn scroll(&mut self, at: usize, by: f32) -> f32 {
        let piece = self.pieces.get_mut(at);
        let Some(scroll) = piece.and_then(|piece| piece.scroll.as_mut()) else {
            return 0.0;
        };
        if by.is_nan() {
            return 0.0;
        }
        let to = (scroll.at + by).clamp(0.0, scroll.most);
        let by = to - scroll.at;
        scroll.at = to;
        if by != 0.0 {
            self.move_content(at, -by);
            self.clip();
        }
        by
    }

    /// The innermost piece at a place whose content can go this way.
    pub fn scrolls_at(&self, place: [f32; 2], by: f32) -> Option<usize> {
        let hit = |piece: &Piece| {
            let can = piece.scroll.is_some_and(|scroll| {
                if by < 0.0 {
                    scroll.at > 0.0
                } else {
                    scroll.at < scroll.most
                }
            });
            can && piece.seen().is_some_and(|area| area.contains(place))
        };
        self.pieces.iter().rposition(hit)
    }

    /// What a key scrolls: what the chosen piece is in, or else the last one that can.
    pub fn scrolls_for(&self, chosen: Option<usize>) -> Option<usize> {
        let can = |piece: &Piece| piece.scroll.is_some_and(|scroll| scroll.most > 0.0);
        let mut around = chosen;
        while let Some(at) = around {
            let piece = self.pieces.get(at)?;
            if can(piece) {
                return Some(at);
            }
            around = piece.parent;
        }
        self.pieces.iter().rposition(can)
    }

    /// Whether something in a piece can be chosen.
    pub fn holds_buttons(&self, at: usize) -> bool {
        self.pieces[at + 1..self.end_of(at)].iter().any(Piece::open)
    }

    /// Scrolls until a piece can be seen.
    pub fn reveal(&mut self, at: usize) {
        let mut around = self.pieces.get(at).and_then(|piece| piece.parent);
        while let Some(parent) = around {
            let (area, room) = (self.pieces[at].area, self.pieces[parent].inner);
            let above = area.y - room.y;
            let below = area.y + area.h - room.y - room.h;
            // The beginning counts more when not all of it has room.
            if above < 0.0 {
                self.scroll(parent, above);
            } else if below > 0.0 {
                self.scroll(parent, below.min(above));
            }
            around = self.pieces[parent].parent;
        }
    }
}

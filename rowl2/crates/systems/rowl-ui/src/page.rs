use std::fmt;
use std::sync::Arc;

use rowl_frame::Rect;
use rowl_schema::Value;
use rowl_util::Id;
use taffy::{AvailableSpace, NodeId, Position, Size, TaffyTree};

use crate::Data;
use crate::layout::style;
use crate::scroll::Scroll;
use crate::sheet::{Kind, Part, Sheet, Test};

/// More parts than anybody can see. Lists in lists would soon be too many otherwise.
const MOST: usize = 10_000;

/// What a button asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    /// Such as `load`.
    pub name: String,
    /// More about it.
    pub with: Data,
}

/// Tells a piece from all others, also when the page is made again with other values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The part of the screen.
    pub part: Id,
    /// The entry of each list it is in, the outermost first.
    pub rows: Vec<usize>,
}

/// A part of a screen as it is now.
#[derive(Clone, Debug)]
pub struct Piece {
    /// Which one it is.
    pub key: Key,
    /// What it is.
    pub kind: Kind,
    /// The piece it is in.
    pub parent: Option<usize>,
    /// Its text as the author wrote it; see [`Page::value`] for the names in it.
    pub text: String,
    /// What it is called where its text does not tell, as the author wrote it.
    pub label: String,
    /// What happens when it is chosen.
    pub action: Option<Action>,
    /// Whether it can be used. What is in something that cannot be used cannot be either.
    pub enabled: bool,
    /// How the author wants it to look.
    pub look: Data,
    /// Where it is.
    pub area: Rect,
    /// Where its text goes: without the room that its layout keeps free along the edges.
    pub inner: Rect,
    /// Its content can be scrolled.
    pub scroll: Option<Scroll>,
    /// It is in something that scrolls, and cannot be seen outside of this.
    pub clip: Option<Rect>,
    scope: Option<usize>,
    layout: Arc<Data>,
}

impl Piece {
    /// Whether it can be chosen.
    pub fn open(&self) -> bool {
        self.kind.takes() && self.enabled
    }
}

/// An entry of a list, in an entry of the list around it.
#[derive(Clone, Debug)]
struct Scope {
    parent: Option<usize>,
    values: Data,
}

/// A screen with the values of one moment. The pieces are in the order in which they are drawn.
#[derive(Clone, Default)]
pub struct Page {
    /// Everything that is there.
    pub pieces: Vec<Piece>,
    data: Data,
    scopes: Vec<Scope>,
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page")
            .field("pieces", &self.pieces)
            .finish_non_exhaustive()
    }
}

/// Where a part is put.
#[derive(Clone)]
struct Place {
    parent: Option<usize>,
    scope: Option<usize>,
    rows: Vec<usize>,
    enabled: bool,
}

impl Page {
    fn look_up(&self, mut scope: Option<usize>, name: &str) -> Option<&Value> {
        while let Some(at) = scope.and_then(|scope| self.scopes.get(scope)) {
            if let Some(value) = at.values.get(name) {
                return Some(value);
            }
            scope = at.parent;
        }
        self.data.get(name)
    }

    /// The value of a name in a piece: that of its entry of a list, or else that of the page.
    pub fn value(&self, piece: &Piece, name: &str) -> Option<&Value> {
        self.look_up(piece.scope, name)
    }

    /// The piece with this key, if it is still there.
    pub fn find(&self, key: &Key) -> Option<usize> {
        self.pieces.iter().position(|piece| piece.key == *key)
    }

    fn holds(&self, test: &Test, scope: Option<usize>) -> bool {
        match test {
            Test::Always => true,
            Test::Never => false,
            // Such as a comparison with a value that is not there.
            Test::When(condition) => condition
                .holds(|name| self.look_up(scope, name))
                .unwrap_or(false),
        }
    }

    /// A text that is only `{name}` stands for the value of the name.
    fn resolve(&self, value: &Value, scope: Option<usize>) -> Value {
        if let Value::Text(text) = value
            && let Some(name) = text.strip_prefix('{').and_then(|it| it.strip_suffix('}'))
            && !name.is_empty()
            && !name.contains(['{', '}'])
        {
            let found = self.look_up(scope, name);
            return found.cloned().unwrap_or(Value::Null);
        }
        if let Value::Map(inner) = value {
            return Value::Map(self.resolve_all(inner, scope));
        }
        value.clone()
    }

    fn resolve_all(&self, values: &Data, scope: Option<usize>) -> Data {
        let values = values.iter();
        let values = values.map(|(name, value)| (name.clone(), self.resolve(value, scope)));
        values.collect()
    }

    /// Entries count even when nothing of them is shown.
    fn full(&self) -> bool {
        self.pieces.len() >= MOST || self.scopes.len() >= MOST
    }

    fn put(&mut self, part: &Part, place: &Place) {
        let Some(list) = &part.each else {
            return self.put_one(part, place);
        };
        if self.full() {
            return;
        }
        let Some(Value::List(rows)) = self.look_up(place.scope, list).cloned() else {
            return;
        };
        for (number, row) in rows.into_iter().enumerate() {
            if self.full() {
                return;
            }
            let mut values = match row {
                Value::Map(values) => values,
                // A list of plain values.
                value => Data::from([("value".to_owned(), value)]),
            };
            let count = Value::Int(number as i64 + 1);
            values.entry("number".to_owned()).or_insert(count);
            self.scopes.push(Scope {
                parent: place.scope,
                values,
            });
            let mut place = place.clone();
            place.scope = Some(self.scopes.len() - 1);
            place.rows.push(number);
            self.put_one(part, &place);
        }
    }

    fn put_one(&mut self, part: &Part, place: &Place) {
        if self.pieces.len() >= MOST || !self.holds(&part.when, place.scope) {
            return;
        }
        let enabled = place.enabled && self.holds(&part.enabled, place.scope);
        // What a meter shows stands where a slider has it.
        let has = !part.action.is_empty() || part.kind == Kind::Meter;
        let action = has.then(|| Action {
            name: part.action.clone(),
            with: self.resolve_all(&part.with, place.scope),
        });
        self.pieces.push(Piece {
            key: Key {
                part: part.id,
                rows: place.rows.clone(),
            },
            kind: part.kind,
            parent: place.parent,
            text: part.text.clone(),
            label: part.label.clone(),
            action,
            enabled,
            look: self.resolve_all(&part.look, place.scope),
            area: Rect::default(),
            inner: Rect::default(),
            scroll: part.scroll,
            clip: None,
            scope: place.scope,
            layout: Arc::clone(&part.layout),
        });
        let inside = Place {
            parent: Some(self.pieces.len() - 1),
            enabled,
            ..place.clone()
        };
        for child in &part.children {
            self.put(child, &inside);
        }
    }

    /// Finds out where everything is. `measure` tells how large the content of a piece is (by
    /// its number), its text or its picture, when it may be so wide; `None` when nothing keeps it.
    pub fn lay_out(
        &mut self,
        size: [f32; 2],
        mut measure: impl FnMut(&Self, usize, Option<f32>) -> [f32; 2],
    ) {
        let mut tree: TaffyTree<usize> = TaffyTree::new();
        // The parts keep their fractions; the letters in them have a place of their own anyway.
        tree.disable_rounding();
        let mut nodes: Vec<NodeId> = Vec::with_capacity(self.pieces.len());
        for (at, piece) in self.pieces.iter().enumerate() {
            // Whoever read the screen has heard what is wrong with it.
            let mut style = style(&piece.layout, &mut |_| {});
            if piece.parent.is_none() {
                style.size = size_of(size);
                // There is nothing around it that it could be moved in.
                style.position = Position::Relative;
                style.inset = taffy::Rect::auto();
            }
            // Neither can fail: every node is new, and its parent is there.
            let Ok(node) = tree.new_leaf_with_context(style, at) else {
                return;
            };
            if let Some(parent) = piece.parent {
                let _ = tree.add_child(nodes[parent], node);
            }
            nodes.push(node);
        }
        let Some(root) = nodes.first() else {
            return;
        };
        let space = Size {
            width: AvailableSpace::Definite(size[0]),
            height: AvailableSpace::Definite(size[1]),
        };
        let done = tree.compute_layout_with_measure(*root, space, |inputs, _, at, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, space| {
                    let Some(at) = at else {
                        return Size::ZERO;
                    };
                    if let (Some(width), Some(height)) = (known.width, known.height) {
                        return Size { width, height };
                    }
                    let room = known.width.or(match space.width {
                        AvailableSpace::Definite(width) => Some(width),
                        AvailableSpace::MinContent => Some(0.0),
                        AvailableSpace::MaxContent => None,
                    });
                    let [width, height] = measure(self, *at, room);
                    Size {
                        width: known.width.unwrap_or(width),
                        height: known.height.unwrap_or(height),
                    }
                },
            )
        });
        if done.is_err() {
            return;
        }
        for (at, node) in nodes.iter().enumerate() {
            let Ok(found) = tree.layout(*node) else {
                return;
            };
            let from = self.pieces[at]
                .parent
                .map(|parent| self.pieces[parent].area);
            let from = from.unwrap_or_default();
            let piece = &mut self.pieces[at];
            piece.area = Rect::new(
                from.x + found.location.x,
                from.y + found.location.y,
                found.size.width,
                found.size.height,
            );
            piece.inner = Rect::new(
                from.x + found.content_box_x(),
                from.y + found.content_box_y(),
                found.content_box_width().max(0.0),
                found.content_box_height().max(0.0),
            );
        }
        self.place_scrolled();
    }
}

fn size_of([width, height]: [f32; 2]) -> Size<taffy::Dimension> {
    Size {
        width: taffy::Dimension::length(width),
        height: taffy::Dimension::length(height),
    }
}

impl Sheet {
    /// What is on the screen with these values. Nothing has its place yet, see [`Page::lay_out`].
    pub fn page(&self, data: Data) -> Page {
        let mut page = Page {
            data,
            ..Page::default()
        };
        if let Some(root) = &self.root {
            let place = Place {
                parent: None,
                scope: None,
                rows: Vec::new(),
                enabled: true,
            };
            // A page has one root, so this one is not repeated.
            page.put_one(root, &place);
        }
        page
    }
}

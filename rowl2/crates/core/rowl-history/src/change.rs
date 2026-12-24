use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A text up to this size is written into the journal; what is longer or no text is kept beside it.
const MAX_INLINE: usize = 1 << 20;

/// The content of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Content {
    Text(String),
    /// The hash of what is kept somewhere else.
    Blob(String),
}

impl Content {
    pub(crate) fn of(bytes: &[u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(text) if bytes.len() <= MAX_INLINE => Self::Text(text.to_owned()),
            _ => Self::Blob(hash(bytes)),
        }
    }

    pub(crate) fn blob(&self) -> Option<&str> {
        match self {
            Self::Blob(hash) => Some(hash),
            Self::Text(_) => None,
        }
    }
}

pub(crate) fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// What happened to a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Edit {
    /// A piece of a text became another one.
    Piece { at: usize, old: String, new: String },
    /// It came, went, or has nothing to do with what it was before.
    Whole {
        old: Option<Content>,
        new: Option<Content>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Change {
    pub path: String,
    #[serde(flatten)]
    pub edit: Edit,
}

/// How long the same beginning of both is, in whole letters.
fn same_start(old: &str, new: &str) -> usize {
    let pairs = old.bytes().zip(new.bytes());
    let mut same = pairs.take_while(|(old, new)| old == new).count();
    // Letters begin at the same places in both as long as they are the same.
    while !old.is_char_boundary(same) {
        same -= 1;
    }
    same
}

fn same_end(old: &str, new: &str) -> usize {
    let pairs = old.bytes().rev().zip(new.bytes().rev());
    let mut same = pairs.take_while(|(old, new)| old == new).count();
    while !old.is_char_boundary(old.len() - same) {
        same -= 1;
    }
    same
}

impl Change {
    /// From one content of a file to another; `None` when both are the same.
    pub(crate) fn between(path: &str, old: Option<Content>, new: Option<Content>) -> Option<Self> {
        if old == new {
            return None;
        }
        let edit = match (&old, &new) {
            (Some(Content::Text(old)), Some(Content::Text(new))) => {
                let start = same_start(old, new);
                let (old, new) = (&old[start..], &new[start..]);
                let end = same_end(old, new);
                Edit::Piece {
                    at: start,
                    old: old[..old.len() - end].to_owned(),
                    new: new[..new.len() - end].to_owned(),
                }
            }
            _ => Edit::Whole { old, new },
        };
        let path = path.to_owned();
        Some(Self { path, edit })
    }

    /// The way back.
    pub(crate) fn back(&self) -> Self {
        let edit = match self.edit.clone() {
            Edit::Piece { at, old, new } => Edit::Piece {
                at,
                old: new,
                new: old,
            },
            Edit::Whole { old, new } => Edit::Whole { old: new, new: old },
        };
        Self {
            path: self.path.clone(),
            edit,
        }
    }

    /// The file after it; `Err` when the file is not what it was made for.
    pub(crate) fn apply(&self, now: Option<&Content>) -> Result<Option<Content>, ()> {
        match &self.edit {
            Edit::Whole { old, new } if old.as_ref() == now => Ok(new.clone()),
            Edit::Piece { at, old, new } => {
                let Some(Content::Text(text)) = now else {
                    return Err(());
                };
                let rest = text.get(*at..).and_then(|rest| rest.strip_prefix(&**old));
                let rest = rest.ok_or(())?;
                let whole = [&text[..*at], new, rest].concat();
                Ok(Some(match whole.len() <= MAX_INLINE {
                    true => Content::Text(whole),
                    false => return Err(()),
                }))
            }
            Edit::Whole { .. } => Err(()),
        }
    }
}

/// Files by path, as far as they matter.
pub(crate) type Contents = BTreeMap<String, Content>;

/// All of `changes`, or nothing when one of them does not fit.
pub(crate) fn apply_all(files: &mut Contents, changes: &[Change]) -> Result<(), String> {
    for change in changes {
        let new = change.apply(files.get(&change.path));
        match new.map_err(|()| change.path.clone())? {
            Some(new) => files.insert(change.path.clone(), new),
            None => files.remove(&change.path),
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Option<Content> {
        Some(Content::Text(text.to_owned()))
    }

    #[test]
    fn only_what_differs_is_kept_and_whole_letters_stay_whole() {
        for (old, new, at, out, into) in [
            ("abcd", "abXd", 2, "c", "X"),
            ("abcd", "abcd!", 4, "", "!"),
            ("aa", "aaa", 2, "", "a"),
            ("aaa", "aa", 2, "a", ""),
            // Both have the same first byte, and the same last one.
            ("aéb", "aèb", 1, "é", "è"),
            ("é", "\u{a9}", 0, "é", "\u{a9}"),
            ("", "x", 0, "", "x"),
        ] {
            let change = Change::between("f", text(old), text(new)).unwrap();
            let (out, into) = (out.to_owned(), into.to_owned());
            let edit = Edit::Piece {
                at,
                old: out,
                new: into,
            };
            assert_eq!(change.edit, edit, "{old} {new}");
            assert_eq!(change.apply(text(old).as_ref()), Ok(text(new)));
            assert_eq!(change.back().apply(text(new).as_ref()), Ok(text(old)));
        }
        assert_eq!(Change::between("f", text("a"), text("a")), None);
    }

    #[test]
    fn a_change_only_fits_what_it_was_made_for() {
        let change = Change::between("f", text("one two"), text("one three")).unwrap();
        assert_eq!(change.apply(text("one ten").as_ref()), Err(()));
        assert_eq!(change.apply(text("on").as_ref()), Err(()));
        assert_eq!(change.apply(None), Err(()));
        let gone = Change::between("f", text("a"), None).unwrap();
        assert_eq!(gone.apply(text("a").as_ref()), Ok(None));
        assert_eq!(gone.apply(text("b").as_ref()), Err(()));
        assert_eq!(gone.back().apply(None), Ok(text("a")));
    }

    #[test]
    fn what_is_no_text_is_kept_elsewhere() {
        assert_eq!(Content::of(b"a"), Content::Text("a".to_owned()));
        let blob = Content::of(&[0xff, 0]);
        assert_eq!(blob.blob(), Some(&*hash(&[0xff, 0])));
        assert!(Content::of(&vec![b'a'; MAX_INLINE + 1]).blob().is_some());
    }
}

//! The fonts that a project brings.

use std::fmt;
use std::sync::Arc;

use rowl_game::Files;
use rowl_text::{DEFAULT_FONT, Typesetter};

/// Its name and the content of its file.
type Font = (String, Arc<[u8]>);

/// The fonts of a game. Copies share them.
#[derive(Clone, Default)]
pub struct Fonts {
    /// By their paths in `assets/fonts` without their endings.
    files: Vec<Font>,
    /// The one for texts that do not ask for another.
    default: Option<String>,
}

impl fmt::Debug for Fonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.files.iter().map(|(name, _)| name);
        f.debug_list().entries(names).finish()
    }
}

impl PartialEq for Fonts {
    fn eq(&self, other: &Self) -> bool {
        // This is asked all the time, and mostly about the same files.
        let same = |(one, two): (&Font, &Font)| {
            one.0 == two.0 && (Arc::ptr_eq(&one.1, &two.1) || one.1 == two.1)
        };
        self.default == other.default
            && self.files.len() == other.files.len()
            && self.files.iter().zip(&other.files).all(same)
    }
}

impl Eq for Fonts {}

impl Fonts {
    pub(crate) fn read(files: &Files, default: Option<String>) -> Self {
        let mut fonts: Vec<Font> = Vec::new();
        for path in files.fonts() {
            let path = path.as_str();
            let file = path.strip_prefix("assets/").unwrap_or(path);
            let name = file.strip_prefix("fonts/").unwrap_or(file);
            let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
            if fonts.iter().any(|(known, _)| known == name) || name == "Default" {
                tracing::warn!("{path} is not used: there is already a font {name}");
                continue;
            }
            match files.asset(file) {
                Ok(file) => fonts.push((name.to_owned(), file.into())),
                Err(error) => tracing::warn!("{path} cannot be read: {error}"),
            }
        }
        Self {
            files: fonts,
            default,
        }
    }

    /// Something that lays out texts with them.
    pub(crate) fn setter(&self, first_texture: u64) -> Typesetter {
        let mut setter = Typesetter::new(first_texture);
        let mut default = None;
        for (name, file) in &self.files {
            match setter.add_font(Arc::clone(file)) {
                Ok(families) => {
                    // A file with several families has them by their own names, too.
                    let asked = |family: &&String| self.default.as_ref() == Some(*family);
                    let named = families.iter().find(asked).cloned();
                    let Some(first) = families.into_iter().next() else {
                        continue;
                    };
                    if self.default.as_ref() == Some(name) {
                        default = Some(first.clone());
                    }
                    default = default.or(named);
                    setter.name_font(name, first);
                }
                Err(error) => tracing::warn!("{name}: {error}"),
            }
        }
        match (default, &self.default) {
            // Whoever asks for nothing gets this one. Letters it lacks still come from the others.
            (Some(family), _) => setter.name_font(DEFAULT_FONT, family),
            (None, Some(name)) => tracing::warn!("no file in assets/fonts gives the font {name}"),
            (None, None) => {}
        }
        setter
    }
}

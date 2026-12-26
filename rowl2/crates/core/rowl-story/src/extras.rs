use rowl_schema::{GalleryPicture, ProjectFile, ProjectSet, Track};
use rowl_util::Id;

use crate::book::StoryBook;
use crate::condition::Condition;
use crate::goals::{GoalProblem, condition};
use crate::story::Story;

/// What an extra is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtraKind {
    /// An entry of the gallery.
    Picture,
    /// An entry of the music room.
    Track,
}

impl ExtraKind {
    /// Its name in events.
    pub fn name(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Track => "track",
        }
    }
}

/// How an extra opens for the player.
#[derive(Clone, Debug)]
pub enum Opens {
    /// It was never closed.
    Always,
    /// When a condition is met.
    When(Condition),
    /// When one of its files was seen or heard in the story.
    Met,
    /// Its condition cannot be read, so it never does.
    Never,
}

/// Something that the player can come back to outside the story.
#[derive(Clone, Debug)]
pub struct Extra {
    /// Its id.
    pub id: Id,
    /// What it is.
    pub kind: ExtraKind,
    /// Its name as the author wrote it.
    pub name: String,
    /// Its images, or its music.
    pub assets: Vec<String>,
    /// How it opens.
    pub opens: Opens,
}

/// The gallery and the music room of a game, ready to be looked at again and again.
#[derive(Clone, Debug, Default)]
pub struct Extras {
    pictures: Vec<GalleryPicture>,
    tracks: Vec<Track>,
    all: Vec<Extra>,
    problems: Vec<GoalProblem>,
}

impl Extras {
    /// Reads them from a project whose story is `book`, those of its mods among them.
    pub fn new(project: &ProjectSet, book: &StoryBook) -> Self {
        let mut extras = Self::default();
        for (_, file) in project.files() {
            match file {
                ProjectFile::Gallery(all) => extras.pictures.extend(all.pictures.iter().cloned()),
                ProjectFile::MusicRoom(all) => extras.tracks.extend(all.tracks.iter().cloned()),
                _ => {}
            }
        }
        let Self {
            pictures,
            tracks,
            all,
            problems,
        } = &mut extras;
        for own in pictures {
            let images = own.images.iter().filter(|image| !image.is_empty());
            let opens = opens(own.id, own.always, own.when.as_deref(), book, problems);
            all.push(Extra {
                id: own.id,
                kind: ExtraKind::Picture,
                name: own.name.clone(),
                assets: images.cloned().collect(),
                opens,
            });
        }
        for own in tracks {
            let track = Some(own.track.clone()).filter(|track| !track.is_empty());
            let opens = opens(own.id, own.always, own.when.as_deref(), book, problems);
            all.push(Extra {
                id: own.id,
                kind: ExtraKind::Track,
                name: own.name.clone(),
                assets: track.into_iter().collect(),
                opens,
            });
        }
        // With nothing in it there is nothing to see or to hear.
        let empty = all.iter().filter(|own| own.assets.is_empty());
        problems.extend(empty.map(|own| GoalProblem {
            id: own.id,
            field: match own.kind {
                ExtraKind::Picture => "images",
                ExtraKind::Track => "track",
            },
            error: None,
        }));
        extras
    }

    /// The entries of the gallery, in the order of the file.
    pub fn pictures(&self) -> &[GalleryPicture] {
        &self.pictures
    }

    /// The entries of the music room, in the order of the file.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// All of them.
    pub fn all(&self) -> &[Extra] {
        &self.all
    }

    /// The one with this id.
    pub fn get(&self, id: Id) -> Option<&Extra> {
        self.all.iter().find(|own| own.id == id)
    }

    /// What does not work.
    pub fn problems(&self) -> &[GoalProblem] {
        &self.problems
    }

    /// Those whose condition is met with the story as it stands.
    pub fn reached(&self, story: &Story) -> impl Iterator<Item = &Extra> {
        self.all.iter().filter(|own| match &own.opens {
            Opens::When(when) => when.holds(|name| story.variable(name)).unwrap_or(false),
            Opens::Always | Opens::Met | Opens::Never => false,
        })
    }

    /// Those that open because this file was seen or heard.
    pub fn met(&self, asset: &str) -> impl Iterator<Item = &Extra> {
        let met = self.all.iter();
        met.filter(move |own| {
            matches!(own.opens, Opens::Met) && own.assets.iter().any(|own| own == asset)
        })
    }
}

fn opens(
    id: Id,
    always: bool,
    when: Option<&str>,
    book: &StoryBook,
    problems: &mut Vec<GoalProblem>,
) -> Opens {
    if always {
        return Opens::Always;
    }
    let before = problems.len();
    match condition(id, "when", when, book, problems) {
        _ if problems.len() > before => Opens::Never,
        Some(when) => Opens::When(when),
        None => Opens::Met,
    }
}

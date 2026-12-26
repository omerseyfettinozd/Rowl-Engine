use rowl_schema::{Chapter, Ending, GalleryPicture, ProjectFile, ProjectSet, Track};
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
    /// An end of the story.
    Ending,
    /// A chapter that the player can choose.
    Chapter,
}

impl ExtraKind {
    /// Its name in events.
    pub fn name(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Track => "track",
            Self::Ending => "ending",
            Self::Chapter => "chapter",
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
    /// When one of its files was seen or heard in the story, or the story came to its scene.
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
    /// Where the story begins when the player chooses it, if it can.
    pub scene: Option<Id>,
    /// How it opens.
    pub opens: Opens,
}

/// The gallery, the music room, the ends and the chapters of a game, ready to be looked at again and again.
#[derive(Clone, Debug, Default)]
pub struct Extras {
    pictures: Vec<GalleryPicture>,
    tracks: Vec<Track>,
    endings: Vec<Ending>,
    chapters: Vec<Chapter>,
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
                ProjectFile::Endings(all) => extras.endings.extend(all.endings.iter().cloned()),
                ProjectFile::Chapter(own) if own.selectable => extras.chapters.push(own.clone()),
                _ => {}
            }
        }
        extras.chapters.sort_by_key(|own| own.order);
        let Self {
            pictures,
            tracks,
            endings,
            chapters,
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
                scene: None,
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
                scene: None,
                opens,
            });
        }
        let there = |scene: Option<Id>| scene.filter(|scene| book.scene(*scene).is_some());
        for own in endings {
            let opens = opens(own.id, false, own.when.as_deref(), book, problems);
            all.push(Extra {
                id: own.id,
                kind: ExtraKind::Ending,
                name: own.name.clone(),
                assets: Vec::new(),
                scene: there(own.scene),
                opens,
            });
        }
        for own in chapters {
            let opens = opens(own.id, own.always, own.when.as_deref(), book, problems);
            all.push(Extra {
                id: own.id,
                kind: ExtraKind::Chapter,
                name: own.title.clone(),
                assets: Vec::new(),
                scene: there(own.start_scene),
                opens,
            });
        }
        // With nothing in it there is nothing to see or to hear, and nowhere to go.
        let empty = all.iter().filter(|own| match own.kind {
            ExtraKind::Picture | ExtraKind::Track => own.assets.is_empty(),
            ExtraKind::Ending => own.scene.is_none() && matches!(own.opens, Opens::Met),
            ExtraKind::Chapter => own.scene.is_none(),
        });
        problems.extend(empty.map(|own| GoalProblem {
            id: own.id,
            field: match own.kind {
                ExtraKind::Picture => "images",
                ExtraKind::Track => "track",
                ExtraKind::Ending => "scene",
                ExtraKind::Chapter => "start_scene",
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

    /// The ends of the story, in the order of the file.
    pub fn endings(&self) -> &[Ending] {
        &self.endings
    }

    /// The chapters that the player can choose, in their order.
    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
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

    /// Those whose condition is met with the story as it stands, or to whose place it came.
    pub fn reached(&self, story: &Story) -> impl Iterator<Item = &Extra> {
        let here = story.scene();
        self.all.iter().filter(move |own| match &own.opens {
            Opens::When(when) => when.holds(|name| story.variable(name)).unwrap_or(false),
            Opens::Met => match own.kind {
                ExtraKind::Ending => here.is_some_and(|here| own.scene == Some(here.id)),
                ExtraKind::Chapter => {
                    // Its first scene may lie in another one.
                    here.is_some_and(|here| own.id == here.chapter || own.scene == Some(here.id))
                }
                ExtraKind::Picture | ExtraKind::Track => false,
            },
            Opens::Always | Opens::Never => false,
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

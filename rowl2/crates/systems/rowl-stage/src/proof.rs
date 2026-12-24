//! Reads every text of a story in every language, for mistakes that only show on the screen.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use rowl_audio::Silence;
use rowl_game::{Files, GameError};
use rowl_platform::MemoryStorage;
use rowl_schema::ProjectFile;
use rowl_story::StoryScene;
use rowl_text::{Look, Markup, Problem};
use rowl_util::Id;

use crate::panel::{Read, fields, teller};
use crate::play::{Play, Setup};
use crate::talk::component;

/// The letters of a text that is only read here.
const LETTERS: u64 = 4 << 32;
/// Where a line breaks does not matter here.
const WIDTH: f32 = 1e6;

/// A text that will not look as it was meant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextProblem {
    /// The scene it is in, or the first of them; `None` for a name that is said everywhere.
    pub scene: Option<Id>,
    /// Which text of it, when the author gave it an id.
    pub text: Option<Id>,
    /// Such as `tr`; empty when the project does not say.
    pub language: String,
    /// What is wrong.
    pub what: Mistake,
}

/// What is wrong with a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mistake {
    /// This piece of it is no tag as it stands, or nothing the story knows.
    Tag(Problem, String),
    /// No font has these letters; a box is seen for each. Told once for a language.
    Letters(BTreeSet<char>),
}

impl fmt::Display for TextProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.what {
            Mistake::Tag(problem, piece) => {
                let why = match problem {
                    Problem::Unknown => "there is no such tag",
                    Problem::Unterminated => "the tag has no >",
                    Problem::Malformed => "this cannot be read as a tag",
                    Problem::Value => "the value of the tag is missing or wrong",
                    Problem::Stray => "this closes what is not open",
                    Problem::Unclosed => "the tag is never closed",
                    Problem::Variable => "there is no such variable",
                    Problem::TooLong => "the text is too long for tags",
                };
                write!(f, "{piece}: {why}")?;
            }
            Mistake::Letters(letters) => {
                let letters: Vec<String> = letters.iter().map(char::to_string).collect();
                let letters = letters.join(" ");
                write!(f, "no font has {letters}; put one in assets/fonts")?;
            }
        }
        match self.language.as_str() {
            "" => Ok(()),
            language => write!(f, " ({language})"),
        }
    }
}

/// The start of a text, for a message.
fn short(text: &str) -> String {
    let mut start: String = text.chars().take(60).collect();
    if start.len() < text.len() {
        start.push('…');
    }
    start
}

/// The texts of a scene: which one, and what the author wrote.
fn texts(scene: &StoryScene) -> Vec<(Option<Id>, &str)> {
    let mut texts = Vec::new();
    for line in &scene.lines {
        let data = Read(component(scene, line.component).map(|(data, _)| data));
        texts.push((
            line.id,
            fields(data.list("lines").get(line.index)).text("text"),
        ));
    }
    if let Some(choice) = &scene.choice {
        let data = Read(component(scene, choice.component).map(|(data, _)| data));
        texts.push((data.id("prompt_content_id"), data.text("prompt")));
        for option in data.list("options") {
            let option = fields(Some(option));
            texts.push((option.id("content_id"), option.text("text")));
            texts.push((
                option.id("locked_hint_content_id"),
                option.text("locked_hint"),
            ));
        }
    }
    texts
}

/// Who speaks in a scene, as far as a line or its box tells.
fn speakers(scene: &StoryScene) -> Vec<(Option<Id>, &str)> {
    let speaker = |line: &rowl_story::Line| {
        let data = Read(component(scene, line.component).map(|(data, _)| data));
        (line.id, teller(&data, line.index).text("speaker"))
    };
    scene.lines.iter().map(speaker).collect()
}

/// Reads all lines, options and names of a project in all of its languages.
pub fn proofread(files: &Files) -> Result<Vec<TextProblem>, GameError> {
    let play = Play::open(Setup {
        files: files.clone(),
        saves: Arc::new(MemoryStorage::default()),
        store: None,
        mods: None,
        device: Id::new_v7(),
        scene: None,
        languages: Vec::new(),
        speaker: Box::new(|_| Box::new(Silence)),
    })?;
    Ok(proofread_play(&play))
}

/// The same for a story that is open already.
pub fn proofread_play(play: &Play) -> Vec<TextProblem> {
    let mut setter = play.fonts().setter(LETTERS);
    let look = Look::default();
    let value = |name: &str| play.variable(name);
    let mut languages: Vec<&str> = play.languages().all().map(|(tag, _)| tag).collect();
    if languages.is_empty() {
        languages.push("");
    }
    let mut problems: Vec<TextProblem> = Vec::new();
    for language in languages {
        let catalog = play.languages().catalog(language);
        let (mut lost, mut first) = (BTreeSet::new(), None);
        let mut read = |scene: Option<Id>, id: Option<Id>, text: &str, is_name: bool| {
            let markup = Markup::with_variables(text, value);
            for wrong in &markup.warnings {
                let piece = short(text.get(wrong.at.clone()).unwrap_or(text));
                let problem = TextProblem {
                    scene,
                    text: id,
                    language: language.to_owned(),
                    what: Mistake::Tag(wrong.problem, piece),
                };
                // The name of who speaks stands at every line.
                let known = |one: &TextProblem| {
                    (is_name || one.text == id)
                        && (one.scene, &one.language, &one.what)
                            == (scene, &problem.language, &problem.what)
                };
                if !problems.iter().any(known) {
                    problems.push(problem);
                }
            }
            let missing = setter.lay_out(&markup, &look, WIDTH).missing;
            if !missing.is_empty() {
                first.get_or_insert((scene, id));
            }
            lost.extend(missing);
        };
        let scenes = play
            .story()
            .into_iter()
            .flat_map(|story| story.book().scenes());
        for scene in scenes {
            let place = Some(scene.id);
            for (id, own) in texts(scene) {
                read(place, id, &catalog.text(id, own, &value), false);
            }
            for (id, own) in speakers(scene) {
                let translated = catalog.speaker(id, &value);
                read(place, id, &translated.unwrap_or(own.into()), true);
            }
        }
        for (_, file) in play.project().files() {
            if let ProjectFile::Character(known) = file {
                read(
                    None,
                    Some(known.id),
                    &catalog.text(Some(known.id), &known.name, &value),
                    true,
                );
            }
        }
        if let Some((scene, text)) = first {
            problems.push(TextProblem {
                scene,
                text,
                language: language.to_owned(),
                what: Mistake::Letters(lost),
            });
        }
    }
    problems
}

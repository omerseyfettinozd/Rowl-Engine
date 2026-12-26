use rowl_schema::{Achievement, ProjectFile, ProjectSet, Value};
use rowl_util::Id;

use crate::book::StoryBook;
use crate::condition::{Condition, EvalError};
use crate::problem::StoryError;
use crate::story::Story;

/// Something that keeps an achievement, or another extra, from working.
#[derive(Clone, Debug, PartialEq)]
pub struct GoalProblem {
    /// The achievement or the other extra.
    pub id: Id,
    /// `when` or `progress`.
    pub field: &'static str,
    /// `None` if there is nothing that could ever open it.
    pub error: Option<StoryError>,
}

#[derive(Clone, Debug)]
struct Goal {
    own: Achievement,
    when: Option<Condition>,
    progress: Option<Condition>,
    /// Something of it cannot be read, so nobody gets there.
    broken: bool,
}

/// The achievements of a game, ready to be looked at again and again.
#[derive(Clone, Debug, Default)]
pub struct Goals {
    goals: Vec<Goal>,
    problems: Vec<GoalProblem>,
}

fn number(value: &Value) -> f64 {
    match value {
        Value::Int(number) => *number as f64,
        Value::UInt(number) => *number as f64,
        Value::Float(number) if number.is_finite() => *number,
        Value::Bool(true) => 1.0,
        Value::List(all) => all.len() as f64,
        Value::Map(all) => all.len() as f64,
        _ => 0.0,
    }
}

/// Reads a condition of an extra, if there is one, and tells what is wrong with it.
pub(crate) fn condition(
    id: Id,
    field: &'static str,
    source: Option<&str>,
    book: &StoryBook,
    problems: &mut Vec<GoalProblem>,
) -> Option<Condition> {
    let source = source?.trim();
    if source.is_empty() {
        return None;
    }
    let mut report = |error| {
        let error = Some(error);
        problems.push(GoalProblem { id, field, error });
    };
    let condition = Condition::parse(source)
        .map_err(|error| report(StoryError::Condition(error)))
        .ok()?;
    for name in condition.variables() {
        if !book.knows(name) {
            let error = EvalError::UnknownVariable(name.to_owned());
            report(StoryError::Eval(error));
        }
    }
    Some(condition)
}

impl Goals {
    /// Reads the achievements of a project whose story is `book`.
    pub fn new(project: &ProjectSet, book: &StoryBook) -> Self {
        let mut goals = Self::default();
        let all = project.files().filter_map(|(_, file)| match file {
            ProjectFile::Achievements(all) => Some(&all.achievements),
            _ => None,
        });
        for own in all.flatten() {
            goals.read(own, book);
        }
        goals
    }

    fn read(&mut self, own: &Achievement, book: &StoryBook) {
        let before = self.problems.len();
        let mut condition = |field, source: &Option<String>| {
            condition(own.id, field, source.as_deref(), book, &mut self.problems)
        };
        let when = condition("when", &own.when);
        let progress = condition("progress", &own.progress);
        let broken = self.problems.len() > before;
        if when.is_none() && progress.is_none() && !broken {
            self.problems.push(GoalProblem {
                id: own.id,
                field: "when",
                error: None,
            });
        }
        self.goals.push(Goal {
            own: own.clone(),
            when,
            progress,
            broken,
        });
    }

    /// What does not work, in the order of the achievements.
    pub fn problems(&self) -> &[GoalProblem] {
        &self.problems
    }

    /// The achievements, in the order of the file.
    pub fn all(&self) -> impl ExactSizeIterator<Item = &Achievement> {
        self.goals.iter().map(|goal| &goal.own)
    }

    /// How far the player is with each that counts something: from 0 to its target.
    pub fn progress(&self, story: &Story) -> impl Iterator<Item = (Id, f64)> {
        let counted = self.goals.iter().filter(|goal| !goal.broken);
        counted.filter_map(|goal| {
            let target = goal.own.target.max(0.0);
            Some((goal.own.id, goal.count(story)?.clamp(0.0, target)))
        })
    }

    /// The achievements the player has got to with the story as it stands.
    pub fn reached(&self, story: &Story) -> impl Iterator<Item = &Achievement> {
        let reached = self.goals.iter().filter(|goal| goal.reached(story));
        reached.map(|goal| &goal.own)
    }
}

impl Goal {
    fn count(&self, story: &Story) -> Option<f64> {
        let value = self.progress.as_ref()?.value(|name| story.variable(name));
        // Something that has no value yet is nothing so far.
        Some(value.as_ref().map_or(0.0, number))
    }

    fn reached(&self, story: &Story) -> bool {
        if self.broken || self.when.is_none() && self.progress.is_none() {
            return false;
        }
        let when = self.when.as_ref();
        let holds =
            when.is_none_or(|when| when.holds(|name| story.variable(name)).unwrap_or(false));
        holds
            && self
                .count(story)
                .is_none_or(|count| count >= self.own.target)
    }
}

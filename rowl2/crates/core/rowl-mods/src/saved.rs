use semver::Version;

/// A mod that a save was made with.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Used {
    /// Its id.
    pub id: String,
    /// Its version, as it was written.
    pub version: String,
}

/// What is different from when a save was made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    /// The mod is off or gone. What it brought is left out.
    Gone(Used),
    /// The first number of its version is another one, so its author says that saves have to care.
    Other {
        /// As it was.
        was: Used,
        /// The version now.
        now: String,
    },
    /// It was not there then, so everything of it is as in a new game.
    New(Used),
}

/// Compares the mods of a save with those that are loaded now.
pub fn changes(saved: &[Used], now: &[Used]) -> Vec<Change> {
    let gone = saved.iter().filter_map(|was| {
        let Some(one) = now.iter().find(|one| one.id == was.id) else {
            return Some(Change::Gone(was.clone()));
        };
        let first = |text: &str| Version::parse(text).ok().map(|version| version.major);
        // A version that cannot be read is another one as soon as the text is.
        let same = one.version == was.version
            || first(&was.version).is_some_and(|major| first(&one.version) == Some(major));
        (!same).then(|| Change::Other {
            was: was.clone(),
            now: one.version.clone(),
        })
    });
    let new = now
        .iter()
        .filter(|one| saved.iter().all(|was| was.id != one.id));
    gone.chain(new.cloned().map(Change::New)).collect()
}

use rowl_schema::SavedMod;
use semver::Version;

/// What is different from when a save was made.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The mod is off or gone. What it brought is left out.
    Gone(SavedMod),
    /// The first number of its version is another one, so its author says that saves have to care.
    Other {
        /// As it was.
        was: SavedMod,
        /// The version now.
        now: String,
    },
    /// It was not there then, so everything of it is as in a new game.
    New(SavedMod),
}

/// Compares the mods of a save with those that are loaded now.
pub fn changes(saved: &[SavedMod], now: &[SavedMod]) -> Vec<Change> {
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

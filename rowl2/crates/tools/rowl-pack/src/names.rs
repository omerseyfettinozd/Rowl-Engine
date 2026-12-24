//! What a game is called outside of itself: as a file, and on a phone.

use rowl_schema::Project;

/// The name of the game as one that every system takes for a file.
pub fn file_name(name: &str) -> String {
    let good = |letter: char| match letter {
        '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
        letter if letter.is_control() => '_',
        letter => letter,
    };
    let name: String = name.chars().map(good).take(80).collect();
    let name = name.trim_matches(|letter: char| letter.is_whitespace() || letter == '.');
    // Windows keeps these for itself, with any ending.
    let first = name.split('.').next().unwrap_or_default().trim_end();
    let first = first.to_ascii_uppercase();
    let device = matches!(&*first, "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|start| {
            let rest = first.strip_prefix(start);
            rest.is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
        });
    match name {
        "" => "game".to_owned(),
        _ if device => format!("_{name}"),
        _ => name.to_owned(),
    }
}

/// Whether phones take this for the name of a program: `com.example.game`.
pub fn is_app_id(id: &str) -> bool {
    let good = |part: &str| {
        part.starts_with(|letter: char| letter.is_ascii_alphabetic())
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    id.len() <= 150 && id.contains('.') && id.split('.').all(good)
}

/// What phones know this game by.
pub fn app_id(project: &Project) -> String {
    let own = project.app_id.clone();
    own.unwrap_or_else(|| {
        let id = project.id.to_string();
        // The end of the id is where two games surely differ.
        let last = id.rsplit('-').next().unwrap_or_default();
        format!("rowl.game.g{last}")
    })
}

/// A number that grows with the version: `1.2.3` is 1002003. Parts beyond 999 and words count as
/// far as they can.
pub fn version_number(version: &str) -> u32 {
    let mut parts = version.split('.').map(|part| {
        let digits = part.trim_start_matches(|letter: char| !letter.is_ascii_digit());
        let digits = digits.split(|letter: char| !letter.is_ascii_digit()).next();
        match digits.unwrap_or_default() {
            "" => 0,
            // One that is too large is still larger than the others.
            digits => digits.parse::<u32>().unwrap_or(u32::MAX),
        }
    });
    let mut part = |most: u32| parts.next().unwrap_or(0).min(most);
    // Google Play takes no more than 2100000000.
    (part(2099) * 1_000_000 + part(999) * 1000 + part(999)).max(1)
}

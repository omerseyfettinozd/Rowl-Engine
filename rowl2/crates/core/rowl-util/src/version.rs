//! Which of two versions is newer.

/// A version in a form that grows as people count: 1.10 is newer than 1.9, and 2.0 is newer than
/// its betas.
pub fn version_order(version: &str) -> impl Ord + std::fmt::Debug + use<> {
    const BEFORE: [&str; 5] = ["alpha", "beta", "dev", "pre", "rc"];
    let version = version.to_lowercase();
    let words = version.split(|sign: char| !sign.is_alphabetic());
    let begins = |word: &str| BEFORE.into_iter().find(|before| word.starts_with(before));
    let before = words
        .filter_map(begins)
        .filter_map(|word| version.find(word))
        .min();
    let (own, rest) = version.split_at(before.unwrap_or(version.len()));
    let numbers = |text: &str| {
        let parts = text.split(|sign: char| !sign.is_ascii_digit());
        let parts = parts.filter(|part| !part.is_empty());
        let mut numbers: Vec<u64> = parts.map(|part| part.parse().unwrap_or(u64::MAX)).collect();
        // 1.0 is no newer than 1.
        while numbers.last() == Some(&0) {
            numbers.pop();
        }
        numbers
    };
    (numbers(own), before.is_none(), numbers(rest))
}

#[cfg(test)]
mod tests {
    use super::version_order as order;

    #[test]
    fn versions_grow_like_people_count() {
        for (older, newer) in [
            ("1", "1.0.1"),
            ("1.9", "1.10"),
            ("v2.1 beta", "3"),
            ("2.0-beta.1", "2.0"),
            ("2.0-beta.1", "2.0-beta.2"),
            ("1.9", "2.0-alpha"),
            ("", "1"),
        ] {
            assert!(order(older) < order(newer), "{older} {newer}");
        }
        // The words of an author say nothing that a program knows.
        for (one, other) in [("1.0", "1"), ("1.2 Fener", "v1.2"), ("1.2a", "1.2b")] {
            assert_eq!(order(one), order(other));
        }
    }
}

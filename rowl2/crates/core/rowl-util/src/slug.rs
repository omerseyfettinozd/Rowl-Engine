/// A part of a file name made from a title: ASCII, so that it is the same on every file system.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        let c = match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            other => other.to_ascii_lowercase(),
        };
        if out.len() == 40 {
            break;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() { "untitled" } else { out }.to_owned()
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn a_title_becomes_a_name_for_a_file() {
        for (title, name) in [
            ("Çığ Düştü!", "cig-dustu"),
            ("  Bölüm -- 2 ", "bolum-2"),
            ("漢字", "untitled"),
            ("", "untitled"),
        ] {
            assert_eq!(slug(title), name);
        }
        assert_eq!(slug(&"a".repeat(50)).len(), 40);
        assert_eq!(slug(&format!("{} b", "a".repeat(39))), "a".repeat(39));
    }
}

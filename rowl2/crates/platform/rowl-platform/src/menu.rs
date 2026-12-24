//! A program in the menu of a computer with Linux: a file as the Desktop Entry Specification
//! describes it. On Windows the installer does this.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What a system knows a game by, whatever it is called: its window and its place in the menu.
pub fn name_for_systems(id: &str) -> String {
    format!("rowl-{id}")
}

/// Where the file of a game is in the folder for the data of the user.
fn entry(data: &Path, id: &str) -> PathBuf {
    let name = format!("{}.desktop", name_for_systems(id));
    data.join("applications").join(name)
}

/// A text as such a file has it: in one line, with every backslash twice.
fn text(text: &str) -> String {
    let line: String = text.chars().filter(|sign| !sign.is_control()).collect();
    line.replace('\\', "\\\\")
}

/// A path as the first word of a command.
fn command(path: &str) -> String {
    let mut word = String::from("\"");
    for sign in path.chars() {
        if matches!(sign, '"' | '`' | '$' | '\\') {
            word.push('\\');
        }
        // This one begins a place for the names of files.
        if sign == '%' {
            word.push('%');
        }
        word.push(sign);
    }
    text(&(word + "\""))
}

/// Where a menu puts a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Games,
    /// Among the tools of those who make something.
    Making,
}

/// Puts a program into the menu, or tells it the new place of it. `icon` need not be there. Tells
/// the file.
pub fn into_menu(
    data: &Path,
    id: &str,
    name: &str,
    program: &Path,
    icon: &Path,
    shelf: Shelf,
) -> io::Result<PathBuf> {
    let path = |path: &Path| match path.to_str() {
        Some(path) if !path.contains(char::is_control) => Ok(path.to_owned()),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidFilename,
            format!("menus do not take the folder {}", path.display()),
        )),
    };
    let mut lines = vec![
        "[Desktop Entry]".to_owned(),
        "Type=Application".to_owned(),
        format!("Name={}", text(name.trim())),
        format!("Exec={}", command(&path(program)?)),
    ];
    if let Some(folder) = program.parent() {
        lines.push(format!("Path={}", text(&path(folder)?)));
    }
    if icon.is_file() {
        lines.push(format!("Icon={}", text(&path(icon)?)));
    }
    lines.push(match shelf {
        Shelf::Games => "Categories=Game;".to_owned(),
        Shelf::Making => "Categories=Development;".to_owned(),
    });
    lines.push("Terminal=false".to_owned());
    lines.push(format!("StartupWMClass={}\n", name_for_systems(id)));
    let file = entry(data, id);
    fs::create_dir_all(file.parent().unwrap_or(data))?;
    fs::write(&file, lines.join("\n"))?;
    Ok(file)
}

/// Takes a game out of the menu. Tells whether it was there.
pub fn out_of_menu(data: &Path, id: &str) -> io::Result<bool> {
    match fs::remove_file(entry(data, id)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_in_the_menu_until_it_is_taken_out() {
        let data = std::env::temp_dir().join(format!("rowl-menu-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        fs::create_dir_all(&data).unwrap();
        let program = Path::new("/games/50% \"A\\B\" $1/A B");
        let file = into_menu(
            &data,
            "7",
            "A\n\\B ",
            program,
            Path::new("/nowhere.png"),
            Shelf::Games,
        )
        .unwrap();
        assert_eq!(file, data.join("applications/rowl-7.desktop"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"[Desktop Entry]
Type=Application
Name=A\\B
Exec="/games/50%% \\"A\\\\B\\" \\$1/A B"
Path=/games/50% "A\\B" $1
Categories=Game;
Terminal=false
StartupWMClass=rowl-7
"#
        );
        // Again, from another place, with an icon.
        let icon = data.join("icon.png");
        fs::write(&icon, "").unwrap();
        into_menu(&data, "7", "A", Path::new("/other/A"), &icon, Shelf::Making).unwrap();
        let entry = fs::read_to_string(&file).unwrap();
        assert!(entry.contains("Exec=\"/other/A\"\n"));
        assert!(entry.contains("Categories=Development;\n"));
        assert!(entry.contains(&format!("Icon={}\n", icon.display())));
        assert!(
            into_menu(
                &data,
                "7",
                "A",
                Path::new("/a\nExec=b"),
                &icon,
                Shelf::Games
            )
            .is_err()
        );

        assert!(out_of_menu(&data, "7").unwrap());
        assert!(!out_of_menu(&data, "7").unwrap());
        fs::remove_dir_all(&data).unwrap();
    }
}

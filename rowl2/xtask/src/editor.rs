//! The layers of the editor (`docs/design/editor-modulleri.md` §4): what its projects may refer
//! to, and what their sources may name.

use std::fs;
use std::path::{Path, PathBuf};

/// A project, the projects it may use, and how the names of packages it may use begin.
struct Rule {
    name: &'static str,
    projects: &'static [&'static str],
    packages: &'static [&'static str],
}

const ALL: &[&str] = &["Rowl.Bridge", "Rowl.Editor.Core", "Rowl.Editor.UI"];
const RULES: [Rule; 5] = [
    Rule {
        name: "Rowl.Bridge",
        projects: &[],
        packages: &[],
    },
    Rule {
        name: "Rowl.Editor.Core",
        projects: &["Rowl.Bridge"],
        packages: &["CommunityToolkit.Mvvm"],
    },
    Rule {
        name: "Rowl.Editor.UI",
        projects: &["Rowl.Bridge", "Rowl.Editor.Core"],
        packages: &["Avalonia", "Avalonia.Themes.Fluent"],
    },
    Rule {
        name: "Rowl.Editor.Desktop",
        projects: ALL,
        packages: &["Avalonia", "Avalonia.Desktop", "Avalonia.AvaloniaEdit"],
    },
    Rule {
        name: "Rowl.Editor.Android",
        projects: ALL,
        packages: &["Avalonia", "Avalonia.Android"],
    },
];

/// Words, the projects whose sources may have them, and why nobody else may.
const WORDS: [(&[&str], &[&str], &str); 3] = [
    (
        &["DllImport", "LibraryImport", "NativeMethods"],
        &["Rowl.Bridge"],
        "calls the engine past Rowl.Bridge",
    ),
    (
        &["using Avalonia", "Avalonia."],
        &[
            "Rowl.Editor.UI",
            "Rowl.Editor.Desktop",
            "Rowl.Editor.Android",
        ],
        "knows the user interface",
    ),
    (
        &["AvaloniaEdit", "SurfaceView", "#if ANDROID"],
        &["Rowl.Editor.Desktop", "Rowl.Editor.Android"],
        "has code of one platform",
    ),
];

/// What is wrong in the projects below `source`.
pub fn check(source: &Path) -> Result<Vec<String>, String> {
    let mut wrong = Vec::new();
    for folder in entries(source)? {
        let name = file_name(&folder);
        let Some(rule) = RULES.iter().find(|rule| rule.name == name) else {
            wrong.push(format!("editor: {name}: this project has no layer"));
            continue;
        };
        let project = read(&folder.join(format!("{name}.csproj")))?;
        for used in references(&project, "ProjectReference") {
            let used = used.rsplit(['/', '\\']).next().unwrap_or(&used);
            let used = used.trim_end_matches(".csproj");
            if !rule.projects.contains(&used) {
                wrong.push(format!("editor: {name}: must not use the project {used}"));
            }
        }
        for used in references(&project, "PackageReference") {
            if !rule.packages.contains(&used.as_str()) {
                wrong.push(format!("editor: {name}: must not use the package {used}"));
            }
        }
        check_words(&folder, &folder, &name, &mut wrong)?;
    }
    Ok(wrong)
}

fn check_words(
    folder: &Path,
    project: &Path,
    name: &str,
    wrong: &mut Vec<String>,
) -> Result<(), String> {
    for path in entries(folder)? {
        if path.is_dir() {
            if !["bin", "obj"].contains(&file_name(&path).as_str()) {
                check_words(&path, project, name, wrong)?;
            }
            continue;
        }
        if path.extension().is_none_or(|end| end != "cs") {
            continue;
        }
        for (number, line) in read(&path)?.lines().enumerate() {
            let line = line.split("//").next().unwrap_or_default();
            for (words, allowed, why) in WORDS {
                if !allowed.contains(&name) && words.iter().any(|word| line.contains(word)) {
                    let path = path.strip_prefix(project).unwrap_or(&path).display();
                    wrong.push(format!("editor: {name}: {path}:{}: {why}", number + 1));
                }
            }
        }
    }
    Ok(())
}

/// The `Include` of every element with this name.
fn references(project: &str, element: &str) -> Vec<String> {
    let begin = format!("<{element} ");
    let parts = project.split(begin.as_str()).skip(1);
    parts
        .filter_map(|part| part.split('>').next()?.split("Include=\"").nth(1))
        .filter_map(|part| Some(part.split('"').next()?.to_owned()))
        .collect()
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let told = |error| format!("{}: {error}", folder.display());
    let all = fs::read_dir(folder).map_err(told)?;
    let mut all: Vec<PathBuf> = all
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .map_err(told)?;
    all.sort();
    Ok(all)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    fn wrong_in(name: &str, project: &str, code: &str) -> Vec<String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let unique = format!("rowl-editor-layers-{}-{number}", std::process::id());
        let source = std::env::temp_dir().join(unique);
        let folder = source.join(name);
        fs::create_dir_all(folder.join("Deep/obj")).unwrap();
        fs::write(folder.join(format!("{name}.csproj")), project).unwrap();
        fs::write(folder.join("Deep/a.cs"), code).unwrap();
        fs::write(folder.join("Deep/obj/b.cs"), "DllImport Avalonia.").unwrap();
        let wrong = check(&source).unwrap();
        fs::remove_dir_all(source).unwrap();
        wrong
    }

    #[test]
    fn references_go_down_only() {
        let project = r#"<Project>
            <PackageReference Include="CommunityToolkit.Mvvm" />
            <PackageReference PrivateAssets="all" Include="Avalonia" />
            <ProjectReference Include="../Rowl.Bridge/Rowl.Bridge.csproj" />
            <ProjectReference Include="..\Rowl.Editor.UI\Rowl.Editor.UI.csproj" />"#;
        assert_eq!(
            wrong_in("Rowl.Editor.Core", project, ""),
            [
                "editor: Rowl.Editor.Core: must not use the project Rowl.Editor.UI",
                "editor: Rowl.Editor.Core: must not use the package Avalonia",
            ]
        );
        let found = wrong_in("Rowl.New", "", "");
        assert_eq!(found, ["editor: Rowl.New: this project has no layer"]);
    }

    #[test]
    fn words_stay_where_they_belong() {
        let code = "// Avalonia.\nusing Avalonia.Media;\n[DllImport(\"x\")]\n";
        let editor = [
            "knows the user interface",
            "calls the engine past Rowl.Bridge",
        ];
        let found = wrong_in("Rowl.Editor.Core", "", code);
        assert_eq!(found.len(), 2, "{found:?}");
        for (line, (found, why)) in found.iter().zip(editor).enumerate() {
            let place = format!("editor: Rowl.Editor.Core: Deep/a.cs:{}: {why}", line + 2);
            assert_eq!(*found, place);
        }
        assert_eq!(wrong_in("Rowl.Editor.UI", "", "x.AvaloniaEdit").len(), 1);
        assert!(wrong_in("Rowl.Editor.Desktop", "", "using AvaloniaEdit;").is_empty());
        assert!(wrong_in("Rowl.Bridge", "", "DllImport").is_empty());
    }
}

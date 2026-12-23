//! Acceptance tests: each one builds a small workspace and runs the real binary on it.
#![deny(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

const LAYERS: &str = r#"
exempt = ["tool"]
[owned]
bevy_ecs = "scene"
[network]
allowed = ["online"]
crates = ["reqwest", "tokio-tungstenite"]
[crates.util]
layer = 1
internal = []
[crates.scene]
layer = 1
internal = ["util"]
unsafe_modules = ["src/dynamic.rs"]
engine_names = ["src/names.rs"]
[crates.story]
layer = 1
internal = ["scene"]
[crates.text]
layer = 2
[crates.ui]
layer = 2
[crates.runtime]
layer = 3
[crates.core]
layer = 4
[crates.ffi]
layer = 4
same_layer = ["core"]
[crates.online]
layer = 4
[crates.player]
layer = 5
"#;
const MEMBERS: [&str; 11] = [
    "tool", "util", "scene", "story", "text", "ui", "runtime", "core", "ffi", "online", "player",
];

struct Ws(PathBuf);

impl Drop for Ws {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Ws {
    fn new() -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "layers-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let ws = Self(dir);
        let mut root = String::from(
            "[workspace]\nresolver = \"3\"\nmembers = [\"c/*\"]\n[workspace.dependencies]\nbevy_ecs = \"0.20\"\nreqwest = \"0.13\"\ntokio-tungstenite = \"0.28\"\n",
        );
        for m in MEMBERS {
            root += &format!("{m} = {{ path = \"c/{m}\" }}\n");
            ws.write(
                &format!("c/{m}/Cargo.toml"),
                &format!("[package]\nname = \"{m}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
            );
            ws.write(
                &format!("c/{m}/src/lib.rs"),
                "//! x\n#![deny(unsafe_code)]\n",
            );
        }
        ws.write("Cargo.toml", &root);
        ws.write("layers.toml", LAYERS);
        ws
    }
    fn write(&self, path: &str, text: &str) {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn append(&self, path: &str, text: &str) {
        let old = fs::read_to_string(self.0.join(path)).unwrap();
        self.write(path, &(old + text));
    }
    fn dep(&self, krate: &str, table: &str, line: &str) {
        self.append(
            &format!("c/{krate}/Cargo.toml"),
            &format!("[{table}]\n{line}\n"),
        );
    }
    fn run(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["check-layers", "--root"])
            .arg(&self.0)
            .output()
            .unwrap()
    }
    #[track_caller]
    fn ok(&self) {
        let o = self.run();
        assert_eq!(o.status.code(), Some(0), "{}", show(&o));
        assert_eq!(out(&o), "check-layers: ok (10 crates)\n");
    }
    /// Expects exactly the given violations; each entry is a line prefix plus a needed fragment.
    #[track_caller]
    fn bad(&self, want: &[(&str, &str)]) {
        let o = self.run();
        assert_eq!(o.status.code(), Some(1), "{}", show(&o));
        let text = out(&o);
        assert_eq!(text.lines().count(), want.len(), "{text}");
        for (head, part) in want {
            assert!(
                text.lines()
                    .any(|l| l.starts_with(head) && l.contains(part)),
                "missing {head} {part}\n{text}"
            );
        }
    }
    #[track_caller]
    fn broken(&self) {
        let o = self.run();
        assert_eq!(o.status.code(), Some(2), "{}", show(&o));
        assert!(String::from_utf8_lossy(&o.stderr).contains("error: "));
    }
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}
fn show(o: &Output) -> String {
    format!("{}{}", out(o), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn clean_tree_with_permitted_edges() {
    let w = Ws::new();
    w.dep(
        "scene",
        "dependencies",
        "util.workspace = true\nbevy_ecs.workspace = true",
    );
    w.dep("ui", "dependencies", "story.workspace = true");
    w.dep(
        "ffi",
        "dependencies",
        "core.workspace = true\nruntime = { workspace = true }",
    );
    w.dep("online", "dependencies", "reqwest.workspace = true");
    w.dep("player", "dependencies", "online.workspace = true");
    w.ok();
}

#[test]
fn upward_and_sideways_edges() {
    let w = Ws::new();
    w.dep("util", "dependencies", "text.workspace = true");
    w.bad(&[("rule 1: util:", "text")]);
    let w = Ws::new();
    w.dep("util", "dependencies", "scene.workspace = true");
    w.bad(&[("rule 2: util:", "scene")]);
    let w = Ws::new();
    w.dep("ui", "dev-dependencies", "text.workspace = true");
    w.bad(&[("rule 3: ui:", "text")]);
    let w = Ws::new();
    w.dep("core", "build-dependencies", "ffi.workspace = true");
    w.bad(&[("rule 4: core:", "ffi")]);
    let w = Ws::new();
    w.dep("story", "dependencies", "util.workspace = true");
    w.bad(&[("rule 2: story:", "util")]);
    let w = Ws::new();
    w.dep(
        "ui",
        "target.'cfg(unix)'.dependencies",
        "text = { workspace = true, optional = true }",
    );
    w.bad(&[("rule 3: ui:", "text")]);
}

#[test]
fn exempt_members_stay_outside() {
    let w = Ws::new();
    w.dep("player", "dependencies", "tool.workspace = true");
    w.bad(&[("rule 1: player:", "tool")]);
    let w = Ws::new();
    w.dep("tool", "dependencies", "util.workspace = true");
    w.bad(&[("rule 1: tool:", "util")]);
}

#[test]
fn owned_and_renamed() {
    let w = Ws::new();
    w.dep("story", "dependencies", "bevy_ecs.workspace = true");
    w.bad(&[("rule 5: story:", "bevy_ecs")]);
    let w = Ws::new();
    w.dep(
        "story",
        "dependencies",
        "ecs = { package = \"bevy_ecs\", version = \"0.20\" }",
    );
    w.bad(&[("rule 5: story:", "bevy_ecs"), ("rule 9: story:", "ecs")]);
}

#[test]
fn network() {
    let w = Ws::new();
    w.dep("text", "dependencies", "tokio-tungstenite.workspace = true");
    w.bad(&[("rule 18: text:", "tokio-tungstenite")]);
    let w = Ws::new();
    w.dep("tool", "dependencies", "reqwest.workspace = true");
    w.bad(&[("rule 18: tool:", "reqwest")]);
    let w = Ws::new();
    w.dep("runtime", "dependencies", "online.workspace = true");
    w.bad(&[
        ("rule 1: runtime:", "online"),
        ("rule 18: runtime:", "online"),
    ]);
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS.replace("allowed = [\"online\"]", "allowed = [\"runtime\"]"),
    );
    w.bad(&[("rule 0: runtime:", "")]);
}

#[test]
fn inherited_versions() {
    let w = Ws::new();
    w.dep("scene", "dependencies", "util = { path = \"../util\" }");
    w.dep(
        "scene",
        "target.'cfg(windows)'.dev-dependencies",
        "bevy_ecs = \"0.20\"",
    );
    w.bad(&[("rule 9: scene:", "util"), ("rule 9: scene:", "bevy_ecs")]);
}

#[test]
fn deny_is_needed_in_every_root() {
    let w = Ws::new();
    w.write("c/util/src/lib.rs", "//! #![deny(unsafe_code)]\n/* #![deny(unsafe_code)] */ const A: &str = \"#![deny(unsafe_code)]\";\n");
    w.write("c/text/src/main.rs", "fn main() {}\n");
    w.write("c/ui/src/lib.rs", "#![forbid( unsafe_code )]\n");
    w.write(
        "c/core/src/lib.rs",
        "mod a {\n    #![deny(unsafe_code)]\n}\n",
    );
    w.write(
        "c/ffi/src/lib.rs",
        "#[cfg(unix)]\nmod a {\n    #![deny(unsafe_code)]\n}\n",
    );
    w.write(
        "c/online/src/lib.rs",
        "#![allow(dead_code)]\n/* x */ #![deny(unsafe_code)]\n",
    );
    w.bad(&[
        ("rule 7: util:", "src/lib.rs"),
        ("rule 7: text:", "src/main.rs"),
        ("rule 7: core:", "src/lib.rs"),
        ("rule 7: ffi:", "src/lib.rs"),
    ]);
}

#[test]
fn allowing_unsafe_is_found_in_every_shape() {
    for (code, line) in [
        ("#[allow(unsafe_code)]\nmod a {}\n", 1),
        ("\n#![allow(\n    dead_code,\n    unsafe_code,\n)]\n", 2),
        (
            "fn f<'a>(x: &'a str) -> char { '\"' }\n# [ allow ( unsafe_code ) ]\nfn g() {}\n",
            2,
        ),
        ("#[cfg_attr(unix, allow(unsafe_code))]\nfn g() {}\n", 1),
        ("#[expect(unsafe_code, reason = \")]\")]\nfn g() {}\n", 1),
        (
            "const R: &str = r#\"a \" b\"#;\n#[warn(unsafe_code)]\nfn g() {}\n",
            2,
        ),
        (
            "const C: char = '\\'';\n/* a /* b */ c */ #[allow(unsafe_code)]\nfn g() {}\n",
            2,
        ),
        ("#[allow /* why */ (unsafe_code)]\nfn g() {}\n", 1),
    ] {
        let w = Ws::new();
        w.write("c/scene/src/deep/x.rs", code);
        w.bad(&[("rule 7: scene:", &format!("src/deep/x.rs:{line}"))]);
        let w = Ws::new();
        w.write("c/scene/src/dynamic.rs", code);
        w.ok();
    }
}

#[test]
fn harmless_text_is_ignored() {
    let w = Ws::new();
    w.write(
        "c/scene/src/x.rs",
        "// #[allow(unsafe_code)]\n/* /* */ #[allow(unsafe_code)] */\nconst A: &str = r##\"\"# #[allow(unsafe_code)]\"##;\nconst B: &[u8] = b\"\\\" #[allow(unsafe_code)]\";\nconst C: &std::ffi::CStr = c\"#[allow(unsafe_code)]\";\n#[allow(dead_code)]\nfn unsafe_code() {}\n#[doc = \"allow(unsafe_code)\"]\nfn r#fn<'a>(_: &'a u8) {}\n#[allow(unsafe_code_x)]\nfn z() {}\n",
    );
    w.write("c/scene/target/x.rs", "#[allow(unsafe_code)]\nfn a() {}\n");
    w.write("c/scene/nested/Cargo.toml", "[package]\nname = \"n\"\n");
    w.write("c/scene/nested/x.rs", "#[allow(unsafe_code)]\nfn a() {}\n");
    w.ok();
}

#[test]
fn table_must_match_the_workspace() {
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS.replace("[crates.text]\nlayer = 2\n", ""),
    );
    w.bad(&[("rule 0: text:", "")]);
    let w = Ws::new();
    w.append("layers.toml", "[crates.ghost]\nlayer = 2\n");
    w.bad(&[("rule 0: ghost:", "")]);
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS.replace("internal = [\"util\"]", "internal = [\"util\", \"text\"]"),
    );
    w.bad(&[("rule 0: scene:", "text")]);
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS.replace("same_layer = [\"core\"]", "same_layer = [\"runtime\"]"),
    );
    w.bad(&[("rule 0: ffi:", "runtime")]);
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS.replace("src/dynamic.rs", "../util/src/lib.rs"),
    );
    w.bad(&[("rule 0: scene:", "")]);
}

#[test]
fn the_core_does_not_name_engine_components() {
    let w = Ws::new();
    let text = "const A: &str = \"rowl.sprite\";\n";
    w.write("c/scene/src/names.rs", text);
    w.write("c/scene/tests/t.rs", text);
    w.write("c/story/src/a.rs", text);
    w.write("c/scene/src/b.rs", "const A: &str = \"growl.x\";\n");
    w.ok();
    w.write("c/scene/src/a/b.rs", &format!("\n{text}"));
    w.bad(&[("rule 8: scene:", "src/a/b.rs:2")]);
}

#[test]
fn broken_configuration_never_passes() {
    for (from, to) in [
        ("layer = 5", "layer = \"5\""),
        ("layer = 5", "layer = 9"),
        ("layer = 5", ""),
        ("unsafe_modules", "unsafe_module"),
        ("[owned]", "[owner]"),
        ("allowed = [\"online\"]", "allowed = \"online\""),
        ("exempt = [\"tool\"]", ""),
        ("[network]", "[network"),
    ] {
        let w = Ws::new();
        assert!(LAYERS.contains(from));
        w.write("layers.toml", &LAYERS.replace(from, to));
        w.broken();
    }
    let w = Ws::new();
    fs::remove_file(w.0.join("layers.toml")).unwrap();
    w.broken();
    let w = Ws::new();
    fs::remove_file(w.0.join("Cargo.toml")).unwrap();
    w.broken();
    for args in [
        &[][..],
        &["nope"],
        &["check-layers", "--root"],
        &["check-layers", "x"],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn default_root_follows_the_running_checkout() {
    let w = Ws::new();
    let o = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("check-layers")
        .env("CARGO_MANIFEST_DIR", w.0.join("xtask"))
        .output()
        .unwrap();
    assert_eq!(out(&o), "check-layers: ok (10 crates)\n", "{}", show(&o));
}

// The tests below close gaps found with `cargo mutants -p xtask`.

#[test]
fn other_inner_attributes_are_not_a_deny() {
    for code in [
        "#![warn(missing_docs)]\n",
        "#![deny(missing_docs)]\n",
        "#![allow(dead_code)]\n",
        "#![deny()]\n",
        "#![doc = \"unsafe_code\"]\n",
    ] {
        let w = Ws::new();
        w.write("c/util/src/lib.rs", code);
        w.bad(&[("rule 7: util:", "src/lib.rs")]);
    }
}

#[test]
fn only_lib_and_bin_roots_need_the_deny() {
    let w = Ws::new();
    w.write("c/util/tests/t.rs", "fn a() {}\n");
    w.write("c/util/examples/e.rs", "fn main() {}\n");
    w.write("c/util/notes.txt", "#[allow(unsafe_code)]\n");
    w.ok();
}

#[cfg(unix)]
#[test]
fn links_are_not_followed_into_directories() {
    use std::os::unix::fs::symlink;
    let w = Ws::new();
    w.write("other/x.rs", "#[allow(unsafe_code)]\nfn a() {}\n");
    symlink(w.0.join("other"), w.0.join("c/util/src/dir")).unwrap();
    symlink(w.0.join("missing"), w.0.join("c/util/src/note.txt")).unwrap();
    w.ok();
    symlink(w.0.join("other/x.rs"), w.0.join("c/util/src/x.rs")).unwrap();
    w.bad(&[("rule 7: util:", "src/x.rs:1")]);
}

#[test]
fn exempt_members_may_use_each_other() {
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS
            .replace("[\"tool\"]", "[\"tool\", \"player\"]")
            .replace("[crates.player]\nlayer = 5\n", ""),
    );
    w.dep("player", "dependencies", "tool.workspace = true");
    let o = w.run();
    assert_eq!(out(&o), "check-layers: ok (9 crates)\n");
}

#[test]
fn network_is_followed_through_members() {
    let w = Ws::new();
    w.dep("util", "dependencies", "ui.workspace = true");
    w.dep("ui", "dependencies", "online.workspace = true");
    w.bad(&[
        ("rule 1: util:", "ui"),
        ("rule 1: ui:", "online"),
        ("rule 18: util:", "online"),
        ("rule 18: ui:", "online"),
    ]);
}

#[test]
fn lower_layer_edges_follow_the_internal_list() {
    let w = Ws::new();
    w.write(
        "layers.toml",
        &LAYERS.replace(
            "[crates.runtime]\nlayer = 3",
            "[crates.runtime]\nlayer = 3\ninternal = [\"ui\"]",
        ),
    );
    w.dep("runtime", "dependencies", "ui.workspace = true");
    w.ok();
    w.append("c/runtime/Cargo.toml", "text.workspace = true\n");
    w.bad(&[("rule 2: runtime:", "text")]);
}

#[test]
fn root_argument_is_given_once() {
    let w = Ws::new();
    let root = w.0.to_str().unwrap();
    let eq = format!("--root={root}");
    for (args, code) in [
        (vec!["check-layers", &eq], 0),
        (vec!["check-layers", &eq, &eq], 2),
        (vec!["check-layers", "--root", root, "--root", root], 2),
        (vec!["check-layers", "--root="], 2),
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(code), "{args:?}");
    }
}

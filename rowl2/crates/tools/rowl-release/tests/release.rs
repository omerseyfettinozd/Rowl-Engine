//! An editor of three small files becomes what people download.
#![cfg(unix)]
#![deny(unsafe_code)]

use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use rowl_release::{Order, release};
use rowl_start::{Home, Slot, renew};
use zip::ZipArchive;

struct Desk(PathBuf);

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn desk(name: &str) -> (Desk, Order) {
    let folder = std::env::temp_dir().join(format!("rowl-release-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("editor/players")).unwrap();
    fs::write(folder.join("editor/rowl-editor"), "#!/bin/sh\nexit 0\n").unwrap();
    fs::write(
        folder.join("editor/large.dll"),
        "many words ".repeat(50_000),
    )
    .unwrap();
    fs::write(folder.join("editor/players/x"), "one").unwrap();
    fs::write(folder.join("start"), "\x7fELF start").unwrap();
    fs::set_permissions(folder.join("start"), fs::Permissions::from_mode(0o755)).unwrap();
    let order = Order {
        editor: folder.join("editor"),
        version: "1.0".to_owned(),
        program: "rowl-editor".to_owned(),
        start: folder.join("start"),
        setup: None,
        name: "rowl-linux".to_owned(),
        older: Vec::new(),
        key: folder.join("key"),
        out: folder.join("out"),
    };
    (Desk(folder), order)
}

fn unzip(desk: &Desk, file: &str) -> Home {
    let mut zip = ZipArchive::new(File::open(desk.0.join("out").join(file)).unwrap()).unwrap();
    let folder = desk.0.join("home");
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let path = folder.join(entry.name().unwrap().as_ref());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        fs::write(&path, data).unwrap();
        let mode = entry.unix_mode().unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    }
    Home::new(folder.join("Rowl"))
}

#[test]
fn a_version_is_made_and_the_next_one_is_small() {
    let (desk, mut order) = desk("next");
    let made = release(&order).unwrap();
    let out = |name: &str| desk.0.join("out").join(name);
    assert_eq!(
        made,
        [out("rowl-linux-1.0.rowlupdate"), out("rowl-linux-1.0.zip")]
    );
    // Twice the same.
    let first = made
        .iter()
        .map(|file| fs::read(file).unwrap())
        .collect::<Vec<_>>();
    let again = release(&order).unwrap();
    assert!(
        again
            .iter()
            .zip(&first)
            .all(|(file, first)| fs::read(file).unwrap() == *first)
    );
    let home = unzip(&desk, "rowl-linux-1.0.zip");
    assert_eq!(home.release(Slot::A).unwrap().version, "1.0");
    let runs = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o111 != 0;
    assert!(runs(desk.0.join("home/Rowl/rowl")) && runs(home.folder(Slot::A).join("rowl-editor")));
    assert!(!runs(home.folder(Slot::A).join("large.dll")));

    fs::write(order.editor.join("players/x"), "two").unwrap();
    order.version = "1.1".to_owned();
    order.older = vec![out("rowl-linux-1.0.rowlupdate")];
    let made = release(&order).unwrap();
    let small = out("rowl-linux-1.1-small.rowlupdate");
    assert!(made.contains(&small));
    assert!(fs::metadata(&small).unwrap().len() < 1200);
    assert_eq!(renew(&home, &small).unwrap().unwrap().version, "1.1");
    let new = home.folder(Slot::B);
    assert_eq!(fs::read(new.join("players/x")).unwrap(), b"two");
    assert_eq!(fs::read(new.join("large.dll")).unwrap().len(), 550_000);
    // Nothing is left of the work.
    assert_eq!(fs::read_dir(desk.0.join("out")).unwrap().count(), 5);
}

#[test]
fn what_cannot_be_an_editor_is_none() {
    let (desk, mut order) = desk("none");
    order.program = "nothing".to_owned();
    assert!(release(&order).is_err());
    order.program = "rowl-editor".to_owned();
    std::os::unix::fs::symlink("large.dll", order.editor.join("link")).unwrap();
    assert!(release(&order).is_err());
    fs::remove_file(order.editor.join("link")).unwrap();
    release(&order).unwrap();
    // Somebody else has no use for the version of this one.
    order.older = vec![desk.0.join("out/rowl-linux-1.0.rowlupdate")];
    order.version = "1.1".to_owned();
    order.key = desk.0.join("other");
    assert!(release(&order).is_err());
}

//! A project is packed and read back as a game does it.

use std::sync::Arc;

use rowl_basis::Reader;
use rowl_game::Files;
use rowl_pack::{PackError, Packed, SigningKey, pack};
use rowl_platform::{MemoryStorage, RelPath, Storage};

fn path(path: &str) -> RelPath {
    RelPath::new(path).unwrap()
}

fn png(size: [u32; 2]) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(size[0], size[1], image::Rgba([9, 90, 200, 255]));
    let mut file = std::io::Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    picture.write_to(&mut file, format).unwrap();
    file.into_inner()
}

fn project(files: &[(&str, &[u8])]) -> Arc<dyn Storage> {
    let storage = MemoryStorage::default();
    for (name, bytes) in files {
        storage.write(&path(name), bytes).unwrap();
    }
    Arc::new(storage)
}

fn packed(project: &Arc<dyn Storage>) -> (Result<Packed, PackError>, Vec<String>, Vec<u8>) {
    let (mut out, mut told) = (Vec::new(), Vec::new());
    let key = SigningKey::from_bytes(&[7; 32]);
    let done = pack(
        project,
        &key,
        &mut out,
        |making| {
            told.push(format!("{} {}/{}", making.path, making.done, making.all));
        },
        &|| true,
    );
    (done, told, out)
}

#[test]
fn a_game_is_packed_and_read() {
    let sky = png([30, 18]);
    let project = project(&[
        ("project.rowl.json", b"{}"),
        ("assets/images/sky.PNG", &sky),
        ("assets/audio/sea.ogg", b"waves"),
        ("notes/sky.png", b"no picture of the game"),
        (".git/config", b"secret"),
        ("assets/.trash/old.png", b"broken"),
        ("mods/ada.sky/assets/images/sea.png", &png([5, 5])),
        ("mods/ada.sky/notes/sea.png", b"no picture either"),
    ]);
    let (done, told, out) = packed(&project);
    let expected = Packed {
        files: 6,
        pictures: 2,
        made: 2,
    };
    assert_eq!(done.unwrap(), expected);
    let making = [
        "assets/images/sky.PNG 0/2",
        "mods/ada.sky/assets/images/sea.png 1/2",
    ];
    assert_eq!(told, making);

    let files = Files::package(out.clone()).unwrap();
    assert_eq!(files.asset("asset:audio/sea.ogg").unwrap(), b"waves");
    let made = files.asset("asset:images/sky.PNG").unwrap();
    assert_eq!(Reader::open(&made).unwrap().shown(), [30, 18]);
    assert!(files.asset("asset:.trash/old.png").is_err());

    // Nothing is made twice, and the same project gives the same file.
    let (done, told, again) = packed(&project);
    assert_eq!((done.unwrap().made, told.len()), (0, 0));
    assert!(out == again);
    // Another picture under the same name is made anew.
    project
        .write(&path("assets/images/sky.PNG"), &png([8, 8]))
        .unwrap();
    let (done, _, out) = packed(&project);
    assert_eq!(done.unwrap().made, 1);
    let made = Files::package(out)
        .unwrap()
        .asset("images/sky.PNG")
        .unwrap();
    assert_eq!(Reader::open(&made).unwrap().shown(), [8, 8]);
}

#[test]
fn a_damaged_copy_is_made_again() {
    let project = project(&[("assets/a.webp", &png([4, 4]))]);
    packed(&project).0.unwrap();
    let folder = path(".rowl/cache/pictures");
    let kept = project.list(Some(&folder)).unwrap();
    let [kept] = &kept[..] else {
        panic!("{kept:?}")
    };
    let kept = path(&format!("{folder}/{}", kept.name));
    project.write(&kept, b"half a file").unwrap();
    assert_eq!(packed(&project).0.unwrap().made, 1);
}

#[test]
fn a_damaged_picture_is_told_by_name() {
    let project = project(&[("assets/a.jpeg", b"nothing")]);
    let error = packed(&project).0.unwrap_err();
    assert!(error.to_string().contains("assets/a.jpeg"), "{error}");
}

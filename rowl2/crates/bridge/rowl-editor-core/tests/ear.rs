//! What the author hears.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rowl_audio::{Channel, Order, Playhead, Speaker};
use rowl_editor_core::{Command, Ear, EditError, Editor, Hear};
use rowl_game::Files;
use rowl_util::Id;
use serde_json::{Value as Json, json};

#[derive(Clone, Default)]
struct Notes(Arc<Mutex<Vec<Order>>>);

impl Notes {
    fn take(&self) -> Vec<Order> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

impl Speaker for Notes {
    fn order(&mut self, order: Order) {
        self.0.lock().unwrap().push(order);
    }

    fn playhead(&self) -> Option<Playhead> {
        Some(Playhead {
            asset: "asset:audio/rain.wav".to_owned(),
            seconds: 1.5,
            over: false,
        })
    }

    fn silent(&self) -> bool {
        true
    }
}

/// A quarter of a second, as loud as this.
fn wav(size: i16) -> Vec<u8> {
    let data: Vec<u8> = (0..12_000).flat_map(|_| size.to_le_bytes()).collect();
    let mut file = b"RIFF".to_vec();
    file.extend((36 + data.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(48_000_u32.to_le_bytes());
    file.extend(96_000_u32.to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    file
}

struct Room {
    folder: PathBuf,
    editor: Editor,
    ear: Ear,
    /// Those of the files come first, if a file was heard first.
    opened: Arc<Mutex<Vec<Notes>>>,
    scene: Id,
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn room(name: &str, settings: Json) -> Room {
    let folder = std::env::temp_dir().join(format!("rowl-ear-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let [project, chapter, scene] = [Id::new_v7(), Id::new_v7(), Id::new_v7()];
    let part =
        |kind: &str, data: Json| json!({"id": Id::new_v7(), "type": kind, "v": 1, "data": data});
    let sounds = [
        part(
            "rowl.music",
            json!({"track": "asset:audio/rain.wav", "gain": 0.5}),
        ),
        part(
            "rowl.ambience",
            json!({"track": "asset:audio/rain.wav", "bed": "yağmur"}),
        ),
        part(
            "rowl.sound",
            json!({"track": "asset:audio/rain.wav", "delay": 2}),
        ),
    ];
    let object = json!({"id": Id::new_v7(), "name": "Sesler", "components": sounds});
    let files = [
        (
            "project.rowl.json",
            json!({"format": "rowl.project/1", "id": project, "name": "a",
            "version": "1", "start_scene": scene, "resolution": [640, 360], "revision": 0,
            "settings": settings}),
        ),
        (
            "chapters/01/chapter.json",
            json!({"format": "rowl.chapter/1", "id": chapter,
            "title": "A", "start_scene": scene, "order": 1}),
        ),
        (
            "chapters/01/a.scene.json",
            json!({"format": "rowl.scene/1", "id": scene,
            "title": "A", "chapter": chapter, "objects": [object], "flow": {}}),
        ),
    ];
    std::fs::create_dir_all(folder.join("chapters/01")).unwrap();
    std::fs::create_dir_all(folder.join("assets/audio")).unwrap();
    std::fs::write(folder.join("assets/audio/rain.wav"), wav(16_384)).unwrap();
    for (path, text) in files {
        std::fs::write(folder.join(path), text.to_string()).unwrap();
    }
    let opened = Arc::<Mutex<Vec<Notes>>>::default();
    let known = Arc::clone(&opened);
    let ear = Ear::with(
        Files::open(&folder).unwrap(),
        Box::new(move |_, _| {
            let notes = Notes::default();
            known.lock().unwrap().push(notes.clone());
            Box::new(notes)
        }),
    );
    let editor = Editor::open(&folder).unwrap();
    Room {
        folder,
        editor,
        ear,
        opened,
        scene,
    }
}

impl Room {
    fn hear(&self, wanted: Json) -> Result<Json, EditError> {
        let wanted: Hear = serde_json::from_value(wanted).unwrap();
        self.ear.hear(wanted, |scene| self.editor.sounds(scene))
    }

    fn notes(&self, at: usize) -> Vec<Order> {
        self.opened.lock().unwrap()[at].take()
    }
}

#[test]
fn a_file_is_heard_and_seen() {
    let room = room("file", json!({}));
    let now = room.hear(json!({"hear": "now"})).unwrap();
    assert_eq!(
        now,
        json!({"file": null, "scene": null, "speakers": null, "silent": false})
    );
    let asset = "asset:audio/rain.wav";
    room.hear(json!({"hear": "file", "asset": asset, "from": 0.1, "loop": true, "filter": "cave"}))
        .unwrap();
    let [Order::Music(Some(music), _)] = &room.notes(0)[..] else {
        panic!("one file is heard");
    };
    assert_eq!(
        (music.asset.as_str(), music.from, music.gain),
        (asset, 0.1, 1.0)
    );
    assert!(music.looped);
    let now = room.hear(json!({"hear": "now"})).unwrap();
    assert_eq!(
        now["file"]["music"],
        json!({"asset": asset, "seconds": 1.5, "over": false})
    );
    // These notes make no noise, and the author hears why.
    assert_eq!(now["silent"], true);
    room.hear(json!({"hear": "change", "gain": 0.5})).unwrap();
    assert!(matches!(
        room.notes(0)[..],
        [Order::MusicSound { looped: false, .. }]
    ));
    room.hear(json!({"hear": "stop"})).unwrap();
    let stops = |channel| Order::Stop(channel, 0.05);
    let others = [
        Channel::Sound,
        Channel::Voice,
        Channel::Ambience,
        Channel::Ui,
    ];
    let last = room.notes(0);
    assert!(others.iter().all(|channel| last.contains(&stops(*channel))));
    assert!(!last.contains(&stops(Channel::Music)));
    room.hear(json!({"hear": "stop"})).unwrap();
    assert!(
        room.notes(0)
            .iter()
            .any(|order| matches!(order, Order::Music(None, _)))
    );

    let wave = room
        .hear(json!({"hear": "wave", "asset": asset, "parts": 4}))
        .unwrap();
    assert_eq!(
        (wave["seconds"].as_f64(), wave["peak"].as_f64()),
        (Some(0.25), Some(0.5))
    );
    assert_eq!(wave["parts"], json!([0.5, 0.5, 0.5, 0.5]));
    for wrong in [
        json!({"hear": "wave", "asset": "asset:audio/none.wav", "parts": 4}),
        json!({"hear": "file", "asset": asset, "filter": "loud"}),
        json!({"hear": "volume", "channel": "none", "value": 1}),
        json!({"hear": "scene", "scene": Id::new_v7()}),
    ] {
        assert!(room.hear(wrong).is_err());
    }
}

#[test]
fn a_scene_is_as_loud_as_in_the_game() {
    let mut room = room("scene", json!({"volume_music": 0.4, "duck": 0.1}));
    let scene = json!({"hear": "scene", "scene": room.scene});
    assert_eq!(room.hear(scene.clone()).unwrap(), json!({"sounds": 3}));
    let heard = room.notes(0);
    let music = |to| Order::Volume(Some(Channel::Music), to);
    // At once as the author wants it.
    let volumes: Vec<_> = heard
        .iter()
        .filter(|order| matches!(order, Order::Volume(Some(Channel::Music), _)))
        .collect();
    assert_eq!(volumes, [&music(0.4)]);
    assert!(
        heard
            .iter()
            .any(|order| matches!(order, Order::Duck(duck) if duck.to == 0.1))
    );
    assert!(
        heard
            .iter()
            .any(|order| matches!(order, Order::Music(Some(music), _) if music.gain == 0.5))
    );
    assert!(
        heard
            .iter()
            .any(|order| matches!(order, Order::Bed(name, Some(_), _) if name == "yağmur"))
    );
    assert!(
        heard
            .iter()
            .any(|order| matches!(order, Order::Play(sound) if sound.delay == 2.0))
    );
    room.hear(json!({"hear": "volume", "channel": "music", "value": 0.7}))
        .unwrap();
    room.hear(json!({"hear": "volume", "channel": null, "value": 0.2}))
        .unwrap();
    room.hear(json!({"hear": "duck", "to": 1, "down": 0, "up": 0}))
        .unwrap();
    assert_eq!(room.notes(0)[..2], [music(0.7), Order::Volume(None, 0.2)]);

    // What was changed is heard the next time, and the scene ends for a file.
    let project = room
        .editor
        .ask(serde_json::from_value(json!({"ask": "outline"})).unwrap())
        .unwrap()["project"]["id"]
        .clone();
    let command =
        json!({"do": "set", "target": project, "path": "/settings/volume_music", "value": 0.9});
    let command: Command = serde_json::from_value(command).unwrap();
    room.editor.run(command).unwrap();
    room.hear(scene).unwrap();
    assert!(room.notes(0).contains(&music(0.9)));
    room.hear(json!({"hear": "file", "asset": "asset:audio/rain.wav"}))
        .unwrap();
    assert!(
        room.notes(0)
            .iter()
            .any(|order| matches!(order, Order::Music(None, _)))
    );
    assert_eq!(room.notes(1).len(), 1);
}

/// As the real ones, but nobody hears it.
#[test]
fn it_is_seen_how_loud_it_is_while_it_plays() {
    let mut room = room("levels", json!({"volume_music": 0.5}));
    room.ear = room.editor.ear();
    room.hear(json!({"hear": "mute"})).unwrap();
    let until = |room: &Room, reached: &dyn Fn(&Json) -> bool| {
        let begun = std::time::Instant::now();
        loop {
            let now = room.hear(json!({"hear": "now"})).unwrap();
            if reached(&now) {
                return now;
            }
            assert!(begun.elapsed().as_secs() < 10, "it never came: {now}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    room.hear(json!({"hear": "file", "asset": "asset:audio/rain.wav", "loop": true}))
        .unwrap();
    let peak = |now: &Json, of: &str, channel: &str| {
        let level = now[of]["levels"][channel]["mean"][0].as_f64();
        level.unwrap_or_default()
    };
    // As it is in the file, and it goes around.
    until(&room, &|now| (peak(now, "file", "all") - 0.5).abs() < 0.01);
    until(&room, &|now| {
        now["file"]["music"]["seconds"].as_f64() > Some(0.1)
    });
    // The music is as loud as in the game, with the rain beside it.
    room.hear(json!({"hear": "scene", "scene": room.scene}))
        .unwrap();
    until(&room, &|now| {
        (peak(now, "scene", "music") - 0.125).abs() < 0.01
            && (peak(now, "scene", "ambience") - 0.5).abs() < 0.01
            && peak(now, "file", "all") == 0.0
    });
    // Once it is over it is known.
    room.hear(json!({"hear": "file", "asset": "asset:audio/rain.wav"}))
        .unwrap();
    until(&room, &|now| now["file"]["music"]["over"] == true);
    room.hear(json!({"hear": "stop"})).unwrap();
    until(&room, &|now| {
        now["file"]["music"].is_null() && now["scene"]["music"].is_null()
    });
}

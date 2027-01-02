//! The story orders its music, sounds and voices. Nothing is heard here; the orders are read.
#![deny(unsafe_code)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Folder, Notes, id, object, project, scene, start_with};
use rowl_audio::{
    AudioModule, Bed, Change, Channel, Filter, Music, Order, Playhead, Sound, Speakers,
};
use rowl_game::{Files, Game, Mods};
use rowl_module::{EventRecord, EventSink, EventTypeDesc};
use rowl_platform::MemoryStorage;
use rowl_save::SaveSetup;
use rowl_schema::Value;
use rowl_script::Limits;
use rowl_stage::{Menus, Play, Talk};
use rowl_ui::Action;
use rowl_util::Id;
use serde_json::{Value as Json, json};

fn say(scene: &str, lines: &[(&str, &str)]) -> Json {
    let lines = lines.iter().enumerate().map(|(index, (text, voice))| {
        let id = id(&format!("{scene}/{index}")).to_string();
        json!({"content_id": id, "text": text, "voice": voice})
    });
    let data = json!({"text_speed": 10, "lines": lines.collect::<Vec<_>>(),
        "voice_blip": {"sound": "asset:tick.wav", "variance": 0, "pitch": 2, "gain": 0.5}});
    object(scene, "box", &[("dialogue", data)])
}

fn music(scene: &str, data: Json) -> Json {
    object(scene, "music", &[("music", data)])
}

fn sound(scene: &str, name: &str, data: Json) -> Json {
    object(scene, name, &[("sound", data)])
}

fn game(test: &str) -> Folder {
    let mut off = sound("a", "off", json!({"track": "asset:off.ogg"}));
    off["active"] = json!(false);
    project(
        test,
        vec![
            scene(
                "a",
                &[
                    music("a", json!({"track": "asset:dawn.ogg", "gain": 0.8})),
                    sound(
                        "a",
                        "door",
                        json!({"track": "asset:door.ogg", "gain": 0.5,
                        "pitch": 1.5, "delay": 2, "channel": 3}),
                    ),
                    sound("a", "none", json!({})),
                    off,
                    say(
                        "a",
                        &[("One.", "asset:one.ogg"), ("Two", ""), ("3", "asset:3.ogg")],
                    ),
                ],
                &["b"],
            ),
            // The same music goes on, but it sounds different.
            scene(
                "b",
                &[
                    music(
                        "b",
                        json!({"track": "asset:dawn.ogg", "gain": 0.4,
                        "dsp_filter": "underwater", "transition": "fade"}),
                    ),
                    say("b", &[("b", "")]),
                ],
                &["c"],
            ),
            scene(
                "c",
                &[music("c", json!({"gain": 0.3})), say("c", &[("c", "")])],
                &["d"],
            ),
            scene(
                "d",
                &[
                    music(
                        "d",
                        json!({"track": "asset:dusk.ogg", "transition": "crossfade",
                        "duration": 2.5, "loop": false}),
                    ),
                    say("d", &[("d", "")]),
                ],
                &["e"],
            ),
            scene(
                "e",
                &[
                    music("e", json!({"track": "asset:end.ogg", "transition": "fade"})),
                    say("e", &[("e", "")]),
                ],
                &[],
            ),
        ],
    )
}

fn playing(asset: &str, gain: f32) -> Music {
    Music {
        asset: asset.into(),
        from: 0.0,
        gain,
        looped: true,
        filter: Filter::None,
    }
}

fn voice(asset: &str) -> Order {
    Order::Play(Sound {
        asset: asset.into(),
        channel: Channel::Voice,
        gain: 1.0,
        pitch: 1.0,
        delay: 0.0,
        from: 0.0,
        speaks: true,
        slot: None,
    })
}

fn hush() -> Order {
    Order::Stop(Channel::Voice, 0.05)
}

/// What is ordered, without the end of voices.
fn heard(notes: &Notes) -> Vec<Order> {
    let mut orders = notes.take();
    orders.retain(|order| *order != hush() && *order != Order::DropWaiting);
    orders
}

fn next(play: &mut Play) {
    play.advance();
    play.step(0.1);
}

fn begin(test: &str) -> (Folder, Notes, Arc<MemoryStorage>, Play) {
    let (folder, notes, saves) = (game(test), Notes::default(), Arc::default());
    let play = start_with(&folder, &saves, None, Box::new(notes.clone())).unwrap();
    (folder, notes, saves, play)
}

#[test]
fn a_scene_is_heard_when_it_begins() {
    let (_folder, notes, _, mut play) = begin("scene");
    let door = Order::Play(Sound {
        asset: "asset:door.ogg".into(),
        channel: Channel::Sound,
        gain: 0.5,
        pitch: 1.5,
        delay: 2.0,
        from: 0.0,
        speaks: false,
        slot: Some(3),
    });
    let mut orders = notes.take();
    // Whatever was heard before the game ends first.
    let ends = |order: &Order| matches!(order, Order::Stop(..));
    let first = orders.iter().position(|order| !ends(order)).unwrap();
    assert_eq!(first, 2);
    orders.retain(|order| !ends(order));
    let dawn = Order::Music(Some(playing("asset:dawn.ogg", 0.8)), Change::Cut);
    assert_eq!(orders, [door, voice("asset:one.ogg"), dawn]);
    // A line ends the voice of the last one.
    next(&mut play);
    assert_eq!(notes.take(), [hush()]);
    next(&mut play);
    assert_eq!(notes.take(), [hush(), voice("asset:3.ogg")]);
    play.step(1.0);
    assert_eq!(notes.take(), []);
    // What still waited in the scene is not heard any more.
    next(&mut play);
    assert!(notes.take().contains(&Order::DropWaiting));
}

#[test]
fn music_goes_through_scenes() {
    let (_folder, notes, _, mut play) = begin("music");
    heard(&notes);
    (0..3).for_each(|_| next(&mut play));
    let sounds = |gain, filter| Order::MusicSound {
        gain,
        filter,
        looped: true,
    };
    assert_eq!(heard(&notes)[1..], [sounds(0.4, Filter::Underwater)]);
    next(&mut play);
    assert_eq!(heard(&notes), [sounds(0.3, Filter::None)]);
    next(&mut play);
    let mut dusk = playing("asset:dusk.ogg", 1.0);
    dusk.looped = false;
    assert_eq!(
        heard(&notes),
        [Order::Music(Some(dusk), Change::Cross(2.5))]
    );
    // Without a duration it takes a second.
    next(&mut play);
    let end = Order::Music(Some(playing("asset:end.ogg", 1.0)), Change::Fade(1.0));
    assert_eq!(heard(&notes), [end]);
}

#[test]
fn a_loaded_game_goes_on_with_its_music() {
    let (_folder, notes, _saves, mut play) = begin("load");
    let place = |asset: &str, seconds, over| {
        notes.put(Some(Playhead {
            asset: asset.into(),
            seconds,
            over,
        }));
    };
    // The time of other music, that is still heard, does not count.
    place("asset:old.ogg", 99.0, false);
    play.step(0.0);
    place("asset:dawn.ogg", 12.5, false);
    play.save("1");
    play.step(0.0);
    (0..5).for_each(|_| next(&mut play));
    heard(&notes);
    place("asset:dusk.ogg", 3.0, false);
    play.load("1");
    play.step(0.0);
    let mut dawn = playing("asset:dawn.ogg", 0.8);
    dawn.from = 12.5;
    let back = [
        voice("asset:one.ogg"),
        Order::Music(Some(dawn), Change::Cross(0.3)),
    ];
    assert_eq!(heard(&notes), back);
    // The same music simply goes on.
    place("asset:dawn.ogg", 20.0, false);
    play.load("1");
    play.step(0.0);
    assert_eq!(heard(&notes), [voice("asset:one.ogg")]);
    // It came to its end in the same moment in which a game is loaded where it plays.
    place("asset:dawn.ogg", 60.0, true);
    play.load("1");
    play.step(0.0);
    assert_eq!(heard(&notes), back);
    // Music that is over is not begun again.
    place("asset:dawn.ogg", 60.0, true);
    play.save("2");
    play.step(0.0);
    next(&mut play);
    notes.put(None);
    heard(&notes);
    play.load("2");
    play.step(0.0);
    assert_eq!(heard(&notes), [voice("asset:one.ogg")]);
}

/// `a` has rain, `b` nothing about it, `c` more rain and a crowd, `d` ends the rain.
fn weather(test: &str) -> (Folder, Notes, Play) {
    let bed = |scene: &str, name: &str, data| object(scene, name, &[("ambience", data)]);
    let line = |scene: &str| say(scene, &[(scene, "")]);
    let rain = json!({"track": "asset:rain.ogg", "gain": 0.5});
    let louder = json!({"track": "asset:rain.ogg", "dsp_filter": "underwater"});
    let crowd = json!({"track": "asset:crowd.ogg", "bed": "crowd", "duration": 3});
    let folder = project(
        test,
        vec![
            scene("a", &[bed("a", "rain", rain), line("a")], &["b"]),
            scene("b", &[line("b")], &["c"]),
            scene(
                "c",
                &[
                    bed("c", "rain", louder),
                    bed("c", "crowd", crowd),
                    line("c"),
                ],
                &["d"],
            ),
            scene(
                "d",
                &[bed("d", "end", json!({"duration": 2})), line("d")],
                &[],
            ),
        ],
    );
    let notes = Notes::default();
    let play = start_with(&folder, &Arc::default(), None, Box::new(notes.clone())).unwrap();
    (folder, notes, play)
}

#[test]
fn ambience_goes_through_scenes_and_comes_back() {
    let (_folder, notes, mut play) = weather("weather");
    let bed = |asset: &str, gain, filter| Bed {
        asset: asset.into(),
        gain,
        filter,
    };
    let lay = |name: &str, bed: Option<Bed>, seconds| Order::Bed(name.into(), bed, seconds);
    let rain = bed("asset:rain.ogg", 0.5, Filter::None);
    let louder = bed("asset:rain.ogg", 1.0, Filter::Underwater);
    let crowd = bed("asset:crowd.ogg", 1.0, Filter::None);
    let mut orders = heard(&notes);
    orders.retain(|order| !matches!(order, Order::Stop(..)));
    assert_eq!(orders, [lay("", Some(rain.clone()), 1.0)]);
    play.save("1");
    play.step(0.0);
    next(&mut play);
    assert_eq!(heard(&notes), []);
    next(&mut play);
    assert_eq!(
        heard(&notes),
        [
            Order::BedSound(String::new(), louder.clone()),
            lay("crowd", Some(crowd.clone()), 3.0)
        ]
    );
    next(&mut play);
    assert_eq!(heard(&notes), [lay("", None, 2.0)]);
    play.back();
    play.step(0.0);
    assert_eq!(heard(&notes), [lay("", Some(louder), 0.3)]);
    play.load("1");
    play.step(0.0);
    assert_eq!(
        heard(&notes),
        [
            Order::BedSound(String::new(), rain),
            lay("crowd", None, 0.3)
        ]
    );
}

#[test]
fn a_step_back_brings_the_music_back() {
    let (_folder, notes, _, mut play) = begin("back");
    (0..5).for_each(|_| next(&mut play));
    heard(&notes);
    play.back();
    play.step(0.0);
    let dawn = playing("asset:dawn.ogg", 0.3);
    assert_eq!(
        heard(&notes),
        [Order::Music(Some(dawn), Change::Cross(0.3))]
    );
    // Only how loud it is changes here.
    play.back();
    play.step(0.0);
    let sounds = Order::MusicSound {
        gain: 0.4,
        filter: Filter::Underwater,
        looped: true,
    };
    assert_eq!(heard(&notes), [sounds]);
}

#[test]
fn a_line_is_heard_again_from_the_history() {
    let (_folder, notes, _, mut play) = begin("again");
    next(&mut play);
    let mut menus = Menus::default();
    menus.show(&play, "history");
    let view = menus.view().unwrap();
    view.lay_out([1920.0, 1080.0], |_| None);
    // Only what has a voice can be heard.
    let texts = view.texts();
    let listen = texts.iter().filter(|text| text.contains("Listen"));
    assert_eq!(listen.count(), 1, "{texts:?}");
    notes.take();
    let voice_of = |name: &str| Action {
        name: "say".to_owned(),
        with: [("voice".to_owned(), Value::Text(name.to_owned()))].into(),
    };
    menus.act(&mut play, &voice_of("asset:one.ogg"));
    let again = |orders: Vec<Order>| {
        let assets = orders.into_iter().filter_map(|order| match order {
            Order::Play(sound) if sound.channel == Channel::Voice => Some(sound.asset),
            Order::Stop(Channel::Voice, _) => Some("-".to_owned()),
            _ => None,
        });
        assets.collect::<Vec<_>>()
    };
    assert_eq!(again(notes.take()), ["-", "asset:one.ogg"]);
    menus.tend(&mut play);
    assert_eq!(again(notes.take()), [""; 0]);
    // It ends with the screen, once.
    menus.close(&mut play);
    menus.tend(&mut play);
    menus.tend(&mut play);
    assert_eq!(again(notes.take()), ["-"]);
}

#[test]
fn letters_are_heard_while_they_appear() {
    let (_folder, notes, _, mut play) = begin("letters");
    let mut talk = Talk::default();
    talk.refresh(&play, Duration::ZERO);
    let at = Duration::from_millis;
    // Whoever is heard needs no sound for their letters.
    assert_eq!(talk.blip(at(10)), None);
    talk.finish(at(500));
    next(&mut play);
    talk.refresh(&play, at(1000));
    let blip = talk.blip(at(1010)).unwrap();
    assert_eq!(
        (blip.asset.as_str(), blip.gain, blip.pitch),
        ("asset:tick.wav", 0.5, 2.0)
    );
    assert_eq!(talk.blip(at(1020)), None);
    // Two letters at once make one sound.
    assert!(talk.blip(at(1210)).is_some());
    assert!(!talk.typing(at(1310)));
    // Letters that the player did not wait for make none.
    assert_eq!(talk.blip(at(1310)), None);
    heard(&notes);
    play.blip(blip);
    let tick = Order::Play(Sound {
        asset: "asset:tick.wav".into(),
        channel: Channel::Voice,
        gain: 0.5,
        pitch: 2.0,
        delay: 0.0,
        from: 0.0,
        speaks: false,
        slot: Some(1),
    });
    assert_eq!(heard(&notes), [tick]);
}

/// What is told about the speakers.
#[derive(Clone, Default)]
struct Told(Arc<Mutex<Vec<[Value; 3]>>>);

impl EventSink for Told {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        if desc.name == "rowl.audio.speakers" {
            assert_eq!(desc.private, ["name"]);
            let told = ["name", "bluetooth", "late"].map(|name| event.data[name].clone());
            self.0.lock().unwrap().push(told);
        }
    }
}

#[test]
fn new_speakers_are_told_once() {
    let (folder, notes, told) = (game("speakers"), Notes::default(), Told::default());
    let files = Files::open(&folder.0).unwrap().story().unwrap();
    let saves = SaveSetup {
        storage: Arc::new(MemoryStorage::default()),
        store: None,
        device: Id::new_v7(),
        secret: Vec::new(),
        clock: Box::new(|| Duration::ZERO),
    };
    let game = Game::new(&files, &Mods::default(), Limits::default()).unwrap();
    let runtime = game.runtime(saves).unwrap();
    let runtime = runtime.module(AudioModule::new(notes.clone()).unwrap());
    let mut runtime = runtime.sink(told.clone()).build().unwrap();
    let mut hear = |name: &str, latency, bluetooth| {
        notes.plug(Some(Speakers {
            name: name.into(),
            rate: 48_000,
            latency: Duration::from_millis(latency),
            bluetooth,
        }));
        runtime.frame(0.1).unwrap();
        std::mem::take(&mut *told.0.lock().unwrap())
    };
    let is = |name: &str, bluetooth, late| {
        [
            Value::Text(name.into()),
            Value::Bool(bluetooth),
            Value::Bool(late),
        ]
    };
    assert_eq!(hear("a", 20, None), [is("a", false, false)]);
    assert_eq!(hear("a", 30, None), Vec::<[Value; 3]>::new());
    // The system knows only later how long it takes.
    assert_eq!(hear("a", 100, None), [is("a", false, true)]);
    assert_eq!(hear("b", 99, Some(false)), [is("b", false, false)]);
    assert_eq!(hear("c", 20, Some(true)), [is("c", true, true)]);
}

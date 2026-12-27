//! What the scripts of a game change in its scenes, and that it is the same after loading and
//! going back.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Folder, Notes, id, object, project, scene, start_with};
use rowl_audio::{Bed, Change, Channel, Filter, Music, Order, Sound};
use rowl_frame::TextureId;
use rowl_platform::MemoryStorage;
use rowl_stage::{Motion, Play};
use serde_json::{Value as Json, json};

fn say(scene: &str, count: usize) -> Json {
    let lines = (0..count).map(|index| {
        let id = id(&format!("{scene}/{index}")).to_string();
        json!({"content_id": id, "text": "."})
    });
    let lines: Vec<_> = lines.collect();
    object(scene, "box", &[("dialogue", json!({"lines": lines}))])
}

fn script(scene: &str, code: &str) -> Json {
    object(scene, "script", &[("script", json!({"code": code}))])
}

fn lamp(scene: &str) -> Json {
    let place = json!({"position": [100, 200], "size": [200, 100]});
    let picture = json!({"image": "asset:lamp.png", "fit": "stretch"});
    object(scene, "lamp", &[("transform", place), ("sprite", picture)])
}

fn game(test: &str, scenes: Vec<(String, Json)>) -> Folder {
    let folder = project(test, scenes);
    let variable = |name: &str, kind: &str, default: Json| {
        json!({"id": id(name).to_string(), "name": name, "type": kind, "default": default,
            "scope": "game"})
    };
    let all = [
        variable("dice", "int", json!(0)),
        variable("log", "string", json!("")),
    ];
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": all}),
    );
    folder
}

struct Stage {
    _folder: Folder,
    play: Play,
    motion: Motion,
    notes: Notes,
    time: f32,
}

impl Stage {
    fn new(folder: Folder) -> Self {
        let notes = Notes::default();
        let saves = Arc::<MemoryStorage>::default();
        let play = start_with(&folder, &saves, None, Box::new(notes.clone())).unwrap();
        let mut stage = Self {
            _folder: folder,
            play,
            motion: Motion::default(),
            notes,
            time: 1.0,
        };
        stage.look();
        stage
    }

    fn look(&mut self) {
        // Nothing may jump, however few frames went by.
        for _ in 0..3 {
            self.play.step(0.0);
            let image = |_: &str| Some((TextureId(1), [100, 100]));
            self.motion.refresh(&self.play, image);
            self.lamp(0.0);
        }
    }

    fn next(&mut self) {
        self.play.advance();
        self.look();
    }

    /// Where the lamp is, how large, and how solid, so many seconds later.
    fn lamp(&mut self, later: f32) -> Option<[f32; 4]> {
        self.time += later;
        let now = Duration::from_secs_f32(self.time);
        let image = |_: &str| Some((TextureId(1), [100, 100]));
        let list = self.motion.draw(now, image);
        let quad = list.quads.iter().find(|quad| quad.texture.is_some())?;
        let [x, y] = quad.transform.apply([quad.rect.x, quad.rect.y]);
        let [far, _] = quad
            .transform
            .apply([quad.rect.x + quad.rect.w, quad.rect.y]);
        Some([x, y, far - x, quad.color[3]].map(|one| (one * 100.0).round() / 100.0))
    }

    fn value(&self, name: &str) -> String {
        self.play.variable(name).unwrap()
    }

    /// What was ordered, without the ends of voices.
    fn heard(&self) -> Vec<Order> {
        let mut orders = self.notes.take();
        orders
            .retain(|order| !matches!(order, Order::Stop(Channel::Voice, _) | Order::DropWaiting));
        orders
    }
}

#[test]
fn a_script_moves_what_is_seen() {
    let code = "function on_line(line)
        if line == 2 then
            rowl.set('lamp', 'transform.position', {300, 200}, 2)
            rowl.set('lamp', 'sprite.opacity', 0.5, 1)
        elseif line == 3 then
            rowl.set('lamp', 'transform.position', {0, 0})
        elseif line == 4 then
            rowl.set('lamp', 'sprite.opacity', 0, 1)
        end
    end";
    let a = [lamp("a"), script("a", code), say("a", 5)];
    let mut stage = Stage::new(game("moves", vec![scene("a", &a, &[])]));
    assert_eq!(stage.lamp(0.0), Some([100.0, 200.0, 200.0, 1.0]));
    assert!(!stage.motion.moves());
    stage.next();
    assert_eq!(stage.lamp(0.0), Some([100.0, 200.0, 200.0, 1.0]));
    assert!(stage.motion.moves());
    assert_eq!(stage.lamp(0.5), Some([150.0, 200.0, 200.0, 0.75]));
    // Nothing begins again when the scene is only looked at.
    stage.look();
    assert_eq!(stage.lamp(0.5), Some([200.0, 200.0, 200.0, 0.5]));
    stage.play.save("way");
    stage.look();
    // At once, from the middle of the way.
    stage.next();
    assert_eq!(stage.lamp(0.0), Some([0.0, 0.0, 200.0, 0.5]));
    stage.next();
    assert_eq!(stage.lamp(0.0), Some([0.0, 0.0, 200.0, 0.5]));
    assert_eq!(stage.lamp(0.5), Some([0.0, 0.0, 200.0, 0.25]));
    assert_eq!(stage.lamp(0.6), None);
    assert!(!stage.motion.moves());
    // The way there is not gone again.
    stage.play.back();
    stage.look();
    assert_eq!(stage.lamp(0.0), Some([0.0, 0.0, 200.0, 0.5]));
    stage.play.load("way");
    stage.look();
    assert_eq!(stage.lamp(0.0), Some([300.0, 200.0, 200.0, 0.5]));
    assert!(!stage.motion.moves());
    stage.play.back();
    stage.look();
    assert_eq!(stage.lamp(0.0), Some([100.0, 200.0, 200.0, 1.0]));
}

#[test]
fn a_scene_begins_with_what_its_script_changes() {
    let code = "function on_enter()
        local before = rowl.get('lamp', 'transform.scale')
        rowl.set('lamp', 'transform.scale', before * 2, 1)
        rowl.set('lamp', 'sprite.opacity', 0, 2)
        rowl.var_set('log', tostring(rowl.get('lamp', 'transform.scale')) .. rowl.scene)
    end";
    let a = [lamp("a"), script("a", code), say("a", 1)];
    let mut stage = Stage::new(game("begins", vec![scene("a", &a, &[])]));
    assert_eq!(stage.value("log"), "2a");
    assert_eq!(stage.lamp(0.0), Some([100.0, 200.0, 200.0, 1.0]));
    assert_eq!(stage.lamp(1.0), Some([0.0, 150.0, 400.0, 0.5]));
    assert_eq!(stage.lamp(1.0), None);
    stage.play.save("1");
    stage.look();
    stage.play.load("1");
    stage.look();
    assert_eq!(stage.lamp(0.0), None);
}

#[test]
fn what_a_script_gets_wrong_is_told_and_changes_nothing() {
    for (code, why) in [
        (
            "rowl.set('door', 'transform.scale', 1)",
            "no object of this scene is named `door`",
        ),
        (
            "rowl.set('lamp', 'scale', 1)",
            "one looks like `transform.position`",
        ),
        (
            "rowl.set('lamp', 'camera.zoom', 1)",
            "`lamp` has no `camera`",
        ),
        (
            "rowl.set('lamp', 'sprite.size', 1)",
            "`sprite` has no field `size`",
        ),
        (
            "rowl.set('lamp', 'transform.scale', 'x')",
            "does not fit `transform.scale`",
        ),
        (
            "rowl.set('lamp', 'transform.enter', {})",
            "cannot be changed while the game runs",
        ),
    ] {
        let code =
            format!("function on_enter()\nrowl.set('lamp', 'transform.scale', 5)\n{code}\nend");
        let a = [lamp("a"), script("a", &code), say("a", 1)];
        let mut stage = Stage::new(game("wrong", vec![scene("a", &a, &[])]));
        let told = stage.play.problems().join("\n");
        assert!(
            told.contains("script:3") && told.contains(why),
            "{code}: {told}"
        );
        assert_eq!(stage.lamp(0.0), Some([100.0, 200.0, 200.0, 1.0]));
    }
}

#[test]
fn a_script_is_heard_once() {
    let code = "function on_enter()
        rowl.play('dawn.ogg', {channel = 'music', gain = 0.5, seconds = 2, filter = 'cave'})
        rowl.play('rain.ogg', {channel = 'ambience', bed = 'rain'})
        rowl.play('door.ogg', {pitch = 2})
    end
    function on_line(line)
        if line == 2 then
            rowl.stop('music', {seconds = 3})
            rowl.stop('ambience', {bed = 'rain'})
            rowl.stop('sound')
        end
    end";
    let a = [script("a", code), say("a", 3)];
    let mut stage = Stage::new(game("heard", vec![scene("a", &a, &[])]));
    let door = Order::Play(Sound {
        asset: "asset:door.ogg".into(),
        channel: Channel::Sound,
        gain: 1.0,
        pitch: 2.0,
        delay: 0.0,
        from: 0.0,
        speaks: false,
        slot: None,
    });
    let dawn = Music {
        asset: "asset:dawn.ogg".into(),
        from: 0.0,
        gain: 0.5,
        looped: true,
        filter: Filter::Cave,
    };
    let rain = Bed {
        asset: "asset:rain.ogg".into(),
        gain: 1.0,
        filter: Filter::None,
    };
    let rain = |seconds| Order::Bed("rain".into(), Some(rain.clone()), seconds);
    let mut orders = stage.heard();
    orders.retain(|order| !matches!(order, Order::Stop(..)));
    let music = |change| Order::Music(Some(dawn.clone()), change);
    assert_eq!(orders, [door, music(Change::Cross(2.0)), rain(1.0)]);
    stage.play.save("1");
    stage.look();
    stage.next();
    let ends = [
        Order::Stop(Channel::Sound, 0.05),
        Order::Music(None, Change::Cross(3.0)),
        Order::Bed("rain".into(), None, 0.05),
    ];
    assert_eq!(stage.heard(), ends);
    // What goes on is there again, but the door does not slam once more.
    let back = [music(Change::Cross(0.3)), rain(0.3)];
    stage.play.back();
    stage.look();
    assert_eq!(stage.heard(), back);
    stage.next();
    assert_eq!(stage.heard(), ends);
    stage.play.load("1");
    stage.look();
    assert_eq!(stage.heard(), back);
    assert_eq!(stage.play.problems(), Vec::<String>::new());
}

#[test]
fn every_channel_can_be_named() {
    for channel in Channel::ALL {
        let code = format!("rowl.play('a.ogg', {{channel = '{}'}})", channel.name());
        let a = [script("a", &code), say("a", 1)];
        let stage = Stage::new(game("channel", vec![scene("a", &a, &[])]));
        assert_eq!(stage.play.problems(), Vec::<String>::new());
    }
}

#[test]
fn dice_fall_the_same_again() {
    let code = "function on_line(line)
        rowl.var_set('dice', math.random(1, 1000000000))
    end";
    let a = [script("a", code), say("a", 9)];
    let folder = || game("dice", vec![scene("a", &a, &[])]);
    let mut stage = Stage::new(folder());
    stage.next();
    stage.play.save("1");
    stage.look();
    let throw = |stage: &mut Stage| {
        stage.next();
        stage.value("dice")
    };
    let first = [throw(&mut stage), throw(&mut stage), throw(&mut stage)];
    assert!(first[0] != first[1] && first[1] != first[2]);
    stage.play.load("1");
    stage.look();
    assert_eq!([(); 3].map(|()| throw(&mut stage)), first);
    stage.play.back();
    stage.look();
    assert_eq!(stage.value("dice"), first[1]);
    assert_eq!(throw(&mut stage), first[2]);
    // Another game has other luck.
    let other = Stage::new(folder());
    let again = Stage::new(folder());
    assert_ne!(other.value("dice"), again.value("dice"));
}

#[test]
fn the_project_has_a_script_for_every_scene() {
    let log = |word: &str| format!("rowl.var_set('log', rowl.var_get('log') .. '{word} ')");
    let code = format!(
        "rowl.on('enter', function() {} end)
        rowl.on('exit', function() {} end)
        rowl.on('choice', function(e) {} rowl.var_set('dice', e.option) end)",
        log("<"),
        log(">"),
        log("?")
    );
    let own = format!(
        "function on_enter() {} end function on_exit() {} end",
        log("a"),
        log("z")
    );
    let options: Vec<_> = ["x", "y"]
        .iter()
        .map(|name| json!({"id": id(name).to_string(), "text": name, "to": id("b").to_string()}))
        .collect();
    let choice = object("a", "choice", &[("choice", json!({"options": options}))]);
    let a = [script("a", &own), say("a", 1), choice];
    let scenes = vec![scene("a", &a, &[]), scene("b", &[say("b", 1)], &[])];
    let folder = game("global", scenes);
    let path = folder.0.join("project.rowl.json");
    let info = std::fs::read_to_string(&path).unwrap();
    let mut info: Json = serde_json::from_str(&info).unwrap();
    info["script"] = json!("asset:scripts/game.luau");
    std::fs::write(&path, info.to_string()).unwrap();
    std::fs::create_dir_all(folder.0.join("assets/scripts")).unwrap();
    std::fs::write(folder.0.join("assets/scripts/game.luau"), code).unwrap();
    let mut stage = Stage::new(folder);
    stage.next();
    stage.play.choose(1);
    stage.look();
    assert_eq!(stage.play.problems(), Vec::<String>::new());
    assert_eq!(stage.value("log"), "< a ? z > < ");
    assert_eq!(stage.value("dice"), "2");
}

#[test]
fn a_script_steers_the_camera() {
    let code = "function on_line(line)
        if line == 2 then rowl.set('camera', 'camera.position', {200, 0}, 0.5) end
        if line == 3 then rowl.set('camera', 'camera.position', {0, 0}) end
    end";
    let own = json!({"pan_duration": 2, "zoom_duration": 2});
    let camera = object("a", "camera", &[("camera", own)]);
    let a = [lamp("a"), camera, script("a", code), say("a", 3)];
    let mut stage = Stage::new(game("camera", vec![scene("a", &a, &[])]));
    assert_eq!(stage_x(&mut stage, 3.0), 100.0);
    stage.next();
    let mut x = |later| stage_x(&mut stage, later);
    assert_eq!(
        [x(0.0), x(0.25), x(0.25), x(0.25)],
        [100.0, 0.0, -100.0, -100.0]
    );
    stage.next();
    assert_eq!(stage_x(&mut stage, 0.0), 100.0);
}

fn stage_x(stage: &mut Stage, later: f32) -> f32 {
    stage.lamp(later).unwrap()[0]
}

#[test]
fn what_a_script_says_about_the_loudness_stays() {
    let music = |scene: &str, gain: f64, name: &str| {
        let data = json!({"track": format!("asset:{name}.ogg"), "gain": gain});
        object(scene, "music", &[("music", data)])
    };
    let quiet = "rowl.on('enter', function()
        rowl.play('one.ogg', {channel = 'music', gain = 0.25})
    end)";
    let a = [music("a", 0.5, "one"), script("a", quiet), say("a", 1)];
    let b = [music("b", 0.75, "two"), say("b", 1)];
    let scenes = vec![scene("a", &a, &["b"]), scene("b", &b, &[])];
    let mut stage = Stage::new(game("loudness", scenes));
    let music = |stage: &Stage| {
        let mut gains = Vec::new();
        for order in stage.heard() {
            match order {
                Order::Music(Some(music), _) => gains.push((music.asset, music.gain)),
                Order::MusicSound { gain, .. } => gains.push((String::new(), gain)),
                _ => {}
            }
        }
        gains
    };
    let one = [("asset:one.ogg".to_owned(), 0.25)];
    assert_eq!(music(&stage), one);
    stage.play.save("1");
    stage.look();
    stage.next();
    assert_eq!(music(&stage), [("asset:two.ogg".to_owned(), 0.75)]);
    stage.play.load("1");
    stage.look();
    assert_eq!(music(&stage), one);
}

#[test]
fn what_is_stopped_begins_anew() {
    let code = "function on_line(line)
        if line == 2 then
            rowl.stop('music') rowl.play('one.ogg', {channel = 'music'})
            rowl.stop('ambience') rowl.play('rain.ogg', {channel = 'ambience'})
        end
    end
    function on_enter()
        rowl.play('one.ogg', {channel = 'music'})
        rowl.play('rain.ogg', {channel = 'ambience'})
    end";
    let a = [script("a", code), say("a", 2)];
    let mut stage = Stage::new(game("anew", vec![scene("a", &a, &[])]));
    stage.heard();
    stage.next();
    // The rain never stopped, as far as anybody can hear.
    let orders = stage.heard();
    assert!(
        matches!(&orders[..], [Order::Music(Some(_), _)]),
        "{orders:?}"
    );
}

#[test]
fn a_game_that_nobody_sees_is_not_heard() {
    let a = [say("a", 1)];
    let mut stage = Stage::new(game("rest", vec![scene("a", &a, &[])]));
    stage.heard();
    stage.play.rest(true);
    stage.play.rest(false);
    assert_eq!(stage.heard(), [Order::Suspend(true), Order::Suspend(false)]);
}

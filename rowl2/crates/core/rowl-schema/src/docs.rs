use std::collections::BTreeMap;
use std::fmt;

use rowl_util::Id;
use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::doc::{Document, FORMAT_KEY, read_document, write_document};
use crate::error::DocError;
use crate::kinds::Kind;
use crate::object::object;
use crate::types::{ComponentType, IfFalse, Scope, VarType};
use crate::value::{UniqueKeys, Value, read_unique};

object! {
    /// `project.rowl.json`
    Project = Project {
        /// Identity of the game; saves belong to it.
        id "id": Id = required,
        /// Name shown to the player.
        name "name": String = required,
        /// The author's own version text.
        version "version": String = required,
        /// Scene a new game starts in; `None` until the author picks one.
        start_scene "start_scene": Option<Id> = or(None),
        /// Design resolution, width and height.
        resolution "resolution": [u32; 2] = required,
        /// Language codes the game ships, the first is the default.
        languages "languages": Vec<String> = or(Vec::new()),
        /// Mods in load order.
        mods "mods": Vec<String> = or(Vec::new()),
        /// What happens to a choice option whose condition fails, unless it says so itself.
        if_false "if_false": IfFalse = omit(IfFalse::Hidden),
        /// How many steps the player can go back; 0 switches it off.
        rollback_steps "rollback_steps": u32 = omit(50),
        /// The font of all texts that do not ask for another one: the path of a
        /// file in `assets/fonts` without its ending, or the name of a family in one. Without it the engine's own is used.
        font "font": Option<String> = omit(None),
        /// The picture that stands for the game among others, such as `asset:images/icon.png`.
        icon "icon": Option<String> = omit(None),
        /// What phones know the game by, such as `com.example.game`. It may not change any more once
        /// somebody has the game. Without it one is made of `id`.
        app_id "app_id": Option<String> = omit(None),
        /// A script file that runs in every scene, before the scripts of the scene.
        script "script": Option<String> = omit(None),
        /// The settings of a player who has not changed them: `volume_music`, `text_speed` and all
        /// others, those of the game itself among them. What is not here is as usual.
        settings "settings": BTreeMap<String, Value> = omit_map,
        /// The screens the player opens by itself, by what they are for, such as `title` and
        /// `pause`. `None` means that there is none. Without an entry it is the screen of that
        /// name, or else the engine's own.
        screens "screens": BTreeMap<String, Option<Id>> = omit_map,
        /// Signs saves, so that edited ones can be told apart. They still load.
        save_signing "save_signing": bool = omit(false),
        /// Players may add only mods that the author of the game signed.
        only_own_mods "only_own_mods": bool = omit(false),
        /// Raised by the editor after every completed save.
        revision "revision": u64 = required,
    }
}

impl Project {
    /// A new game with a new identity.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Id::new_v7(),
            name: name.into(),
            version: "0.1.0".to_owned(),
            start_scene: None,
            resolution: [1920, 1080],
            languages: Vec::new(),
            mods: Vec::new(),
            if_false: IfFalse::Hidden,
            rollback_steps: 50,
            font: None,
            icon: None,
            app_id: None,
            script: None,
            settings: BTreeMap::new(),
            screens: BTreeMap::new(),
            save_signing: false,
            only_own_mods: false,
            revision: 0,
            extra: BTreeMap::new(),
        }
    }
}

object! {
    /// `chapters/<name>/chapter.json`
    Chapter = Chapter {
        /// Identity of the chapter.
        id "id": Id = required,
        /// Title shown to the player.
        title "title": String = required,
        /// First scene of the chapter; `None` until the author picks one.
        start_scene "start_scene": Option<Id> = or(None),
        /// Position among the chapters.
        order "order": i64 = required,
        /// The player can choose it. Without `always` and `when` it opens as soon as the story was
        /// in it.
        selectable "selectable": bool = omit(false),
        /// What the player reads about it once it is open.
        text "text": String = omit(String::new()),
        /// For translations of `text`.
        text_id "text_content_id": Option<Id> = omit(None),
        /// Its picture, such as `asset:images/harbour.png`.
        image "image": Option<String> = omit(None),
        /// It is open from the start.
        always "always": bool = omit(false),
        /// It opens when this condition is met, whatever the player has reached.
        when "when": Option<String> = omit(None),
        /// The player does not see that there is something until it is open.
        hidden "hidden": bool = omit(false),
        /// What the player reads while it is closed.
        hint "hint": String = omit(String::new()),
        /// For translations of `hint`.
        hint_id "hint_content_id": Option<Id> = omit(None),
        /// What variables have when the player begins with it. The others have their defaults.
        values "values": Vec<ChapterValue> = omit(Vec::new()),
    }
}

object! {
    /// The value of a variable at the beginning of a chapter.
    ChapterValue {
        /// The variable.
        var "var": Option<Id> = or(None),
        /// Its value.
        value "value": Value = or(Value::Null),
    }
}

impl Chapter {
    /// A chapter that the player cannot choose.
    pub fn new(id: Id, title: impl Into<String>, order: i64) -> Self {
        Self {
            id,
            title: title.into(),
            start_scene: None,
            order,
            selectable: false,
            text: String::new(),
            text_id: None,
            image: None,
            always: false,
            when: None,
            hidden: false,
            hint: String::new(),
            hint_id: None,
            values: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}

object! {
    /// `chapters/<name>/<name>.scene.json`
    Scene = Scene {
        /// Identity of the scene.
        id "id": Id = required,
        /// Title used in the editor and in save labels.
        title "title": String = required,
        /// Chapter the scene belongs to.
        chapter "chapter": Id = required,
        /// Objects in drawing order.
        objects "objects": Vec<Object> = or(Vec::new()),
        /// Where the story goes next.
        flow "flow": Flow = or(Flow::default()),
    }
}

object! {
    /// An object of a scene.
    Object {
        /// Identity of the object.
        id "id": Id = required,
        /// Name shown in the editor.
        name "name": String = required,
        /// An inactive object stays in the file but does not run.
        active "active": bool = or(true),
        /// Object of the same scene that this one moves with; `None` at the top level.
        parent "parent": Option<Id> = or(None),
        /// Components in the order they were added.
        components "components": Vec<Component> = or(Vec::new()),
    }
}

object! {
    /// A component of an object.
    Component {
        /// Identity of the component.
        id "id": Id = required,
        /// Which schema describes `data`.
        type_name "type": ComponentType = required,
        /// A disabled component stays in the file but does not run.
        enabled "enabled": bool = or(true),
        /// Field values; the component schema checks them.
        data "data": BTreeMap<String, Value> = map,
    }
}

object! {
    /// Outgoing connections of a scene.
    #[derive(Default)]
    Flow {
        /// Tried in order; the first edge whose condition holds is taken.
        next "next": Vec<Edge> = or(Vec::new()),
    }
}

object! {
    /// A connection to another scene.
    Edge {
        /// Identity of the edge.
        id "id": Id = required,
        /// Target scene.
        to "to": Id = required,
        /// Condition; `None` always holds.
        when "when": Option<String> = or(None),
    }
}

object! {
    /// `characters/<name>.character.json`
    Character = Character {
        /// Identity of the character.
        id "id": Id = required,
        /// Name of the character.
        name "name": String = required,
    }
}

object! {
    /// `styles/<name>.style.json`
    Style = Style {
        /// Identity of the style.
        id "id": Id = required,
        /// Name of the style.
        name "name": String = required,
    }
}

object! {
    /// `ui/<name>.screen.json`
    Screen = Screen {
        /// Identity of the screen.
        id "id": Id = required,
        /// Name of the screen.
        name "name": String = required,
        /// What is on it.
        root "root": Option<ScreenNode> = omit(None),
        /// The height of the picture its sizes are meant for. It is scaled to that of the
        /// project; without one they are the same.
        height "height": Option<u32> = omit(None),
        /// Values for it by name, such as how many slots a page of it has. Whoever opens it may
        /// give others.
        values "values": BTreeMap<String, Value> = omit_map,
    }
}

object! {
    /// A part of a screen, with the parts in it. What can stand in `layout` and `look` is up to
    /// the interface of the game.
    ScreenNode {
        /// Identity of the part.
        id "id": Id = required,
        /// Such as `box`, `text`, `image`, `button`, `slider`, `check` or `meter`.
        type_name "type": String = required,
        /// Its text. `{name}` stands for a value.
        text "text": String = omit(String::new()),
        /// What it is called for a player who cannot see it, where its text does not tell.
        label "label": String = omit(String::new()),
        /// What a button does.
        action "do": String = omit(String::new()),
        /// More about what it does. A text that is only `{name}` stands for the value itself.
        with "with": BTreeMap<String, Value> = omit_map,
        /// Condition under which it is there; `None` always.
        when "when": Option<String> = omit(None),
        /// Condition under which it can be used; `None` always.
        enabled "enabled": Option<String> = omit(None),
        /// Name of a list. The part is there once for each entry, whose fields can be used in it.
        each "each": Option<String> = omit(None),
        /// Where it is and how large.
        layout "layout": BTreeMap<String, Value> = omit_map,
        /// How it looks.
        look "look": BTreeMap<String, Value> = omit_map,
        /// The parts in it, the last one on top.
        children "children": Vec<ScreenNode> = omit(Vec::new()),
    }
}

object! {
    /// `ui/theme.json`; its fields are not fixed yet and live in `extra`.
    #[derive(Default)]
    Theme = Theme {}
}

object! {
    /// `extras/achievements.json`: what a player can achieve, in the order the player sees.
    #[derive(Default)]
    Achievements = Achievements {
        /// All of them.
        achievements "achievements": Vec<Achievement> = omit(Vec::new()),
    }
}

object! {
    /// Something a player achieves once and keeps, in all saves. It is achieved when both `when`
    /// and `progress` are, as far as they are there.
    Achievement {
        /// Identity of the achievement; the profile of a player uses it, and translations of the
        /// name.
        id "id": Id = required,
        /// What it is called.
        name "name": String = required,
        /// What the player is told about it before.
        text "text": String = omit(String::new()),
        /// For translations of `text`.
        text_id "text_content_id": Option<Id> = omit(None),
        /// What the player is told once it is achieved; empty for the same as before.
        done_text "done_text": String = omit(String::new()),
        /// For translations of `done_text`.
        done_text_id "done_text_content_id": Option<Id> = omit(None),
        /// Its picture, such as `asset:images/cup.png`.
        icon "icon": Option<String> = omit(None),
        /// The player sees nothing but that there is something, until it is achieved.
        secret "secret": bool = omit(false),
        /// The condition.
        when "when": Option<String> = omit(None),
        /// How far the player is, as in a condition: `coins`, or `#endings` for the length of a list.
        progress "progress": Option<String> = omit(None),
        /// Where `progress` has to get to.
        target "target": f64 = omit(1.0),
        /// What stores call it, such as `steam`, `google_play` and `game_center`.
        platform_ids "platform_ids": BTreeMap<String, String> = omit_map,
    }
}

object! {
    /// `extras/items.json`: the things that a player can carry, in the order the bag shows.
    #[derive(Default)]
    Items = Items {
        /// The variable that holds what the player carries, a list of [`Item::key`]; empty for
        /// `inventory`.
        variable "variable": String = omit(String::new()),
        /// All of them.
        items "items": Vec<Item> = omit(Vec::new()),
    }
}

object! {
    /// Something that a player can carry.
    Item {
        /// Identity of the item; translations of the name use it.
        id "id": Id = required,
        /// What stands in the list, and in conditions such as `has(inventory, "key")`.
        key "key": String = required,
        /// What the player reads.
        name "name": String = required,
        /// What the player is told about it.
        text "text": String = omit(String::new()),
        /// For translations of `text`.
        text_id "text_content_id": Option<Id> = omit(None),
        /// Its picture, such as `asset:images/key.png`.
        icon "icon": Option<String> = omit(None),
    }
}

object! {
    /// `extras/chats.json`: the conversations on the phone of the story.
    #[derive(Default)]
    Chats = Chats {
        /// All of them.
        chats "chats": Vec<Chat> = omit(Vec::new()),
    }
}

object! {
    /// A conversation on a phone. Lines belong to it by the field `chat` of their component.
    Chat {
        /// Identity of the conversation; translations of the name use it.
        id "id": Id = required,
        /// Who the player writes with, or what a group is called.
        name "name": String = required,
        /// Its picture, such as `asset:images/ada.png`.
        icon "icon": Option<String> = omit(None),
        /// The character whose messages are those of the player. Without one they are the lines
        /// that nobody says.
        me "me": Option<Id> = omit(None),
    }
}

object! {
    /// `extras/gallery.json`: pictures of the story to look at again, in the order the player sees.
    #[derive(Default)]
    Gallery = Gallery {
        /// All of them.
        pictures "pictures": Vec<GalleryPicture> = omit(Vec::new()),
    }
}

object! {
    /// An entry of the gallery. Without `always` and `when` each of its images opens as soon as the
    /// player has seen it in the story.
    GalleryPicture {
        /// Identity of the entry; the profile of a player uses it, and translations of the name.
        id "id": Id = required,
        /// What it is called.
        name "name": String = required,
        /// What the player reads about it once it is open.
        text "text": String = omit(String::new()),
        /// For translations of `text`.
        text_id "text_content_id": Option<Id> = omit(None),
        /// The same picture in all its forms, such as `asset:images/beach.png`.
        images "images": Vec<String> = omit(Vec::<String>::new()),
        /// It is open from the start.
        always "always": bool = omit(false),
        /// It opens when this condition is met, whatever the player has seen.
        when "when": Option<String> = omit(None),
        /// The player does not see that there is something until it is open.
        hidden "hidden": bool = omit(false),
        /// What the player reads while it is closed.
        hint "hint": String = omit(String::new()),
        /// For translations of `hint`.
        hint_id "hint_content_id": Option<Id> = omit(None),
    }
}

object! {
    /// `extras/music-room.json`: music of the story to hear again, in the order the player sees.
    #[derive(Default)]
    MusicRoom = MusicRoom {
        /// All of it.
        tracks "tracks": Vec<Track> = omit(Vec::new()),
    }
}

object! {
    /// An entry of the music room. Without `always` and `when` it opens as soon as the player has
    /// heard it in the story.
    Track {
        /// Identity of the entry; the profile of a player uses it, and translations of the name.
        id "id": Id = required,
        /// What it is called.
        name "name": String = required,
        /// Who made it.
        artist "artist": String = omit(String::new()),
        /// What the player reads about it once it is open.
        text "text": String = omit(String::new()),
        /// For translations of `text`.
        text_id "text_content_id": Option<Id> = omit(None),
        /// Its file, such as `asset:audio/theme.ogg`.
        track "track": String = omit(String::new()),
        /// Its picture, such as `asset:images/cover.png`.
        icon "icon": Option<String> = omit(None),
        /// It is open from the start.
        always "always": bool = omit(false),
        /// It opens when this condition is met, whatever the player has heard.
        when "when": Option<String> = omit(None),
        /// The player does not see that there is something until it is open.
        hidden "hidden": bool = omit(false),
        /// What the player reads while it is closed.
        hint "hint": String = omit(String::new()),
        /// For translations of `hint`.
        hint_id "hint_content_id": Option<Id> = omit(None),
    }
}

object! {
    /// `extras/endings.json`: how the story can end, in the order the player sees.
    #[derive(Default)]
    Endings = Endings {
        /// All of them.
        endings "endings": Vec<Ending> = omit(Vec::new()),
    }
}

object! {
    /// An end of the story. Without `when` it opens as soon as the player has reached its scene.
    Ending {
        /// Identity of the entry; the profile of a player uses it, and translations of the name.
        id "id": Id = required,
        /// What it is called.
        name "name": String = required,
        /// What the player reads about it once it is open.
        text "text": String = omit(String::new()),
        /// For translations of `text`.
        text_id "text_content_id": Option<Id> = omit(None),
        /// Its picture, such as `asset:images/harbour.png`.
        image "image": Option<String> = omit(None),
        /// The scene that is this end.
        scene "scene": Option<Id> = omit(None),
        /// It opens when this condition is met, whatever the player has reached.
        when "when": Option<String> = omit(None),
        /// The player does not see that there is something until it is open.
        hidden "hidden": bool = omit(false),
        /// What the player reads while it is closed.
        hint "hint": String = omit(String::new()),
        /// For translations of `hint`.
        hint_id "hint_content_id": Option<Id> = omit(None),
        /// The player can see its scene again.
        replay "replay": bool = omit(true),
    }
}

object! {
    /// `.rowl-editor/layout.json`, never shipped with a game; its fields live in `extra`.
    #[derive(Default)]
    EditorLayout = EditorLayout {}
}

object! {
    /// `redirects.json`: where saves of a deleted scene continue.
    #[derive(Default)]
    Redirects = Redirects {
        /// Deleted scene to the scene that replaces it.
        redirects "redirects": BTreeMap<Id, Id> = map,
    }
}

object! {
    /// `locales/<locale>.json`
    #[derive(Default)]
    Locale = Locale {
        /// Language code, the same as the file name.
        locale "locale": String = required,
        /// What the language calls itself, for the player who looks for it.
        name "name": String = omit(String::new()),
        /// Words of the screens by name: `{word_start}` in a screen shows `start`.
        words "words": BTreeMap<String, String> = omit_map,
        /// Translations by content id.
        entries "entries": BTreeMap<Id, LocaleEntry> = map,
    }
}

object! {
    /// The translation of one line, or of anything else that has an id: an option, the name of a
    /// character, the title of a scene, a part of a screen.
    LocaleEntry {
        /// The translated line.
        text "text": String = required,
        /// The translated speaker name, if it differs per line.
        speaker "speaker": Option<String> = omit(None),
        /// Description for screen readers.
        alt_text "alt_text": Option<String> = omit(None),
        /// What the author had written when this was translated. If it is something else now,
        /// somebody has to look at the translation again.
        source "source": Option<String> = omit(None),
    }
}

object! {
    /// `variables.json`
    #[derive(Default)]
    Variables = Variables {
        /// Declarations in the author's order.
        variables "variables": Vec<Variable> = or(Vec::new()),
    }
}

object! {
    /// The declaration of one variable.
    Variable {
        /// Identity of the variable; saves use it, so the name may change.
        id "id": Id = required,
        /// Name used in conditions and scripts.
        name "name": String = required,
        /// Type of the value.
        type_name "type": VarType = required,
        /// Value at the start of a game.
        default "default": Value = required,
        /// How long the value lives.
        scope "scope": Scope = omit(Scope::Game),
    }
}

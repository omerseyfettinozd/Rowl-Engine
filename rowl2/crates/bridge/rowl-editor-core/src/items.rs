//! What a player can carry, who writes on the phone of the story, the gallery, the music room and the
//! ends.

use rowl_schema::ProjectFile;
use rowl_util::{Id, slug};
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::model::key;
use crate::work::{Target, Work};

const FILE: &str = "extras/items.json";
const CHATS: &str = "extras/chats.json";
const GALLERY: &str = "extras/gallery.json";
const MUSIC_ROOM: &str = "extras/music-room.json";
const ENDINGS: &str = "extras/endings.json";
/// The variable for the bag, as long as the author names no other one.
const BAG: &str = "inventory";

fn name_extra(new: &mut Json, id: Id, name: &str) {
    new["id"] = id.to_string().into();
    new["name"] = name.into();
    for text in ["text", "hint"] {
        new[format!("{text}_content_id")] = Id::new_v7().to_string().into();
    }
}

impl Work<'_> {
    pub(crate) fn add_item(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
    ) -> Result<(), EditError> {
        let mut new = self.begin_as(FILE, like)?;
        let key_of = self.free_key(&slug(name).replace('-', "_"));
        new["id"] = id.to_string().into();
        new["key"] = key_of.into();
        new["name"] = name.into();
        new["text_content_id"] = Id::new_v7().to_string().into();
        self.make_bag()?;
        self.add_entry(FILE, "items", &new)
    }

    pub(crate) fn add_chat(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
    ) -> Result<(), EditError> {
        let mut new = self.begin_as(CHATS, like)?;
        new["id"] = id.to_string().into();
        new["name"] = name.into();
        self.add_entry(CHATS, "chats", &new)
    }

    pub(crate) fn add_picture(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
        images: Vec<String>,
    ) -> Result<(), EditError> {
        let mut new = self.begin_as(GALLERY, like)?;
        name_extra(&mut new, id, name);
        if !images.is_empty() {
            new["images"] = images.into();
        }
        self.add_entry(GALLERY, "pictures", &new)
    }

    pub(crate) fn add_track(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
        track: Option<String>,
    ) -> Result<(), EditError> {
        let mut new = self.begin_as(MUSIC_ROOM, like)?;
        name_extra(&mut new, id, name);
        if let Some(track) = track {
            new["track"] = track.into();
        }
        self.add_entry(MUSIC_ROOM, "tracks", &new)
    }

    pub(crate) fn add_ending(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
        scene: Option<Id>,
    ) -> Result<(), EditError> {
        let mut new = self.begin_as(ENDINGS, like)?;
        name_extra(&mut new, id, name);
        if let Some(scene) = scene {
            new["scene"] = scene.to_string().into();
        }
        self.add_entry(ENDINGS, "endings", &new)
    }

    /// What a new entry of a file has from another one.
    fn begin_as(&mut self, file: &str, like: Option<Id>) -> Result<Json, EditError> {
        let Some(like) = like else {
            return Ok(json!({}));
        };
        let place = self.model.place(like)?.clone();
        let own = self.json(&place)?.filter(|_| place.file == file);
        own.ok_or_else(|| EditError::NotFound(format!("{like} in {file}")))
    }

    fn add_entry(&mut self, file: &str, list: &str, new: &Json) -> Result<(), EditError> {
        let mut place = self.find(&Target::File(file.to_owned()))?;
        place.way.push(key(list));
        let count = match self.json(&place)? {
            Some(Json::Array(all)) => all.len(),
            _ => 0,
        };
        self.insert(&place, count, new)
    }

    /// A key that no other item has.
    fn free_key(&self, wanted: &str) -> String {
        let taken = |key: &str| {
            let mut files = self.model.read.values();
            files.any(|file| match file {
                ProjectFile::Items(all) => all.items.iter().any(|own| own.key == key),
                _ => false,
            })
        };
        let mut keys = (2..).map(|number| format!("{wanted}_{number}"));
        match taken(wanted) {
            true => keys.find(|key| !taken(key)).unwrap_or_default(),
            false => wanted.to_owned(),
        }
    }

    /// The variable for the bag, unless there is one.
    fn make_bag(&mut self) -> Result<(), EditError> {
        let named = match self.model.read.get(FILE) {
            Some(ProjectFile::Items(all)) => all.variable.trim(),
            _ => "",
        };
        let name = if named.is_empty() { BAG } else { named }.to_owned();
        let there = self.model.read.values().any(|file| match file {
            ProjectFile::Variables(all) => all.variables.iter().any(|own| own.name == name),
            _ => false,
        });
        if there {
            return Ok(());
        }
        self.add_variable(Id::new_v7(), &name, "list<string>", None)
    }
}

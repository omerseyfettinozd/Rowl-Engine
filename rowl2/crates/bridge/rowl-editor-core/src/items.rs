//! What a player can carry.

use rowl_schema::ProjectFile;
use rowl_util::{Id, slug};
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::model::key;
use crate::work::{Target, Work};

const FILE: &str = "extras/items.json";
/// The variable for the bag, as long as the author names no other one.
const BAG: &str = "inventory";

impl Work<'_> {
    pub(crate) fn add_item(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
    ) -> Result<(), EditError> {
        let mut new = match like {
            Some(like) => {
                let place = self.model.place(like)?.clone();
                let own = self.json(&place)?.filter(|_| place.file == FILE);
                own.ok_or_else(|| EditError::NotFound(format!("the item {like}")))?
            }
            None => json!({}),
        };
        let key_of = self.free_key(&slug(name).replace('-', "_"));
        new["id"] = id.to_string().into();
        new["key"] = key_of.into();
        new["name"] = name.into();
        new["text_content_id"] = Id::new_v7().to_string().into();
        self.make_bag()?;
        let mut place = self.find(&Target::File(FILE.to_owned()))?;
        place.way.push(key("items"));
        let count = match self.json(&place)? {
            Some(Json::Array(all)) => all.len(),
            _ => 0,
        };
        self.insert(&place, count, &new)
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

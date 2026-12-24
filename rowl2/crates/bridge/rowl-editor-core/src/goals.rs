//! The achievements of a game.

use rowl_util::Id;
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::model::key;
use crate::work::{Target, Work};

const FILE: &str = "extras/achievements.json";

impl Work<'_> {
    pub(crate) fn add_achievement(
        &mut self,
        id: Id,
        name: &str,
        like: Option<Id>,
    ) -> Result<(), EditError> {
        let mut new = match like {
            Some(like) => {
                let place = self.model.place(like)?.clone();
                let own = self.json(&place)?.filter(|_| place.file == FILE);
                own.ok_or_else(|| EditError::NotFound(format!("the achievement {like}")))?
            }
            None => json!({}),
        };
        new["id"] = id.to_string().into();
        new["name"] = name.into();
        for text in ["text", "done_text"] {
            new[format!("{text}_content_id")] = Id::new_v7().to_string().into();
        }
        // A store knows each only once.
        if let Some(own) = new.as_object_mut() {
            own.remove("platform_ids");
        }
        let mut place = self.find(&Target::File(FILE.to_owned()))?;
        place.way.push(key("achievements"));
        let count = match self.json(&place)? {
            Some(Json::Array(all)) => all.len(),
            _ => 0,
        };
        self.insert(&place, count, &new)
    }
}

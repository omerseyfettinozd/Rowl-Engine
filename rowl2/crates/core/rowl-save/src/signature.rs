use std::fmt;

use rowl_schema::{Document, Save};
use rowl_util::Id;

/// The key a game signs its saves with.
///
/// It ships with the game, so it stops casual editing and not a determined attacker. Nothing
/// of value may depend on it alone.
#[derive(Clone)]
pub struct SaveKey([u8; 32]);

impl fmt::Debug for SaveKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SaveKey(..)")
    }
}

impl SaveKey {
    /// The key of one game, from a secret that the export wrote into it.
    pub fn new(game: Id, secret: &[u8]) -> Self {
        let mut hasher = blake3::Hasher::new_derive_key("rowl 2026-12-23 save signature v1");
        // The id has a fixed length, so the two parts cannot run into each other.
        hasher.update(game.to_string().as_bytes());
        hasher.update(secret);
        Self(*hasher.finalize().as_bytes())
    }

    /// The hash of everything but the signature. Two files with the same content agree, however
    /// they are laid out.
    fn hash(&self, save: &Save) -> blake3::Hash {
        let mut plain = save.clone();
        plain.signature = None;
        blake3::keyed_hash(&self.0, &plain.to_json())
    }

    /// Signs a save; to be done last.
    pub fn sign(&self, save: &mut Save) {
        save.signature = Some(self.hash(save).to_hex().to_string());
    }

    /// Whether nobody edited the save. An unsigned one counts as edited, as does one whose game
    /// was once loaded from an edited one.
    ///
    /// When this is `false`, load the save all the same, set [`Save::modified`] in the saves that
    /// follow, and give no achievements.
    pub fn is_intact(&self, save: &Save) -> bool {
        let signature = save.signature.as_deref();
        let signature = signature.and_then(|hex| blake3::Hash::from_hex(hex).ok());
        // Hashes compare in constant time.
        !save.modified && signature.is_some_and(|signature| signature == self.hash(save))
    }
}

//! Embedded game files for the Web build (wasm32 only).
//!
//! `AssetSource::read` is synchronous, so a browser `fetch` cannot serve
//! the lazy reads (font, images, scenes) without blocking the JS thread.
//! The whole `game/` tree (about 680 KB before compression) is therefore
//! embedded at compile time. The list is explicit: the core loads
//! `project.rowl.json`, `redirects.json`, `variables.json`, every scene
//! and character manifest, the choice script, the font, both images and
//! both audio files.
 
 use slice_frame::AssetSource;
 
 const FILES: &[(&str, &[u8])] = &[
     ("project.rowl.json", include_bytes!("../../../game/project.rowl.json")),
     ("redirects.json", include_bytes!("../../../game/redirects.json")),
     ("variables.json", include_bytes!("../../../game/variables.json")),
     (
         "characters/evelyn.character.json",
         include_bytes!("../../../game/characters/evelyn.character.json"),
     ),
     (
         "characters/margot.character.json",
         include_bytes!("../../../game/characters/margot.character.json"),
     ),
     (
         "scenes/baslangic.scene.json",
         include_bytes!("../../../game/scenes/baslangic.scene.json"),
     ),
     (
         "scenes/guven.scene.json",
         include_bytes!("../../../game/scenes/guven.scene.json"),
     ),
     (
         "scenes/yalniz.scene.json",
         include_bytes!("../../../game/scenes/yalniz.scene.json"),
     ),
     (
         "scenes/gizli.scene.json",
         include_bytes!("../../../game/scenes/gizli.scene.json"),
     ),
     ("scripts/secim.luau", include_bytes!("../../../game/scripts/secim.luau")),
     (
         "assets/fonts/default.ttf",
         include_bytes!("../../../game/assets/fonts/default.ttf"),
     ),
     (
         "assets/images/meadow.jpg",
         include_bytes!("../../../game/assets/images/meadow.jpg"),
     ),
     (
         "assets/images/margot.jpg",
         include_bytes!("../../../game/assets/images/margot.jpg"),
     ),
     (
         "assets/audio/music_a.ogg",
         include_bytes!("../../../game/assets/audio/music_a.ogg"),
     ),
     (
         "assets/audio/sfx_0.ogg",
         include_bytes!("../../../game/assets/audio/sfx_0.ogg"),
     ),
 ];
 
/// `AssetSource` over the embedded `game/` files.
 pub struct WebAssetSource;
 
 impl AssetSource for WebAssetSource {
     fn read(&self, path: &str) -> Result<Vec<u8>, String> {
         for (p, bytes) in FILES {
             if *p == path {
                 return Ok(bytes.to_vec());
             }
         }
         Err(format!("{path}: gömülü web varlığı bulunamadı"))
     }
 }

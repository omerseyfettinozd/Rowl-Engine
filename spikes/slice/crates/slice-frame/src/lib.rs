//! Dikey dilim sözleşmesi: çekirdek (slice-core) ile oyuncu (slice-player) ve editör
//! köprüsü (slice-ffi) arasındaki tek arayüz. Oyuncu hikâye mantığı bilmez; yalnız
//! `Frame`'i çizer, `Input` gönderir. Çekirdek pencere/GPU/ses bilmez.
//!
//! Koordinatlar: tasarım çözünürlüğü 1920×1080 (16:9). Oyuncu bunu ekrana
//! sığdırır (letterbox); dokunma/fare konumunu bu uzaya çevirir.

use std::path::PathBuf;

/// Tasarım çözünürlüğü.
pub const DESIGN_W: f32 = 1920.0;
pub const DESIGN_H: f32 = 1080.0;

/// Proje içindeki bir varlık yolu, `asset:` önekiyle (`asset:images/meadow.jpg`).
/// Oyunun kök dizinine göredir (`game/assets/images/meadow.jpg`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageRef {
    pub asset: String,
}

/// Bir karakter görseli.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    /// Kararlı kimlik (karakter kimliği); oyuncu doku önbelleğinde ve geçişte kullanır.
    pub id: String,
    pub image: ImageRef,
    /// Yatay merkez, 0..1 (tasarım genişliğine oran).
    pub x: f32,
    /// Alt kenar, 0..1 (tasarım yüksekliğine oran; 1 = ekranın altı).
    pub y_bottom: f32,
    /// Yükseklik, tasarım yüksekliğine oran. Genişlik görselin oranından gelir.
    pub height: f32,
    pub flip_x: bool,
    /// RGBA çarpanı (doğrusal değil, sRGB 0..1).
    pub tint: [f32; 4],
}

/// Diyalog kutusu.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub speaker: Option<String>,
    pub speaker_color: [f32; 4],
    pub text: String,
    /// Satırın `content_id`'si (kayıt ve editör bunu kullanır).
    pub line_id: String,
}

/// Seçim düğmesi.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceButton {
    pub id: String,
    pub text: String,
    /// `false` ise kilitli gösterilir (`if_false: "locked"`); tıklanamaz.
    pub enabled: bool,
    pub hint: Option<String>,
}

/// İstenen müzik. Oyuncu bir öncekiyle karşılaştırır; değiştiyse geçiş yapar.
#[derive(Clone, Debug, PartialEq)]
pub struct MusicReq {
    pub asset: String,
    pub looped: bool,
    /// 0..1
    pub volume: f32,
}

/// Çekirdeğin o anki görünür durumu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// Görünür bir şey değiştiğinde artar. Oyuncu değişmediyse yeniden çizmez
    /// (bütçe: "durağan ekranda çizim yok").
    pub revision: u64,
    pub background: Option<ImageRef>,
    /// Arkadan öne sırayla çizilir.
    pub sprites: Vec<Sprite>,
    pub textbox: Option<TextBox>,
    pub choices: Vec<ChoiceButton>,
    /// Kısa bildirim (ör. "Hikâye güncellendi, en yakın noktadan devam ediliyor").
    pub notice: Option<String>,
    /// Hikâye bitti mi (son ekranı).
    pub ended: bool,
    pub music: Option<MusicReq>,
    /// Son `take_sfx` çağrısından beri tetiklenen tek seferlik efektler (varlık yolları).
    pub sfx: Vec<String>,
}

/// Oyuncudan çekirdeğe giden girdi.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// Sonraki satır (tıklama, dokunma, boşluk, Enter).
    Advance,
    /// Seçim düğmesi (`ChoiceButton::id`).
    Choose(String),
    /// Kayıt yuvasına yaz (1..).
    Save(u32),
    /// Kayıt yuvasından yükle.
    Load(u32),
    /// Baştan başla.
    Restart,
}

/// Varlık okuyucu: masaüstünde dosya sistemi, Android'de APK `assets/`.
/// Yol `game/` köküne göredir: `project.rowl.json`, `scenes/a.scene.json`, `assets/images/x.jpg`.
pub trait AssetSource: Send + Sync {
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
}

/// Dosya sistemi kaynağı (masaüstü, bot, Android'de `adb push` ile başsız koşu).
pub struct DirSource(pub PathBuf);

impl AssetSource for DirSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.0.join(path)).map_err(|e| format!("{path}: {e}"))
    }
}

/// `asset:images/x.jpg` → `assets/images/x.jpg`.
pub fn asset_path(asset: &str) -> String {
    format!("assets/{}", asset.strip_prefix("asset:").unwrap_or(asset))
}

/// Çekirdeğin oyuncuya ve editör köprüsüne verdiği yüz.
pub trait Game {
    fn frame(&self) -> &Frame;
    /// Girdi uygular. Hata metni oyuncuya `notice` olarak da yansıtılır.
    fn input(&mut self, input: Input) -> Result<(), String>;
    /// Zaman ilerletir (saniye). Oynama süresi ve zamanlı olaylar için.
    fn tick(&mut self, dt: f32);
    /// Tek seferlik efektleri alır ve `Frame::sfx`'i boşaltır.
    fn take_sfx(&mut self) -> Vec<String>;
    /// Writes one telemetry event whose `fields` are an already-serialized
    /// JSON object. The default drops the event (games without a telemetry
    /// sink); the core implementation forwards it to its single sink so
    /// sequence numbers stay monotonic per session.
    fn telemetry_event_json(&mut self, _name: &str, _fields_json: &str) {}
}

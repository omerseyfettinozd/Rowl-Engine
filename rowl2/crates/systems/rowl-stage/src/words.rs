//! The words in the engine's own screens, until the catalogs of `rowl-l10n` bring them.

use rowl_schema::Project;

/// Name, English, Turkish.
const WORDS: [[&str; 3]; 51] = [
    ["start", "New game", "Yeni oyun"],
    ["continue", "Continue", "Devam et"],
    ["resume", "Resume", "Oyuna dön"],
    ["step_back", "One step back", "Bir adım geri"],
    ["to_title", "Main menu", "Ana menü"],
    ["quit", "Quit", "Çıkış"],
    ["paused", "Paused", "Duraklatıldı"],
    ["ask_quit", "Quit the game?", "Oyundan çıkılsın mı?"],
    [
        "ask_leave",
        "Go to the main menu?",
        "Ana menüye dönülsün mü?",
    ],
    ["kept", "Your place is saved.", "Kaldığın yer kaydedilir."],
    ["yes", "Yes", "Evet"],
    ["no", "No", "Hayır"],
    [
        "not_loaded",
        "No save could be loaded.",
        "Hiçbir kayıt açılamadı.",
    ],
    ["close", "Close", "Kapat"],
    ["preferences", "Settings", "Ayarlar"],
    ["history", "History", "Geçmiş"],
    [
        "no_history",
        "Nothing was said yet.",
        "Henüz bir şey söylenmedi.",
    ],
    ["reading", "Text", "Metin"],
    ["sound", "Sound", "Ses"],
    ["text_speed", "Text speed", "Metin hızı"],
    [
        "text_at_once",
        "Show lines at once",
        "Satırı bir anda göster",
    ],
    [
        "auto_wait",
        "Automatic mode: waiting time",
        "Otomatik mod: bekleme",
    ],
    [
        "skip_unread",
        "Skip unread lines too",
        "Okunmamışları da atla",
    ],
    ["volume", "Everything", "Genel"],
    ["volume_music", "Music", "Müzik"],
    ["volume_sound", "Effects", "Efektler"],
    ["volume_voice", "Voices", "Konuşma"],
    ["volume_ambience", "Ambience", "Ortam"],
    ["volume_ui", "Menus", "Menü sesleri"],
    ["reset", "Defaults", "Varsayılana dön"],
    ["fullscreen", "Full screen", "Tam ekran"],
    ["save", "Save", "Kaydet"],
    ["load", "Load", "Yükle"],
    ["empty", "Empty", "Boş"],
    ["page", "Page", "Sayfa"],
    ["previous", "Previous", "Önceki"],
    ["next", "Next", "Sonraki"],
    ["delete", "Delete", "Sil"],
    ["auto", "Automatic", "Otomatik kayıt"],
    ["play_auto", "Automatic", "Otomatik"],
    ["play_skip", "Skip", "Atla"],
    ["quick", "Quick save", "Hızlı kayıt"],
    [
        "ask_overwrite",
        "Write over this save?",
        "Bu kaydın üstüne yazılsın mı?",
    ],
    ["ask_delete", "Delete this save?", "Bu kayıt silinsin mi?"],
    [
        "for_good",
        "It cannot be brought back.",
        "Geri getirilemez.",
    ],
    [
        "not_saved",
        "The game could not be saved.",
        "Oyun kaydedilemedi.",
    ],
    [
        "not_deleted",
        "The save could not be deleted.",
        "Kayıt silinemedi.",
    ],
    ["bad_broken", "This save is damaged.", "Bu kayıt bozuk."],
    [
        "bad_newer_version",
        "A newer version of the game wrote this.",
        "Oyunun daha yeni sürümüyle yazılmış.",
    ],
    [
        "bad_other_game",
        "This is a save of another game.",
        "Başka bir oyunun kaydı.",
    ],
    [
        "bad_file",
        "This file cannot be read.",
        "Bu dosya okunamıyor.",
    ],
];

/// The words in the language of a game, by name.
pub(crate) fn words(info: Option<&Project>) -> impl Iterator<Item = (&'static str, &'static str)> {
    let language = info.and_then(|info| info.languages.first());
    let turkish = language.is_some_and(|it| it == "tr" || it.starts_with("tr-"));
    WORDS
        .into_iter()
        .map(move |[name, english, own]| (name, if turkish { own } else { english }))
}

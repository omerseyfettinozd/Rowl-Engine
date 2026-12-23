//! The words in the engine's own screens, until the catalogs of `rowl-l10n` bring them.

use rowl_schema::Project;

/// Name, English, Turkish.
const WORDS: [[&str; 3]; 14] = [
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
];

/// The words in the language of a game, by name.
pub(crate) fn words(info: Option<&Project>) -> impl Iterator<Item = (&'static str, &'static str)> {
    let language = info.and_then(|info| info.languages.first());
    let turkish = language.is_some_and(|it| it == "tr" || it.starts_with("tr-"));
    WORDS
        .into_iter()
        .map(move |[name, english, own]| (name, if turkish { own } else { english }))
}

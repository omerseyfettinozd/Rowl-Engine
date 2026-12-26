# Dosyalar

Proje sıradan bir klasördür; dosyaları metindir ve elle de açılabilir. Her dosyanın başında biçimi ve sürümü yazar: `"format": "rowl.scene/1"`. Eski sürümler açılırken yenilenir, tanınmayan alanlar silinmez.

| Biçim | Ne | Sürüm |
|---|---|---|
| `rowl.achievements` | Başarımlar: `extras/achievements.json` | 1 |
| `rowl.chapter` | Bir bölümün adı, sırası, ilk sahnesi: `chapters/<bölüm>/chapter.json` | 1 |
| `rowl.character` | Bir karakterin adı, katmanları, ifadeleri: `characters/<ad>.character.json` | 1 |
| `rowl.chats` | Telefondaki mesajlaşmalar: `extras/chats.json` | 1 |
| `rowl.component-schema` | Bir bileşenin alanları: `schemas/<tür>.json` | 1 |
| `rowl.editor-layout` | Akıştaki yerler ve notlar; oyuna girmez: `.rowl-editor/layout.json` | 1 |
| `rowl.endings` | Toplanan sonlar: `extras/endings.json` | 1 |
| `rowl.gallery` | Galeri: `extras/gallery.json` | 1 |
| `rowl.items` | Eşyalar: `extras/items.json` | 1 |
| `rowl.locale` | Bir dilin çevirileri ve menü sözleri: `locales/<dil>.json` | 1 |
| `rowl.music-room` | Müzik odası: `extras/music-room.json` | 1 |
| `rowl.player-profile` | Oyuncunun ayarları ve açtığı ekstralar; projede değil, oyuncunun cihazında | 1 |
| `rowl.project` | Oyunun adı, sürümü, dilleri, çözünürlüğü, ilk sahnesi: `project.rowl.json` | 1 |
| `rowl.redirects` | Taşınan ya da silinen sahnelerin yerine nereye gidileceği: `redirects.json` | 1 |
| `rowl.save` | Bir kayıt; projede değil, oyuncunun cihazında | 1 |
| `rowl.scene` | Bir sahnenin nesneleri ve yolları: `chapters/<bölüm>/<ad>.scene.json` | 1 |
| `rowl.screen` | Bir ekran: `ui/<ad>.screen.json` | 1 |
| `rowl.style` | Bir konuşma stili: `styles/<ad>.style.json` | 1 |
| `rowl.theme` | Ekranların ortak görünüşü: `ui/theme.json` | 1 |
| `rowl.variables` | Değişkenler: `variables.json` | 1 |

## Modun bildirimi

Modun bildirimi `mod.rowl.json` dosyasıdır; **Dışa aktar** paneli onu senin yerine yazar.

```json
{
  "id": "ada.gece",
  "version": "1.0.0",
  "rowl_api": "^1",
  "game": "<oyunun kimliği>",
  "name": { "tr": "Gece", "en": "Night" },
  "about": { "tr": "Yeni bir yol ve yeni bir son." },
  "author": "Ada",
  "depends": [{ "id": "ada.ortak", "version": "^1" }],
  "conflicts": [{ "id": "baska.gece", "version": "*" }],
  "load_after": ["zeyn.tema"],
  "permissions": ["persistent_vars"],
  "script": "scripts/gece.luau",
  "plugin": "plugins/mors.wasm"
}
```

`script` ve `plugin` `assets/` altındaki dosyalardır. `game` yazılmazsa mod her oyuna uyar. `depends` içindeki modlar önce açılır; `load_after` ve `load_before` yalnız o mod varsa sırayı belirler.

### İzinler

| Yazılışı | Ne |
|---|---|
| `persistent_vars` | Yeni oyunda silinmeyen değişkenlere yazmak. Oyuncuya modu eklerken söylenir. |

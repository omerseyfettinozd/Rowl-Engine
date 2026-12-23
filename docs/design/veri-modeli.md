# K1 — Veri modeli ve kayıt formatı (Faz 0)

- **Durum:** Önerildi. §13'teki 3 soru derin analizle karara bağlandı (Chaple, 2026-11-29: "en iyi yol neyse onu yapalım")
- **Tarih:** 2026-11-29
- **İlgili:** `docs/adr/0001-veri-bicimi.md`, `docs/DATA_FORMATS_AND_MIGRATION.md` (bugünkü formatlar)

## 1. Neden

Bugünkü durumun kökü iki model:

- **Dosya** zaten Unity tarzı (graf v4: düğüm → `objects[]` → `components[]`).
- **Motor** ise bunu `StoryNode` içinde sabit alanlara düzleştiriyor: tek `speaker`, tek `dialogue`, tek `background`, **tek `character`**, sabit koordinatlar (`engine/include/rowl/core/story_graph.hpp`).
  - Bileşen listesi bunların yanında ayrıca taşınıyor.
- **Kayıt**, bütün grafın parmak izine bağlı (`computeGraphIdentity`). Yazar tek harf düzeltse bile yüklemeyi reddediyor (`engine.cpp` ~2990).
- **Ses ayarları** kayıtta duruyor.
- **Değişkenler** yalnız metin olarak tutuluyor.

Yeni modelde editör, motor, kayıt ve modlar **tek bir model** kullanır: sahne → nesne → bileşen. Motorun hiçbir yeri bileşen adını elle tanımaz. Her şey bileşen şemasından gelir.

## 2. İlkeler

1. **Tek model.** Dosyada ne varsa motor da onu çalıştırır. Düzleştirilmiş kopya yok.
2. **Kalıcı kimlik.** Her sahne, nesne, bileşen, seçenek ve diyalog satırı bir UUID taşır. Kimlik ad, sıra veya içerikten türetilmez.
3. **Şema her şeyi anlatır.** Bileşenin alanları, türleri, varsayılanları ve Denetçi ipuçları şemada yazar. Denetçi kartı, kayıt, doğrulama ve dönüştürme şemadan çalışır.
4. **Yerleşik = mod.** Motorun kendi bileşenleri (`rowl.*`) de modlarla aynı şema ve kayıt defteriyle kaydolur.
5. **Oyun verisi ile editör verisi ayrı.** Tuval konumu, gruplar ve renkler oyuna gitmez.
6. **Kayıt, hikâyedeki değişikliklere dayanıklı.** Hikâye değişse de kayıt yüklenir. Kaydın durduğu yer yoksa en yakın güvenli noktaya dönülür.

## 3. Proje dizini

```
MyGame/
  project.rowl.json          # bildirim: kimlik, ad, sürüm, başlangıç sahnesi, çözünürlük, diller, modlar, revision
  redirects.json             # silinen sahne → kayıtların gideceği sahne (yazar belirler, §13.2)
  variables.json             # değişken bildirimleri (tür + varsayılan + kapsam)
  chapters/
    01-sabah/
      chapter.json           # bölüm: id, başlık, başlangıç sahnesi, sıra
      yol-ayrimi.scene.json  # sahne başına bir dosya
      cayir.scene.json
  characters/
    margot.character.json    # karakter tanımı: ad (content_id), renk, ifadeler/pozlar → görsel, ses (blip/seslendirme)
  styles/
    default.style.json       # metin kutusu, ad etiketi, seçim düğmesi stilleri (çerçeve resmi, yazı tipi, renk)
  ui/
    title.screen.json        # oyun içi arayüz ekranları: başlık, duraklatma, tercihler, kayıt yuvaları… (K13)
    theme.json               # oyunun genel teması (yazar özelleştirir)
  extras/
    achievements.json        # başarımlar (koşul + persistent değişken)
    gallery.json             # galeri girdileri (görsel + açılma koşulu)
    music-room.json          # müzik odası parçaları
  schemas/                   # projeye özel bileşen şemaları (isteğe bağlı)
  scripts/                   # Luau betikleri
  locales/tr.json, en.json   # content_id → metin (bugünkü katalog formatı korunur)
  assets/                    # görsel, ses, yazı tipi
  .rowl-editor/layout.json   # yalnız editör: tuval konumları, gruplar, alt graflar (pakete girmez)
```

- Dosya adı yalnız okunurluk içindir. Bağlantılar hep UUID ile kurulur; dosya adını değiştirmek hiçbir şeyi bozmaz.
- Sahne başına ayrı dosya olunca git farkları küçük kalır, iki kişi aynı anda farklı sahnelerde çalışabilir. Bölüm de tek başına yüklenebilir.
- **Eklenti (3. tarama, önerildi):**
  - `ref:character` alanları `characters/` altındaki tanımlara bağlanır.
  - Kutu stili ref'leri `styles/` altındaki dosyalara bağlanır.
  - `ui/` dosyalarının biçimi K13 kararıyla, `extras/` dosyalarının içeriği ise K22 envanteriyle kesinleşir.
  - Her dosya `"format": "rowl.<tür>/1"` taşır. Bağlantı verilebilen dosyalar (proje, bölüm, sahne, karakter, stil, ekran) ayrıca `id` (UUID) taşır. Projede yeri tek olan dosyalar (`variables`, `redirects`, `theme`, `extras/*`, `locales/*`, `layout`) kimlik taşımaz; onlara yolla ulaşılır.
- **Kesinleşen kurallar (D1, 2026-12-23; kod: `rowl2/crates/core/rowl-schema`):**
  - Oyunun kimliği `project.rowl.json` içindeki `id` alanıdır; eski `project_uuid` değeri buraya aynen geçer.
  - Tanınmayan alan silinmez, dosya yeniden yazılırken korunur.
  - Yazım tek biçimlidir: aynı içerik her zaman aynı baytları verir. Böylece git farkı yalnız gerçek değişikliği gösterir.
  - Sürümü bizden yeni dosya açılmaz, "daha yeni sürüm" hatası verir.
  - Bir dosya bozuksa proje yine açılır; bütün sorunlar dosya yolu ve hata koduyla listelenir.

## 4. Kimlikler

| Ne | Biçim | Not |
|---|---|---|
| Proje / oyun | UUID | Bugünkü `project_uuid` korunur; kayıt-oyun eşleşmesi bununla yapılır |
| Bölüm, sahne, nesne, bileşen | UUID v7 | Zamana göre sıralanır; birleştirmede çakışmaz. Motor çalışırken 32 bit kısa sayıya çevirir (karar 13); dosyada ve kayıtta hep UUID |
| Seçenek, akış kenarı | UUID v7 | Bugünkü `option_id` metni `label` alanına iner |
| Diyalog satırı (`content_id`) | UUID | **Bugünkü değer aynen korunur.** Profildeki "okundu" kümesi ve çeviriler bozulmasın |
| Bileşen türü | `ad.alan.tür` metni | Yerleşikler `rowl.dialogue`; modlar `yazar.mod.tur` |

**Eski projeden dönüşüm:** Sayısal düğüm kimliği (`1`, `101`, …) şu formülle **belirlenimci** bir UUID'ye çevrilir:

```
UUIDv5(namespace = project_uuid, name = "node:" + eski_id)
```

Nesne kimlikleri (`"bg1"`) de `"obj:" + düğüm + ":" + eski_id` ile aynı yoldan çevrilir. Dönüştürücü her çalıştığında aynı kimliği üretir. Böylece eski kayıtlar da aynı formülle yeni sahnelere eşlenebilir.

## 5. Sahne dosyası

```json
{
  "format": "rowl.scene/1",
  "id": "0193a4c2-7b1e-7c3a-9e10-6f2b8d1a4e01",
  "title": "Yol Ayrımı",
  "chapter": "0193a4c2-7b1e-7000-8000-00000000c001",
  "objects": [
    {
      "id": "0193a4c2-…-b001",
      "name": "Arka plan",
      "active": true,
      "parent": null,
      "components": [
        { "id": "…", "type": "rowl.transform", "enabled": true,
          "data": { "position": [0, 0], "size": [1920, 1080], "scale": 1, "rotation": 0, "layer": 0 } },
        { "id": "…", "type": "rowl.sprite", "enabled": true,
          "data": { "image": "asset:images/meadow.jpg", "fit": "cover" } }
      ]
    }
  ],
  "flow": {
    "next": [ { "id": "…", "to": "<sahne-uuid>", "when": null } ]
  }
}
```

- **Nesne:**
  - `parent` ile nesneler iç içe olabilir: Unity'deki gibi hiyerarşi ve birlikte taşınan gruplar.
  - `active: false` olan nesne çalışmaz ama dosyada kalır.
- **Konum ayrı bileşende:** Bugün her bileşende tekrarlanan `x/y/width/height/scale` alanları `rowl.transform` bileşenine taşınır. Görsel nesnelerin hepsinde bir transform olur.
- **Akış ile içerik ayrı:**
  - Seçimsiz sahnelerde `flow.next`, sırayla denenen kenarlardan oluşur. `when` koşulu doğru olan ilk kenar seçilir; `when: null` her zaman doğrudur.
  - Seçimli sahnede hedefler seçeneklerin içindedir (bkz. §6).
  - Bugünkü `condition` bileşeni (`expression` + `failTargetNodeId`) kalkar; yerini kenarlardaki `when` alır.

## 6. Yerleşik bileşenler (bugünkü 10 tür → yeni)

| Bugün | Yeni | Alanlar (özet) |
|---|---|---|
| `background` | `rowl.transform` + `rowl.sprite` | görsel, sığdırma (`cover`/`contain`/`stretch`), renk tonu |
| `character` | `rowl.transform` + `rowl.sprite` + `rowl.character` | karakter tanımı (ad, renk), ifade/poz, giriş/çıkış animasyonu. **Sahne başına karakter sınırı kalkar** |
| `dialogue` (+`speaker`, `dialogue_box`) | `rowl.dialogue` | konuşan (karakter ref veya metin), satırlar `[ {content_id, text, voice?} ]`, daktilo, hız, otomatik ilerleme, kutu stili ref |
| `choice` | `rowl.choice` | `options: [ {id, content_id, text, to, when?, label, if_false?, locked_hint?, always?} ]`. `when` yanlışsa seçenek gizlenir ya da kilitli görünür (`if_false: hidden/locked`). Ayrıntı §13.3 |
| `audio` | `rowl.music` + `rowl.sound` | müzik: parça, geçiş türü/süresi, döngü. Efekt: dosya, gecikme, kanal. **Ses seviyesi bileşende değil, profilde** |
| `variable` | `rowl.set_variables` | `ops: [ {var, op: set/add/sub/toggle, value} ]`. Sahneye girişte çalışır |
| `condition` | kaldırılır | `flow.next[].when` ve `choice.options[].when` |
| `script` | `rowl.script` | Luau dosyası veya satır içi kod; olaylar: `on_enter`, `on_line`, `on_exit` |
| `camera` | `rowl.camera` | konum, yakınlaşma, dönüş, kaydırma/yakınlaşma süresi, yumuşatma, sarsıntı (şiddet/süre/frekans) |
| `transition` | `rowl.transition` | tür, süre, renk, flaş (renk/süre/şiddet), renk tonu (renk/opaklık) |

**Kesin alanlar `rowl2/schemas/rowl.*.json` dosyalarındadır (D2, 2026-12-23).** Tablodan ayrılan ya da tabloda yazmayan noktalar:
- `rowl.camera.position` ekran merkezinden sapmadır, varsayılanı `[0, 0]`. Eski kayıttaki `x`, `y` değerinden `960, 540` çıkarılır.
- `rowl.dialogue.text_speed` saniyedeki harf sayısıdır, 0 anında gösterir. Eskisi harf başına milisaniyeydi: `1000 / eski`.
- Süreler saniyedir. Geçişte yön ayrı alandır (`direction`), türün adında değildir.
- Daktilo ve konuşma sesi (`typewriter_sound`, `voice_blip`), vinyet, saydamlık ve paralaks şemaya girdi. Kutu ve düğme görünümü stil dosyasındadır (`box_style`).
- Seçeneğin `if_false` alanında üçüncü değer `default` vardır: projenin ayarını kullanır.
- `asset:` ve `ref:` alanlarının boş değeri `null`'dır. Eksik alan varsayılanını alır, bilinmeyen alan korunur.

Bugünkü bütün alanlar bu tabloda bir yere taşınır. Alan alan eşleme §11'de.

**Nesne giriş/çıkış efekti (karar 37, 2026-12-13):** `rowl.transform` taşıyan her nesne `enter` / `exit` alır: `{ effect, duration, direction? }`. `effect` listesi `rowl.transition` türleriyle aynıdır (solma, dissolve, silme, iris, kayma/itme, flaş); modların kaydettiği geçiş efektleri de seçilebilir. Aşağıdaki şema örneğindeki karakter `enter` enum'u bu genel alana taşınır.

## 7. Bileşen şeması

Yerleşik ve mod bileşenleri aynı biçimde tanımlanır:

```json
{
  "format": "rowl.component-schema/1",
  "type": "rowl.character",
  "version": 1,
  "label": "Schema.Character",
  "icon": "person",
  "category": "Sahne",
  "requires": ["rowl.transform", "rowl.sprite"],
  "fields": [
    { "name": "definition", "type": "ref:character", "label": "Schema.Character.Definition" },
    { "name": "expression", "type": "string", "default": "neutral",
      "inspector": { "widget": "dropdown", "source": "definition.expressions" } },
    { "name": "enter", "type": "enum", "values": ["none","fade","slide_left","slide_right"], "default": "fade" },
    { "name": "visible", "type": "bool", "default": true, "saved": true }
  ],
  "migrations": { "0->1": "scripts/migrate/character_0_1.luau" }
}
```

- **Alan türleri:** `bool`, `int`, `float`, `string`, `text` (çevrilir, `content_id` taşır), `color`, `vec2`, `enum`, `asset:<image|audio|font|script>`, `ref:<scene|object|character|variable>`, `list<T>`, `struct`.
- **Denetçi ipuçları** (`inspector`): etiket anahtarı, grup, kaydırıcı ve aralığı, çok satırlı metin, açıklama, dropdown kaynağı. Denetçi kartı **yalnız şemadan** kurulur. Yeni bileşen eklemek bugünkü 8 dosya yerine 1 şema (+ isteğe bağlı çalışma kodu) demek.
- **`saved: true`:** Bu alanın oyun sırasında değişen değeri kayda yazılır (ör. karakterin görünürlüğü). Diğer alanlar sahne dosyasından gelir, kayda girmez.
- **`requires`:** Bileşen eklenince gereken bileşenler de eklenir. Kaldırılması, ona bağlı bir bileşen varken engellenir.
- **Sürüm ve göç:** Şema sürümü artınca eski veri sırayla göç betiklerinden geçer. Betik yoksa bilinmeyen alanlar korunur, eksik alanlar varsayılan değeri alır.

## 8. Değişkenler (`variables.json`)

```json
{ "format": "rowl.variables/1",
  "variables": [
    { "id": "…", "name": "gold",       "type": "int",    "default": 0 },
    { "id": "…", "name": "met_margot", "type": "bool",   "default": false },
    { "id": "…", "name": "route",      "type": "string", "default": "" },
    { "id": "…", "name": "ending_a_seen", "type": "bool", "default": false, "scope": "persistent" }
  ] }
```

- **Türler (karar 16: hepsi Faz 1'de):**
  - Temel: `bool`, `int`, `float`, `string`.
  - `list<T>`: ör. envanter `["anahtar", "fener"]`.
  - `map<string,T>`: ör. ilişki puanları `{ "margot": 5, "evelyn": 3 }`.
  - Koşullar bunları okuyabilir (`has(inventory, "anahtar")`, `affinity.margot >= 5`). `rowl.set_variables` için ek işlemler: `push`, `remove`, `set_key`.
  - Editörün Denetçi'si de Faz 1'de liste ve sözlük düzenler.
- **Kapsam:**
  - `game` (varsayılan): kayda yazılır.
  - `persistent`: oyunlar arası kalır (açılan sonlar, galeri) ve profile yazılır.
- **Koşullar** (`when`): Luau ifadesi, yalnız okuma (bugünkü `lua_condition_purity` ilkesi korunur). Örnek: `gold >= 10 and met_margot`.
- **Ad ile kimlik ayrı:** Değişkenin adı değişse de kayıt `id` üzerinden eşlenir.

## 9. Kayıt formatı (`save-<n>.json` + `save-<n>.png`)

```json
{
  "format": "rowl.save/1",
  "save_id": "0193b1d0-…",
  "device_id": "7c1e…",
  "game_id": "3f9c2e8a-…",
  "game_version": "1.2.0",
  "saved_at": "2026-11-29T18:04:11Z",
  "playtime_s": 4211.5,
  "label": { "chapter": "Sabah", "scene": "Yol Ayrımı", "line": "Şafak sökerken…" },
  "position": { "chapter": "<bölüm-uuid>", "scene": "<sahne-uuid>", "line": "<content_id>", "line_index": 0 },
  "variables": { "<değişken-uuid>": 12, "<değişken-uuid>": true },
  "state": { "<bileşen-uuid>": { "visible": false, "expression": "smile" } },
  "audio": { "music": { "asset": "asset:audio/dawn.ogg", "position_s": 31.2 } },
  "trail": ["<sahne-uuid>", "<sahne-uuid>", "…"],
  "history": [ { "scene": "<uuid>", "line": "<content_id>" } ],
  "rollback": [ { "…sınırlı fark kaydı…": "" } ]
}
```

**`save_id` ve `device_id` (K58, 2026-12-12):** Kaydın kendi UUID v7 kimliği ve kaydı yazan cihazın rastgele kimliği (donanım bilgisi değil). Yuva numarası cihazlar arasında çakıştığı için ileride bulut eşitleme kaydı bu kimlikle tanır. Bugün yalnız yazılır, kullanılmaz. Eşitleme durumu kayıt dosyasına değil yerel `.rowl/sync/` klasörüne yazılır (`cevrimici-temel.md`).

**Kesinleşen noktalar (D2, 2026-12-23; `rowl-schema/src/save.rs`):**
- `position.chapter` eklendi: sahne silinince bölüm başını bulmanın başka yolu yok.
- `game_id`, `project.rowl.json` içindeki `id` alanıdır. Ayrı bir `project_uuid` alanı yoktur; `cevrimici-temel.md` bu alanı kasteder.
- Yüklemede giriş etkileri hiçbir durumda çalışmaz.
- Tür değişince: ondalıklı sayı tam sayıya kesilerek geçer (`12.9` → `12`), metin sayıya çevrilir, liste ve sözlük ancak bütün öğeleri çevrilebiliyorsa geçer.
- `add` ve `sub` tam sayıda sınırda durur, taşıp eksiye dönmez. `remove` listeden ilk eşit öğeyi, sözlükten `key` anahtarını siler.
- Oyuncu profili `rowl.player-profile/1`: `profile_id`, `game_id`, `settings` (oyun kendi ayarını ekleyebilir), `read_lines`, `persistent_vars`, `unlocked_extras`, `pending_platform_sync`.
- `audio` içindeki her kanal ayrıca `gain`, `loop` ve `filter` tutar (iş 41). Varsayılan değerler (1, `true`, boş) yazılmaz. Bunlar olmadan yüklenen müzik, sahnenin istediği ses düzeyi ve filtreyle dönemezdi.
- `.rowl/sync/` içerik sayılmaz: proje okuyucusu o klasörü görmez. Hesap kimliği hiçbir dosyaya yazılmaz.

**Kayda girmeyenler:**
- Ses seviyeleri ve diğer oyuncu tercihleri: `player-profile.json` içinde zaten var.
- Sahnenin durağan içeriği: proje dosyasından gelir.
- Küçük resim: JSON içine gömülmez, yanındaki `.png` dosyasıdır.

**Bugünden korunacak iyi parçalar:**
- Geçici dosyaya yazıp sonra adını değiştirme (atomik yazma).
- Bozuk dosyayı karantinaya alma.
- Yükleme başarısız olursa oturumu geri alma.
- Gelecek sürümlü dosyaya salt okunur davranma.

**Yükleme kuralları: hikâye değişmişse**

| Durum | Davranış |
|---|---|
| `game_id` farklı | Reddedilir: başka oyunun kaydı |
| `format` bizden yeni | Salt okunur; yüklenmez, dosyaya dokunulmaz |
| Sahne var, satır var | Kaldığı yerden devam |
| Sahne var, satır silinmiş | `line_index` en yakın satıra kırpılır |
| Sahne silinmiş | Önce `redirects.json` (yazarın seçtiği sahne). Yoksa `trail` geriye doğru taranır; hâlâ var olan son sahneden devam edilir. Hiçbiri yoksa bölüm başı, o da yoksa oyun başı. Oyuncuya kısa bir not gösterilir: "Hikâye güncellendi, en yakın noktadan devam ediliyor". Geri dönülen sahnenin giriş etkileri yeniden çalışmaz (§13.2) |
| Değişken silinmiş / eklenmiş | Silinen atılır; eklenen varsayılanı alır |
| Değişken türü değişmiş | Dönüştürülebiliyorsa dönüştürülür (`"10"` → `10`), yoksa varsayılan |
| Bileşen/nesne silinmiş | `state` kaydı atılır |
| Yazarın göç betiği var | `migrations/save/<sürüm>.luau` yüklemeden önce çalışır (isteğe bağlı, korumalı alanda) |

Bütün grafın parmak izine dayalı **kilit kaldırılır.** Kimlik kontrolü yalnız `game_id` ile yapılır.

**Geri sarma (rollback):** Bugün sınırlı sayıda tam durum kopyası saklanıyor (K=4). Bunun yerine **fark kayıtları** tutulur: değişen değişkenler ve bileşen durumları. Böylece aynı boyutta çok daha uzun bir geri sarma geçmişi tutulur. Sınır ayarlanabilir; varsayılan 50 adım.
- **Karar 18:** Geri sarma geçmişi kayda yazılır (`rollback` alanı). Kayıt yüklendikten sonra da geri sarılabilir. Adım sayısını yazar ayarlar (`project.rowl.json` → `rollback_steps`, varsayılan 50, 0 kapatır).
- **Adım biçimi (D3; `RollbackStep`):** `position` ve yalnız değişenlerin eski değeri: `variables` (`null` = yoktu), `state` (boş = değişmemişti), `audio` (`null` = sessizdi), `trail_added`, `history_added`. En eski adım başta. Müziğin çalma yeri değişiklik sayılmaz.
- **Açık (iş 28, D4):** Oyun sırasında oluşturulan nesneler kayda girmez; `state` yalnız sahne dosyasındaki bileşenleri tanır. Hikâye çekirdeği nesne oluşturacaksa ayrı alan gerekir.
- Adımın sahnesi hikâyeden silinmişse o adım atlanır, bir öncekine gidilir.

**Kayıt koruması (karar 17):**
- Varsayılan: imzasız, okunur JSON. Oyuncu dostudur, hata ayıklaması kolaydır.
- Yazar isterse kayıtları imzalatır (`project.rowl.json` → `save_signing: true`).
  - İmza oyuna özel bir anahtarla yapılır (`signature`: blake3 anahtarlı özet; anahtar oyun kimliği ve dışa aktarmanın yazdığı gizli değerden türer). Anahtar oyunla birlikte gider: sıradan düzenlemeyi yakalar, kararlı saldırganı durdurmaz.
  - Değiştirilmiş kayıttan devam eden oyunun sonraki kayıtları `modified: true` taşır; yeniden kaydetmek kaydı temize çıkarmaz.
  - İmza açıkken imzasız kayıt da değiştirilmiş sayılır.
  - Değiştirilmiş kayıt yine yüklenir ama "değiştirilmiş" diye işaretlenir. Bu oturumda başarımlar ve platform istatistikleri kapanır (K38).

## 10. Paket ve modlar (özet; ayrıntı K8/Faz 5)

- Bugünkü `.rowlpkg` (zstd + SHA-256) korunur.
- **Mod = katman:**
  - `mods/<mod>/` içinde aynı dizin yapısı bulunur.
  - Aynı UUID'li sahne veya varlık, alttaki katmanın üstüne yazılır; yeni UUID eklenir.
  - Yükleme sırası `project.rowl.json` → `mods` listesine göre belirlenir.
- Değişken, çeviri ve yönlendirme dosyaları bütünüyle değişmez, girdi girdi birleşir. Modun `project.rowl.json` dosyası yok sayılır.
- Modun şemaları `schemas/` altında, türleri `yazar.mod.*` ad alanında durur.

## 11. Test: `samples/first_light` kâğıt üstünde

Bugünkü `full_story_graph.json` (v4, 3 düğüm) yeni modele taşındı. **Kaybolan alan yok.**

| Bugünkü alan | Yeni yer |
|---|---|
| `format_version`, `start_node_id` | `project.rowl.json` → `format`, `start_scene` (UUIDv5) |
| düğüm `id`, `title` | sahne `id` (UUIDv5), `title` |
| `objects[].id/name/is_active` | `objects[].id` (UUIDv5) / `name` / `active` |
| `components[].type/id/enabled` | `type` (`rowl.*`) / `id` / `enabled` |
| `background.texture/x/y/width/height/scale` | `rowl.sprite.image` + `rowl.transform.position/size/scale` |
| `character.sprite/x/y/width/height/scale` | `rowl.sprite.image` + `rowl.transform` + `rowl.character` (tanım: konuşan adı) |
| `dialogue.speaker` | `rowl.dialogue.speaker` (karakter tanımı varsa ref, yoksa metin) |
| `dialogue.dialogue` | `rowl.dialogue.lines[0].text` + `content_id` (varsa aynen, yoksa yeni) |
| `dialogue.x/y/width/height/scale` | Diyalog nesnesinin `rowl.transform` bileşeni (kutu konumu) |
| `typewriter_enabled`, `text_speed`, `auto_advance`, `font_size` | `rowl.dialogue` aynı adlı alanlar (`font_size` → kutu stili) |
| `choice.options[].option_id/text` | `rowl.choice.options[].label` / `text` + `content_id` |
| `next_nodes[].id/label/option_id` | Seçenek `option_id` ile eşleşen kenarın `id`'si o seçeneğin `to` alanına; eşleşmeyen kenarlar `flow.next` |
| `variable.key/value/operation` | `rowl.set_variables.ops[]` (değişken `variables.json`'a türüyle bildirilir) |
| `condition.expression/failTargetNodeId` | Başarılı yol: `flow.next[0].when = expr`; başarısız yol: `flow.next[1].to = fail` |
| `audio.bgmTrack/bgmTransition/duration/dspFilter` | `rowl.music` |
| `audio.sfxTrack` | `rowl.sound` |
| `audio.volume` | `rowl.music.gain` (sahne içi göreli kazanç; oyuncu seviyesi profilde) |
| `camera.*`, `transition.*` | `rowl.camera`, `rowl.transition` (aynı alanlar) |
| v5 `chapters[]`, düğüm `chapter_id` | `chapters/<bölüm>/chapter.json` + sahnenin `chapter` alanı |
| v5 `groups[]`, `subgraphs[]` | `.rowl-editor/layout.json` (editör verisi) |

Örnek dönüşüm (ilk düğüm, kısaltılmış):

```json
{
  "format": "rowl.scene/1",
  "id": "uuid5(proj,'node:1')",
  "title": "The Crossroads",
  "objects": [
    { "id": "uuid5(proj,'obj:1:bg1')", "name": "Background Layer", "active": true, "components": [
      { "type": "rowl.transform", "data": { "position": [0,0], "size": [1920,1080], "scale": 1 } },
      { "type": "rowl.sprite", "data": { "image": "asset:images/meadow.jpg" } } ] },
    { "id": "uuid5(proj,'obj:1:ch1')", "name": "Guide", "active": true, "components": [
      { "type": "rowl.transform", "data": { "position": [1440,340], "size": [360,540], "scale": 1 } },
      { "type": "rowl.sprite", "data": { "image": "asset:images/margot.jpg" } },
      { "type": "rowl.character", "data": { "definition": null } } ] },
    { "id": "uuid5(proj,'obj:1:dlg1')", "name": "Dialogue", "active": true, "components": [
      { "type": "rowl.transform", "data": { "position": [80,860], "size": [1760,180], "scale": 1 } },
      { "type": "rowl.dialogue", "data": { "speaker": "Evelyn",
        "lines": [ { "content_id": "<yeni-uuid>", "text": "Dawn breaks over the valley. …" } ],
        "typewriter_enabled": true, "text_speed": 30, "auto_advance": false, "style": { "font_size": 24 } } },
      { "type": "rowl.choice", "data": { "options": [
        { "id": "…", "label": "go_meadow", "text": "Wander into the meadow", "content_id": "<yeni>", "to": "uuid5(proj,'node:2')" },
        { "id": "…", "label": "go_ridge",  "text": "Climb the ridge",        "content_id": "<yeni>", "to": "uuid5(proj,'node:3')" } ] } } ] }
  ],
  "flow": { "next": [] }
}
```

## 12. Eski projeler ve kayıtlar için dönüştürücü

- **Okur:** graf v1–v5 (bugünkü editör yükleyicisinin kabul ettiği her şekil) ve kayıt v1–v4.
- **Yazar:** yeni proje dizini. Kaynağa dokunmaz; yanına `<ad>-rowl2/` oluşturur.
- **Belirlenimci:** Aynı girdi her seferinde aynı çıktıyı verir (UUIDv5). Dönüştürücü iki kez çalıştırılıp çıktılar bayt bayt karşılaştırılarak test edilir.
- **Kayıtlar:** düğüm kimliği UUIDv5 ile sahneye eşlenir. Değişkenler `variables.json`'daki türlere dönüştürülür. Ses seviyeleri profile taşınır (profilde değer yoksa).
- **Rapor:** dönüştürülemeyen her şey satır satır listelenir; sessizce atılan hiçbir şey olmaz.
- **Editörde tek tık (karar 19):**
  - Yazar eski bir projeyi açınca editör dönüştürmeyi önerir.
  - Önce raporu ve öncesi/sonrası önizlemesini gösterir; yazar onaylayınca dönüştürür.
  - Aynı dönüştürücü komut satırı aracı olarak da durur (ajanlar ve toplu iş için).

## 13. Kararlar: derin analiz (2026-11-29)
Chaple 3 soruyu "en iyi yol neyse onu yapalım" diye bıraktı. Her biri için seçenekler, ölçütler ve karar aşağıda. **Chaple üçünü de onayladı (karar turu 20–22).**

### 13.1 Proje dosyaları nasıl bölünsün?
**Seçenekler:**
- A: Sahne başına bir dosya.
- B: Bölüm başına bir dosya.
- C: Bütün hikâye tek dosyada (bugünkü `full_story_graph.json`).

| Ölçüt | A: Sahne başına | B: Bölüm başına | C: Tek dosya |
|---|---|---|---|
| Git farkı ve birleştirme (K29) | En küçük fark; iki kişi farklı sahnede çakışmaz | Aynı bölümde çalışan iki kişi çakışır | Her değişiklik aynı dosyada; çakışma sık |
| Editör kaydı | Yalnız değişen sahne yazılır | Bütün bölüm yazılır | Her seferinde bütün proje yazılır; büyük projede yavaş |
| Telefonda bellek | Sahne ya da bölüm tek başına açılır | Bölüm tek başına açılır | Hepsi belleğe girer |
| Mod katmanı (UUID ile üzerine yazma) | Dosya = birim; çok kolay | Mod bütün bölümü kopyalamak zorunda kalır | Zor |
| Çok dosyaya dokunan değişiklikte tutarlılık | Risk: bir kısmı yazılıp yarıda kalabilir | Daha az risk | Tek atomik yazma |
| Dosya sayısı | Binlerce küçük dosya olabilir; Android SAF yavaş | Az | 1 |

**Riskler ve önlemler (A seçilirse):**
- **Yarıda kalan kayıt:** Editör bir "kaydetme işlemi" kullanır:
  - değişen bütün dosyaları önce `.tmp` olarak yazar,
  - sonra sırayla adlarını değiştirir,
  - en son `project.rowl.json` içindeki `revision` sayacını artırır.
  Açılışta yarım `.tmp` bulunursa işlem tamamlanır ya da geri alınır.
- **Değişiklikler çoğunlukla tek dosyaya dokunur:** Bağlantılar yalnız **çıkan** tarafta, kaynak sahnede saklanır; gelen bağlantı tutulmaz. Sahne adını değiştirmek de başka dosyaya dokunmaz (UUID).
- **Çok sayıda dosya:** Oyuncu sürümünde sorun olmaz, çünkü dışa aktarmada hepsi tek `.rowlpkg` paketine girer. Telefondaki editör projeyi uygulamanın kendi klasöründe tutar, SAF yalnız içe/dışa aktarmada kullanılır.

**Karar: A — sahne başına bir dosya**, yukarıdaki üç önlemle birlikte. Unity, Godot ve Naninovel de kaynakta dosyayı böyle küçük birimlere böler.

### 13.2 Kayıttaki sahne silinmişse ne olsun?
**Seçenekler:**
- A: `trail` ile en yakın var olan sahneden devam etmek ve kısa bir not göstermek (ilk öneri).
- B: Oyuncuya sormak.
- C: Yazarın yönlendirmesi + A yedek olarak.

**Analiz:**
- **B kötü:** Oyuncu hikâyenin yapısını bilmez; "hangi sahneden devam?" sorusunu cevaplayamaz.
- **A'nın açığı:** Yazar sahneyi çoğu zaman bir başkasıyla **değiştirmek** için siler. En doğru yeri yalnız yazar bilir. `trail` geriye dönmek oyuncuya aynı sahneleri yeniden oynatabilir.
- **Gizli hata:** Geri dönülen sahnenin giriş etkileri (`rowl.set_variables`, ör. "altın +10") yeniden çalışırsa değişkenler iki kez uygulanır.

**Karar: C — katmanlı yedekleme.** Sıra şöyle:
1. **Yazarın yönlendirmesi (`redirects.json`):**
   - Editör, yayımlanmış bir sürümde bulunan bir sahne silinirken yazara "Bu sahnedeki kayıtlar nereye gitsin?" diye sorar.
   - Önerdiği seçenek, silinen sahnenin yerine bağlanan sahnedir.
   - Cevap `redirects.json` dosyasına `eski-uuid → yeni-uuid` olarak yazılır. Zincirleme yönlendirme çözülür; döngü olursa editörün denetleyicisi uyarır.
2. **`trail`:** Geriye doğru taranır; hâlâ var olan son sahne bulunur.
3. **Bölüm başı**, o da yoksa **oyun başı**.
4. **Oyuncuya kısa bir not:** "Hikâye güncellendi, en yakın noktadan devam ediliyor." Not çeviri kataloğundan gelir. Telemetriye `save.fallback` olayı düşer.

**Kural:** Yedek bir sahneye dönülünce sahnenin **giriş etkileri yeniden çalışmaz.** Kayıttaki değişkenler zaten o etkileri içeriyor; oyun, sahnenin ilk satırından "yüklenmiş" olarak devam eder.

### 13.3 Koşulu tutmayan seçenek ne olsun?
**Seçenekler:**
- A: Hep gizle.
- B: Hep kilitli (soluk) göster.
- C: Seçenek başına yazar seçer; projede bir varsayılan olur.

**Analiz:**
- **Gizlemenin artısı:** Gizlenen seçenek sürprizi korur.
- **Kilitli göstermenin artısı:** Kilitli seçenek oyuncuyu yeniden oynamaya teşvik eder ("parayla açılır" ipucu).
- **Türün geleneği:** İkisi de yaygın. Ren'Py varsayılan olarak gizler; birçok oyun kilitli seçeneği ipucuyla gösterir. Tek doğru yok, demek ki karar yazarındır (kural 6: yazar özelleştirir).
- **Gizli hata:** Bütün seçeneklerin koşulu yanlışsa oyun takılır.

**Karar: C.**
- Seçenekte `if_false: "default" | "hidden" | "locked"` alanı bulunur. Projenin varsayılanı `hidden`'dır (`project.rowl.json`).
- `locked` seçeneğe isteğe bağlı bir **kilit ipucu** eklenebilir (`locked_hint`, çevrilir; ör. "10 altın gerekir").
- **Hepsi yanlışsa:**
  - Editörün denetleyicisi bu durum mümkünse uyarır.
  - Çalışma anında sırayla şunlar denenir: önce `always: true` işaretli seçenek, yoksa sahnenin `flow.next` kenarları, o da yoksa ilk seçenek. Bu durumda telemetriye `choice.all_false` uyarısı düşer.
- **Koşulun değerlendirilme anı:** Koşul, menünün göründüğü an değerlendirilir; sahneye giriş anı kullanılmaz.
- **Erişilebilirlik:** Ekran okuyucu kilitli seçeneği "kilitli" diye ve ipucuyla birlikte okur.

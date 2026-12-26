# K33: Mod API'si ve kararlılık sözleşmesi

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Deneme:** `spikes/modapi/`. Sonuçlar `spikes/modapi/results/pc.txt`.
- **İlgili:**
  - K1 §10 (mod = VFS katmanı),
  - K32 (`Module`, `Registrar`, kayıt sırası §4.4),
  - K34 (`paket-guvenligi.md`: imza, mod başına VM, izinler),
  - K8 (WASM eklenti, Faz 5),
  - K48 (mağaza işletmesi).

## 1. Mod bildirimi (`mod.rowl.json`)
```json
{
  "id": "ayse.yeni_sonlar",
  "version": "1.2.0",
  "rowl_api": "^1.2",
  "name": { "tr": "Yeni Sonlar", "en": "New Endings" },
  "depends":   [{ "id": "ayse.ortak", "version": "^1" }, { "id": "zeyn.tema", "version": "^2", "optional": true }],
  "conflicts": [{ "id": "baska.sonlar", "version": "*" }],
  "load_after":  ["zeyn.tema"],
  "load_before": [],
  "permissions": ["files", "persistent_vars"],
  "patches": []
}
```
- **`id`:** `yazar.mod` biçiminde. `rowl.*` yerleşik modüllere ayrılmıştır; mod kullanamaz (denendi).
- **`version`:** Semver.
  - Kayıt dosyasını ya da başka modların kullandığı adları bozan değişiklik **ana sürüm** artırır.
- **`rowl_api`:** Motorun mod API sürüm aralığı (§2).
- **`overrides`:** Bildirime yazılmaz. Mod paketinin VFS katmanından otomatik çıkarılır (aynı UUID'li sahne ve varlıklar).
- **`patches`:** Bir yerleşik ya da başka modun kaydını (ör. `rowl.ui.choice_menu`) **bilerek** değiştirmek için. `patch` izni ister.
  - K32 §4.4'teki "aynı ad iki kez kaydedilemez" kuralının tek istisnası budur.
- **İzinler:**
  - `files`: modun kendi klasörü.
  - `persistent_vars`: oyunlar arası değişkenlere yazma.
  - `patch`: kayıt değiştirme.
  - `network`: ilk sürümde verilmez.
  - Bilinmeyen izin modu kapatır.

## 2. API sürümü ve kararlılık
- **Mod API'si:** Luau'ya açılan `rowl.*` tabloları, şema biçimi, olay adları ve VFS yolları.
- Motor tek bir API sürümü bildirir (ör. `1.4.0`).
  - **Küçük sürüm:** yalnız ekleme yapar.
  - **Ana sürüm:** kaldırma ya da anlam değişikliği yapar.
- **Kaldırma süreci:**
  1. API önce "eskidi" diye işaretlenir. Editör ve mod denetleyicisi uyarır, telemetriye olay düşer.
  2. En az bir küçük sürüm boyunca çalışmaya devam eder.
  3. Sonra ana sürümde kalkar.
- Motor bir önceki ana sürümü **uyum katmanıyla** desteklemeye çalışır. Bu bir zorunluluk değildir, sürüm notunda yazılır.
- API yüzeyi `rowl2/api/rowl-api.json` dosyasında makinece okunur tutulur. Buradan iki şey üretilir:
  - luau-lsp türleri: `rowl2/api/rowl.d.luau` (ADR 0007). Editörün işlev yardımı aynı imzaları gösterir,
  - API farkı denetimi: motor değişip dosya değişmezse kapı kırmızıdır. İlk yayımdan sonra `released.json` ile karşılaştırılır; ana sürüm artmadan kaldırma, küçük sürüm artmadan ekleme yapılamaz (`rowl-stage/tests/api.rs`).

## 3. Çözüm: sıra, bağımlılık, çakışma
Çözücü bütün sorunları birlikte toplar; ilk hatada durmaz. Mod ekranı listenin tamamını gösterir. Denemedeki 15 senaryo şunlar:

| Durum | Sonuç |
|---|---|
| Bağımlılık var | Bağımlı olan sonra yüklenir. Kullanıcının listesi yalnız eşitlikte sıra belirler |
| Eksik bağımlılık | Mod kapanır. Ona bağlı olanlar da zincirle kapanır, nedeniyle ("X kapalı olduğu için") |
| Sürüm uymuyor / motor API uymuyor | Mod kapanır, istenen ve bulunan sürüm gösterilir |
| İsteğe bağlı bağımlılık yok | Sorun değil |
| Bildirilmiş çakışma | İki mod da kapanır, kullanıcı birini seçer |
| `load_after` döngüsü | Döngüdeki modlar kapanır, diğerleri çalışır |
| Aynı UUID'yi iki mod değiştiriyor | Sıradaki son mod kazanır. Kazanan ötekine `load_after` / `depends` bildirdiyse "bilinçli" (bilgi), bildirmediyse **uyarı** |
| Bozuk bildirim, yinelenen kimlik, bilinmeyen izin, izinsiz yama, `rowl.*` kimlik | Mod kapanır |

- **Hız:** 1000 mod, rastgele bağımlılık, 5000 üstüne yazma: 9 ms (PC, 1,7 GHz sınırlı).
- Sıra belirlenimci: aynı girdi her zaman aynı sırayı verir.
- Bir modun betiği yalnız kendi dosyalarını, `depends` içinde saydığı modlarınkini ve oyununkini çağırır. Başka bir mod onun içine betik koyamaz; koysaydı onun izinleriyle çalışırdı.

## 4. Kayıt dosyası uyumu
- Kayıt, etkin modların listesini ve sürümlerini tutar.
- **Yüklerken:**
  - **Mod artık yok:** Kayıt yine yüklenir. Eksik içerik K1 §13.3 yedekleriyle atlanır. Oyuncuya "şu mod eksik" denir.
  - **Ana sürüm değişmiş:** Modun `migrations/save/` göç betiği varsa çalışır (korumalı alanda), yoksa uyarı verilir.
  - **Yeni mod eklenmiş:** Varsayılan değerleri geçerli olur.
- **Başarımlar (K38):** Kayıtta olmayan bir mod sonradan eklenmişse açık kalır. Değiştirilmiş kayıt kuralı (K1 karar 17) ayrıdır.

## 5. Dağıtım
- **Dosya:**
  - `.rowlmod` = `.rowlpkg` v2 biçimi (K34), mod yazarının anahtarıyla imzalı.
  - Karıştırma yok.
  - Oyuncu ilk kurulumda yazar anahtarının kimliğini onaylar; güncellemeler aynı anahtarla gelmek zorunda. Oyunun kendi anahtarıyla imzalı olan sorulmadan açılır.
  - Dosyalar oyunun kayıt klasöründe `mods/` altındadır; açık/kapalı, sıra ve onaylar `mods/choice.json` içinde.
- **Mağaza atölyesi (ileride, K48):** Aynı dosya + mağaza ikinci imzası. Atölye yalnız kopyalama ve güncelleme yapar; motor tarafı değişmez.
- **Platforma göre:**
  - **iOS:** betikli mod yok, yalnız içerik modu (K25).
  - **Android ve masaüstü:** ikisi de var. İmzasız mod yalnız geliştirici kipinde.

## 6. Editörde mod geliştirme
- Editör bir modu "mod projesi" olarak açar. Temel oyun salt okunur alt katmandır, mod üst katmandır.
- **Mod denetleyicisi** (K36 proje denetleyicisi içinde) şunları gösterir:
  - çözücü sorunları,
  - üstüne yazma raporu,
  - eskimiş API kullanımı,
  - hikâye botu (K37) sonuçları. Bot, modla birlikte oyunu gezer.
- **Dışa aktarma:** imzalı `.rowlmod`.

### 6.1 Mod projesi (iş 121)
- Mod projesi, oyunun tam ve çalışan bir kopyasıdır; editörün bütün panelleri onda da çalışır.
  - `mod.rowl.json`: bildirim.
  - `base.rowl.json`: oyunun başlangıçtaki hâli (hikâye metinleri ve öbür dosyaların blake3 özetleri). Elle değiştirilmez.
- Kaynak bir proje klasörü ya da `.rowlpkg` dosyasıdır. `only_own_mods` açık bir paketten mod başlatılamaz.
- `.rowlmod` dosyasına yalnız farklar girer. Değişkenler, çeviriler, yönlendirmeler ve `extras/` (başarımlar, eşyalar, mesajlaşmalar, galeri, müzik odası) giriş giriş karşılaştırılır ve oyunda öyle birleşir; sahne, ekran ve karakter bütün dosya olarak girer.
- `project.rowl.json` değişiklikleri moda giremez; silinen dosyalar oyunda kalır. Editör ikisini de uyarır.
- Örnek mod ve eklentisinin kaynağı: `rowl2/samples/signal`.
- Komut satırı: `rowl-pack <oyun> <klasör> --mod ada.gece --name Gece --author Ada`, sonra `rowl-pack <klasör> <çıktı> --key <anahtar> --for mod`.

## 7. Ek paket (DLC)
- Ek paket, oyunun kendi anahtarıyla imzalanmış bir moddur. Oyuncuya sorulmadan açılır; oyuncu yine kapatabilir ve silebilir.
- Hikâye onun açık olup olmadığını sorar: `installed_mods`, açık modların kimlik listesidir.
  - Koşulda: `has(installed_mods, "ada.gece")` (sahne geçişi, seçenek, başarım, ekran).
  - Betikte: `has(rowl.var_get("installed_mods"), "ada.gece")`.
  - Yazılamaz ve kayda girmez; paket sonradan kurulunca eski kayıt da görür. Oyunun aynı adlı bir değişkeni varsa o geçerlidir.
- Satış ve lisans denetimi yoktur: paketi kimin aldığını mağaza bilir.

## 8. Açık noktalar
- WASM eklentisi (K8) aynı bildirimdedir: `"plugin": "eklenti.wasm"` (`assets/` altında; iş 118).
- Mod başına kota varsayılanları (16 MiB, 5 ms) gerçek modlarla ayarlanacak.
- Uyum katmanının ne kadar geriye gideceği: 1.0 sonrası karar.

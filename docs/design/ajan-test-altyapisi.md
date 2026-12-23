# K37: Ajan test ve gözlem altyapısı

- **Durum:** **Kabul edildi (Chaple, 2026-12-06).**
- **Deneme:**
  - `spikes/storybot/` (hikâye botu + koşul değerlendiricisi),
  - `spikes/embed-view/engine/examples/golden.rs` (altın kareler).
  - Ham sayılar: `spikes/storybot/MEASURE.md`.
- **İlgili:**
  - K1 veri modeli, K11 telemetri (§8 MCP), K19 oyun döngüsü, K25 (koşul alt kümesi), K26 bütçeler, K31 kod düzeni (`rowl-storybot`), K36 geri al ve denetleyici.
  - ADR 0007 (Luau), ADR 0008 (`rowl_view_snapshot`).

## 1. Neden

Eski motorda RowlEye editörün ekranını okuyup tıklıyordu. Bunun sonuçları:
- yavaş ve kırılgandı,
- oyunun kendisini değil arayüzü test ediyordu,
- hikâyenin bütün dallarının gezildiğini kimse bilmiyordu.

Yeni motorda bir ajan ya da CI insansız şunları yapabilmeli:
1. oyunu **penceresiz** oynatmak,
2. her kareyi **aynı** üretmek ve öncekiyle karşılaştırmak,
3. hikâyenin **bütün dallarını** gezip ulaşılamayan sahneyi, takılan seçimi, kırık bağlantıyı bulmak,
4. bulduğu her sorun için **yeniden üretilebilir en kısa yolu** vermek.

## 2. Parçalar

### 2.1 Hikâye botu (`rowl-storybot`, K31 katman 4)
- Proje dosyalarını (K1) okur. (sahne, değişken durumu) uzayını **genişlik öncelikli** gezer.
- Her durum bir kez işlenir. Bir şeye ilk ulaşan yol, en kısa yoldur.
- Bir sondan sonra kalıcı (`persistent`) değişkenlerle **yeniden başlar**. İkinci oyunda açılan içerik de kapsanır.
- **Durum patlamasına karşı iki önlem** (ölçüldü):
  1. **Canlılık budaması:** Sonradan hiçbir koşulun okumayacağı değişken sıfırlanır. Akış değişmez. En kötü örnekte 1,7 M durum 435'e indi.
  2. **Sahne başına durum sınırı** (varsayılan 10 000): BFS en kısa durumları tutar.
     - 2^30 olası durumlu örnekte kapsam %100, süre 2,2 sn.
     - Sınırsız ama genel sınırlı arama aynı örnekte %36'da kaldı.
     - Sınır devreye girince rapor `exhaustive: false` der.
- **Bulduğu sorunlar:**
  - ulaşılamayan sahne,
  - hiç seçilemeyen seçenek (kilitli gösterilse bile),
  - bütün seçenekleri yanlış seçim (`choice_all_false`, veri-modeli §13.3),
  - çıkışı olup hiçbir koşulu tutmayan sahne,
  - kırık bağlantı,
  - bilinmeyen değişken,
  - koşul/işlem çalışma hatası,
  - alt küme dışı (betikli) koşul (K25).
- **Çıktı:**
  - `rowl.storybot-report/0` JSON (ajan için),
  - Markdown özet (insan için),
  - çıkış kodu (CI kapısı: sorun varsa 1).
- **Nerede çalışır:**
  - **Editörde:** Arka planda, kaydetmeden sonra. Sonuçlar Denetleyici'de uyarı olur (K36), "yolu oynat" düğmesiyle.
  - **CI'da:** Örnek projeler ve altın testler.
  - **Ajan:** MCP aracı `storybot.run` (telemetri §8 sunucusu).
- **Faz 1 uygulaması (D4):** Rapor `rowl.storybot-report/1`. Bot hikâyeyi `rowl-story` ile gezer, sonra bulduğu yolları gerçek motorda oynar ve ikisini her adımda karşılaştırır.
  - Betikler çalışmaz. Betikli sahnesi olan oyunda "ulaşılamaz" ve "hiç seçilemez" bulguları **kesin değil** diye ayrılır (`certain: false`) ve çıkış kodunu etkilemez.
  - Genel sınır 1 M durumdur ve sahnelere eşit paylaştırılır; sınır dolarsa hiçbir şeye "ulaşılamaz" denmez.
- Hız: 5000 sahneli rastgele hikâye 10 ms keşif, 70 MB. Darboğaz JSON yükleme (87 ms), ileride ikili önbellek.

### 2.2 Koşul değerlendiricisi (K25 karar 2'nin uygulaması)
- `when` koşulları ve basit değişken işlemleri `rowl-story` içinde Rust ile değerlendirilir. Bot da oyun da **aynı kodu** kullanır.
- **Alt küme:**
  - değişken, sabit, `map.key`,
  - `+ - * / %`, `..`, karşılaştırma, `and/or/not`, `#`,
  - `has(liste, x)`.
  - Sayılar Luau gibi `f64`; sayının metne çevrilmesi Luau ile aynı.
- **Kalıcı test:** Luau ile rastgele eşlik testi (deneme: 60 000 ifade, fark 0) CI'da her değişiklikte koşar.
  - Rust'ın daha katı olduğu iki durum: tablo eşitliği, metinden sayıya otomatik çevirme. Bunlar bilerek alt küme dışıdır.

### 2.3 Başsız oynatma (K19 ile birlikte, Faz 1)
- `rowl-runtime` penceresiz çalışır. Giriş, olay olarak verilir: `advance`, `choose(option_id)`, `save(slot)`, `load(slot)`.
- **Sanal saat:** Kare zamanı `t` dışarıdan verilir (sabit adım). Duvar saati, rastgele sayı (tohumlu ve kayda yazılı) ve yükleme zamanlaması sonucu değiştirmez.
- **Bot yolu → gerçek motor:**
  - Botun her sahneye en kısa yolu motorda oynatılır.
  - Her sahnenin ilk karesi alınır: görsel kapsam.
  - Akış farkı (bot "X sahnesine gider" der, motor başka yere giderse) hata sayılır. Bot ile motorun aynı kararı verdiği böyle korunur.

### 2.4 Altın kareler (görsel regresyon)
- Kare `rowl_view_snapshot` ile alınır (ADR 0008; her kipte, penceresiz de çalışıyor).
- **Ölçüm** (aynı sahne, 5 zaman):
  - aynı cihazda iki çalıştırma **bit bit aynı**,
  - farklı GPU'lar arası (NVIDIA, AMD Vulkan, AMD GL, Adreno 720) en büyük kanal farkı 5–7, farklı piksel %0,006,
  - gerçek bir değişiklik (sprite'lar 0,25 sn kaydı) %7.
- **Kural:**
  - Kare başına en büyük kanal farkı ≤ 8 ve > 2 farklı piksel ≤ %0,1 ise geçer.
  - Aynı makinede istenirse tam eşitlik.
  - Altın kareler `tests/golden/frames/<proje>/<sahne>-<adım>.png` altında durur.
  - Tek referans (Linux Vulkan) yeterli. Diğer cihazlar toleransla ona karşılaştırılır.
- **Güncelleme:**
  - `cargo xtask golden --bless` yeni kareleri yazar.
  - PR'da eski/yeni/fark görüntüleri yan yana çıkar. Kabul PR incelemesiyle olur; sessiz güncelleme yok.
- Başsız GL testi Mesa ile koşulur. NVIDIA EGL pencere tutamağı olmadan aygıt açmadı.

### 2.5 Editör ve ajan arayüzü (RowlEye'ın karşılığı)
- **Editör arayüz testleri:**
  - Avalonia.Headless (K41 denemesinde var) + sahne görüntüsü `rowl_view_snapshot`.
  - Avalonia'nın kendi ekran görüntüsüne güvenilmez; native kipte sahne siyah çıkar (ADR 0008).
- **Ajanın kullanacağı araçlar** (telemetri §8 MCP sunucusuna eklenir):
  - `storybot.run`,
  - `play.path(path)` → olaylar + kareler,
  - `frame.snapshot(t)`,
  - `golden.compare`,
  - `telemetry.query`.
  - Ajan dosya karıştırmaz, ekran okumaz; motora sorar.
- **Telefonda:**
  - Başsız ikili `adb shell` ile koşar; ekrana dokunmaz, kullanıcının telefon kullanımını bozmaz.
  - Ekranlı denetimler (`android-checks.sh` gibi) yalnız telefon boştayken.

## 3. Kod yeri (K31)
| Parça | Crate |
|---|---|
| Koşul değerlendiricisi, akış kuralları (§13.3 yedekleri) | `rowl-story` (çekirdek, katman 1) |
| Bot, rapor biçimi | `rowl-storybot` (araç, katman 4) |
| Başsız oynatma, sanal saat | `rowl-runtime` (katman 3) |
| Kare yakalama | `rowl-render` (+ `rowl-ffi` üzerinden editöre) |
| Altın kare karşılaştırma, `--bless` | `xtask` |
| MCP araçları | `rowl-telemetry-cli` |

## 4. Bütçeler (K26 ile)
| Ölçü | Eşik | Ölçülen (deneme) |
|---|---|---|
| Bot, 1000 sahne, tipik hikâye | ≤ 1 sn (yükleme dahil) | 20 ms |
| Bot, 5000 sahne | ≤ 5 sn, ≤ 500 MB | 0,1 sn, 70 MB |
| Bot, en kötü durum (2^30) | tam kapsam veya "örneklemeli" etiketi, ≤ 30 sn | tam kapsam, 2,2 sn |
| Kare yakalama (720p) | ≤ 10 ms masaüstü, ≤ 30 ms telefon | 0,9–2,7 / 3–4,5 ms |
| Altın kare toleransı | ≤ 8 / ≤ %0,1 | GPU farkı 7 / %0,006 |

## 5. Açık noktalar ve sonraki adımlar
- **Faz 1:** başsız `rowl-runtime` + bot yolunu motorda oynatma + altın karelerin sahne başına üretimi.
- **Dikey dilim (§7):** bot dilimi baştan sona gezer, kareler altın olarak kaydedilir.
- **Ölçülmedi:** Windows/macOS/iOS kareleri; Mali/PowerVR; Honor'da GLES arka ucu; editör içi canlı bot (kaydettikten sonra ≤ 200 ms hedefi).
- **Betikli koşullar:** Bot alt küme dışı koşulu "doğru varsayar". İleride Luau'yu korumalı alanda bot içinde de çalıştırmak (iki yolu da gezmek) değerlendirilir.

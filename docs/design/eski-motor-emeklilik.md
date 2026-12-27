# Eski motorun emekliliği: karar sayfası

2026-12-27. Bu sayfa Chaple'ın kararı için. **Onay gelmeden hiçbir şey silinmez, taşınmaz.**

## Kısaca

Yeni motor, eskide çalışan her şeyi yapıyor ve eskide olmayanları da ekledi. Ama yalnız Linux'ta, tarayıcıda ve Android emülatöründe denendi. **Önerim iki adım:** şimdi günlük kullanımda yeniye geç, eskiyi yerinde bırak; bir oyunu yeni editörde baştan sona yapıp memnun kalınca eskiyi kaldır.

## Hazır olan

- **Eşitlik:** eski motorun özellikleri tek tek karşılaştırıldı (`ozellik-envanteri.md`). Karşılıksız kalan yok; üç küçük şey bilerek alınmadı: Linux arm64 oyuncusu, `0`–`9` ile kayıt yeri seçme, kendini açan `.sh`.
- **Yeni olan:** telefon ekranı, çanta, tıklanabilir alanlar, süreli seçim, galeri, bölümler, blok betik, ekran okuyucu, birlikte çalışma, modlar, video, parçacık ve filtreler.
- **Projelerin:** eski projeler dönüştürücüyle açılıyor. Üç örnek ve senin üç projen dönüştürülüp botla sonuna kadar oynandı; asılları değişmedi.
- **Örnek oyun:** Sessiz Frekans, iki dilde, bütün hazır mekaniklerle. Rehber Türkçe ve İngilizce.

## Denenen ve denenmeyen

| Yer | Durum |
|---|---|
| Linux (editör ve oyun) | Denendi |
| Chrome, Firefox (oyun) | Denendi |
| Android oyunu | Emülatörde denendi (Android 9 ve 16). Son hâli gerçek telefonda denenmedi |
| Android editörü | Emülatörde. Gerçek telefonda denenmedi |
| Windows | Derleniyor, oyun Wine'da açıldı. Gerçek Windows'ta hiç denenmedi |
| Mac, iPhone, iPad, Safari | Yalnız kod denetimi. Hiçbir Apple cihazında açılmadı |
| Gerçek kumanda, gerçek ekran okuyucu | Denenmedi |
| Mağazaya yükleme (Play, itch.io, Steam) | Denenmedi, hesap ister |

Bilinen sınırlar: yazarın kendi gölgelendiricisi yok, yapay zekâ yardımcısı ve varlık mağazası sonraya bırakıldı.

## Onaylarsan ne olur

**1. adım: geçiş (geri alması kolay)**
- Super+D'deki "Rowl Engine" yeni editörü açar; eskisi "Rowl Engine (eski)" adıyla kalır.
- Projelerin yeni klasörlere dönüştürülür, asılları yerinde durur.

**2. adım: emeklilik (ayrı onay ister)**
- Eski hâl `eski-motor` etiketiyle saklanır; istenince geri açılır.
- `engine/`, `editor/`, `tests/`, `tools/` ve öbür eski klasörler, eski CI işleri ve eski rehberler kaldırılır.
- Eski örnek projeler (`samples/`) kalır; dönüştürücünün sınamaları onları kullanır.
- `rowl2/` içeriği deponun köküne taşınır. Bütün açık dallar bundan etkilenir; önce onlar birleştirilir ya da kapatılır.
- Kendi projelerine ve kayıtlarına dokunulmaz.

## Onaylamazsan

İkisi yan yana durur. Zararı yok; yalnız depo büyük kalır ve eski CI işleri sürer.

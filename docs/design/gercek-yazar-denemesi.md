# K52: Gerçek yazarla erken deneme

- **Durum:** Öneri, Chaple onayı bekliyor (2026-12-06)
- **Tarih:** 2026-12-06
- **Dayandığı kararlar:**
  - K27 (`docs/design/faz0-yol-haritasi.md`, `docs/design/inspector-redesign-concept.md`): hedef kullanıcı önce kod bilmeyen yazar (karar 24), Basit/İleri kip (karar 12), eski görünüm temel alınır.
  - K36 (`docs/design/editor-cekirdegi.md`): komut sistemi, kalıcı geçmiş `.rowl/history/`, deneme dalı, komut birleştirme penceresinin K52 ile ayarlanması (§8).
  - K10, K9, K12 (`docs/design/editor-modulleri.md`, `docs/adr/0006-editor-arayuz-dili.md`, `docs/adr/0008-sahne-gomme.md`): eşit paneller, sekme grupları, isimli yerleşimler, telefonda sade kip (karar 3).
  - K11 (`docs/design/telemetri.md`): `tracing` tabanlı JSONL olay toplama, `private` alanların ayıklanması, açık rıza ve KVKK/GDPR kuralları.
  - K37 (`docs/design/ajan-test-altyapisi.md`): `rowl-storybot`, `rowl-telemetry-cli`, `rowl_view_snapshot`.
  - K26 (`docs/design/butceler.md`): PC ve orta Android editör bütçeleri.
  - K1 (`docs/design/veri-modeli.md`): sahne başına dosya düzeni ve proje dizini.
  - K54, K56, K57 (`docs/design/faz0-yol-haritasi.md`): hata bildirme, açık beta ve vitrin oyunu bağlantıları.

## 1. Amaç ve eski motorda bugün ne var

Eski planda ilk gerçek kullanıcı teması Faz 6'ya bırakılmıştı (`docs/design/faz0-yol-haritasi.md` K52). Editörün temel akışı oturduktan sonra yapılan büyük düzeltmeler pahalı olduğu için, kod bilmeyen 1–2 gerçek yazar editörü daha Faz 3 içinde dener. Amaç yeni özellikleri değil, ilk açılıştaki anlaşılırlığı, metin yazma akışını, geri almayı (K36) ve panel düzenini (K10) erken doğrulamaktır.

**Eski motorda bugün ne var (kısa kanıt):**
- **Yalnız geliştirici kıyaslama araçları var:** `editor/Services/EditorInteractionBenchmark.cs` başsız arayüz sürelerini ölçer; gerçek yazar oturumuna dönük görev ya da kullanılabilirlik ölçümü yoktur.
- **Yalnız ajan telemetrisi var:** `editor/Tools/RowlEye/Ai/AiTelemetryHub.cs` yapay zekâ ajanları için bellek içi olay yayını tutar; editör kullanım telemetrisi yoktur (`docs/design/ozellik-envanteri.md` GT-01, GT-07).
- **Kırılgan geri alma ve yoğun arayüz:** `editor/Services/UndoRedoService.cs` bellekte 50 adımla sınırlıdır; `docs/design/inspector-redesign-concept.md` §1 eski Denetçi'de tek düğümde ~62 kontrol ve teknik terimler saptamıştır.
- **Mobil editör ve öğretici yok:** `docs/design/ozellik-envanteri.md` ED-41 ve ED-42 yalnız belgede kalmıştır.
- **Gerçek yazar denemesi:** bugüne dek **ölçülmedi**.

## 2. Önerilen deneme modeli

| Seçenek | Nasıl çalışır | Artısı | Eksisi |
|---|---|---|---|
| **A: Serbest deneme + anket** | Yazara sürüm verilir, sonunda form doldurtulur | Kurulumu en kolay | Yazarın nerede takıldığı görülmez; hafıza yanlıdır |
| **B: Rehberli 10 görev + gözlem + rızalı telemetri (önerilen)** | 1–2 yazar aynı görev listesini uygular; gözlem notu ve rızalı yerel olay kaydı birlikte toplanır | Takılma noktası anında görülür; K36/K10 sayılarla ölçülür; sunucu gerektirmez | Oturum başına 60–90 dk gözlemci zamanı ister |
| **C: Erken açık beta** | Çok kişiye dağıtım ve uzak toplama | Geniş çeşitlilik | Uzak sunucu (K49) ve hata ayıklama (K54) gerekir; Faz 3 için erken |

**Önerilen seçenek: B.** Faz 3 hızına uygundur, uzak sunucu altyapısını beklemez ve nitel gözlemi K11 sayısal verisiyle birleştirir.

**Katılımcı profili (1–2 yazar):**
- **Hedef:** Kod ve oyun motoru bilmeyen, görsel roman veya etkileşimli hikâye yazmak isteyen kişi (K27).
- **Dağılım:** İdeal olarak 1 kişi hiç oyun motoru kullanmamış düz metin yazarı, 1 kişi temel düzeyde başka bir araç görmüş amatör yazar olur.
- **Dil:** Oturum Türkçe arayüzle (`editor.tr.json`) yürütülür; terim karmaşası doğrudan not edilir.

## 3. Cihazlar ve çalışma düzeni

Deneme hem PC hem telefon deneyimini sınar (`docs/design/faz0-yol-haritasi.md` karar 3, `docs/design/butceler.md` §1):

| Cihaz | Hedef ortam | Kapsam | Kayıt toplama |
|---|---|---|---|
| **PC (masaüstü)** | Linux veya Windows masaüstü | Tam editör: grafik, Hiyerarşi, Denetçi, Oyna modu, Dock panelleri | Yerel JSONL dosyası + gözlem notu |
| **Telefon (Android)** | Orta sınıf Android (4 GB, K26 ana hedefi) veya test telefonu | Sade kip (karar 3 / K12): metin düzenleme, seçim bağlantısı, sahne önizleme ve sınama | Yerel JSONL + `adb` veya oturum sonu dışa aktarma |

- **Oturum kuralı:** Gözlemci yazara görev sırasında yol göstermez. Yazar takıldığında 30–60 saniye kendi çözümü aranır; yine aşamazsa takıldığı yer "engelleyici" olarak işaretlenir ve yalnızca sonraki görevlere geçebilmesi için en küçük ipucu verilir.
- **Hazır başlangıç paketi:** Sıfırdan çizim/ses arama yükünü önlemek için yazarın önüne 2 karakter portresi, 2 arka plan ve 2 kısa ses içeren küçük bir deneme varlık klasörü konur.

## 4. Görev listesi örneği (10 görev)

Her görev tek bir yazar işini hedefler. Teknik terim ("bileşen", "UUID", "Dock") görev metninde kullanılmaz.

| # | Yazar görevi | Cihaz | Ne sınanır |
|---|---|---|---|
| 1 | Editörü aç, yeni proje oluştur ve örnek varlıkları gör | PC | Proje merkezi, ilk açılış anlaşılırlığı, varlık tarayıcısı |
| 2 | İlk sahneye bir arka plan ve bir karakter koy, yerini ayarla | PC | Hiyerarşi, Sahne Görünümü sürükleme, Denetçi Basit kip |
| 3 | Karakterin adını, duygusunu ve 3 satır konuşmasını yaz | PC | Uzun metin yazma (`AvaloniaEdit`), karakter/diyalog terimleri |
| 4 | İkinci sahneyi ekle ve oyuncuya 2 seçenek sunup farklı sahnelere bağla | PC | Hikâye Grafiği, düğüm bağlama, seçim alanları |
| 5 | Seçeneklerden birini yalnız belirli bir durum sağlanınca görünür yap | PC | Kodsuz koşul kurma (`when`), `if_false` gizli/kilitli ayrımı |
| 6 | Sahneye müzik ve kısa bir ses efekti ekleyip editörde dinle | PC | Ses önizleme ve yazar dili terimleri |
| 7 | Oyunu editör içinde başlat; oynarken bir yazım hatasını düzeltip devam et | PC | Oyna modu, canlı yenileme (K28), Denetçi → sahne akışı |
| 8 | Son değişikliği geri al, editörü kapatıp aç ve yine geri al; ardından bir kayıt noktası adlandır ve "Deneme başlat → değiştir → Vazgeç" dene | PC | **K36** kalıcı geçmiş, komut birleştirme ve deneme dalı |
| 9 | Yazarken kullanmadığın panelleri kapat veya yan yana taşı, ardından "Yazma" ve "Test" düzenleri arasında geç | PC | **K10 / K9** eşit panel düzeni ve isimli yerleşimler |
| 10 | Aynı projeyi telefonda aç; bir diyalog satırını düzelt, yeni bir seçenek metni ekle ve sahneyi telefonda çalıştır | Telefon | **K12 / K10** sade kip, `EditText` yazma, `NativeSceneView` |

## 5. K36 ve K10'un bu denemede ölçülmesi

### 5.1 K36 — Geçmiş ve geri alma ölçümleri

`docs/design/editor-cekirdegi.md` §8'de açık bırakılan komut birleştirme penceresi ve deneme dalı anlaşılırlığı Görev 3, 7 ve 8'de ölçülür:
- **Komut birleştirme doğruluğu:** Yazar `Ctrl+Z` yaptığında beklediği anlamlı bloğun mu, yoksa tek harfin mi geri alındığı sayılır ("beklenmeyen küçük adım" ve "fazla silinen blok" sayısı).
- **Kapat–aç sürekliliği:** Editör yeniden açıldıktan sonra geri al/yinele düğmelerinin çalışır kaldığının yazar tarafından fark edilme oranı.
- **Kaydetme kaygısı:** "Kaydedilmemiş değişiklik" olmadan anlık disk yazımının güven verip vermediği; isimli kayıt noktası ile `Vazgeç` (deneme dalı) düğmelerinin farkının anlaşılması.
- **Hız ve arka plan yazımı:** `editor.action` olaylarında geri alma/yineleme süresinin K26 bütçesinde (masaüstü ≤ 16 ms, orta Android ≤ 33 ms) kalıp kalmadığı.
- **Mevcut durum:** Gerçek yazarla **ölçülmedi** (Faz 3'te doldurulacak).

### 5.2 K10 — Panel düzeni ölçümleri

`docs/design/editor-modulleri.md` §5'teki eşit panel modeli (`IPanelRegistry`), isimli yerleşimler ve `PhonePanelBehavior` kuralları Görev 2, 4, 9 ve 10'da ölçülür:
- **Doğru paneli bulma:** Yazar "karakteri ekle", "yazıyı değiştir" veya "sorunu gör" isterken ilk tıklamada doğru panele gitme oranı ve yanlış panel gezme sayısı.
- **Sekme ve bölme akışı (K9):** Bir paneli başka bir sekme grubuna sürükleme, ayırma ve "Yazma" / "Test" isimli yerleşimlerini kullanarak eski düzene dönme başarısı.
- **Seçim eşgüdümü (`ISelectionService`):** Grafikte veya Hiyerarşi'de seçilen nesnenin Denetçi ve Sahne Görünümü'nü şaşırtmadan güncelleyip güncellemediği.
- **Telefon sade kipi (K12):** `PrimaryTab` ile `BottomSheet` geçişlerinde yazarın kaybolmadan metin düzenleyip oynatma ekranına dönebilmesi; tek görevdeki dokunuş sayısı.
- **Mevcut durum:** Gerçek yazarla **ölçülmedi** (Faz 3'te doldurulacak).

## 6. Başarı ölçütleri

Denemenin amacı yazarları "geçti/kaldı" diye sınamak değil, editör tasarımının eşiklerini sınamaktır:

| Ölçüt | Hedef eşik | Nasıl ölçülür | Bugünkü durum |
|---|---|---|---|
| Görev tamamlama (yardımsız) | İlk 9 PC görevinde yazılımcı müdahalesi olmadan tamamlama | Gözlem kaydı | **Ölçülmedi** |
| Kritik veri kaybı veya çökme | 0 veri kaybı; çökme olursa açılış kurtarması eksiksiz | `.rowl/history/` + `panic` olayı | **Ölçülmedi** |
| K36 geri alma şaşkınlığı | Oturum boyunca komut birleştirmeden kaynaklı şikâyet ≤ 1 | Gözlem + `Undo`/`Redo` olayları | **Ölçülmedi** |
| K10 panel bulma | İsimli yerleşim değiştirme ve panel ayırma ek açıklama olmadan tamamlanır | Gözlem + yerleşim değişim olayı | **Ölçülmedi** |
| Algılanan tepki hızı | K26 bütçe aşımı uyarısı 0'a yakın; yazar "yavaş/takıldı" demez | `telemetri.md` K26 aşım olayları | **Ölçülmedi** |
| Telefon sade kipi | Görev 10 klavye bozulması ve odak kaybı olmadan biter | Android oturum kaydı | **Ölçülmedi** |
| Oturum sonu değerlendirme | Yazarın "bunu bir daha kullanır mısın?" yanıtı ve en zor 3 nokta listesi | Kısa çıkış görüşmesi | **Ölçülmedi** |

## 7. Telemetri, kayıt ve gizlilik kuralları (KVKK/GDPR)

Deneme sürümü `docs/design/telemetri.md` §4'teki "Test sürümü (test kullanıcıları)" sınıfındadır ve KVKK/GDPR ilkelerine sıkı biçimde uyar:
- **Açık rıza şartı:** Deneme başlamadan önce yazara hangi olayların kaydedileceği sade Türkçe bir ekranla gösterilir. Rıza verilmeden telemetri başlatılmaz; yazar deneme sırasında tek düğmeyle kaydı durdurabilir.
- **Toplanan veriler (yalnız yapısal olaylar):**
  - Rastgele oturum kimliği (`session`), cihaz sınıfı, ekran çözünürlüğü, işletim sistemi ve sürüm bilgisi.
  - Zaman damgalı `editor.action` olayları: panel seçimi, yerleşim değiştirme, komut türü, geri alma/yineleme/deneme dalı kullanımı, Oyna modu başlatma/durdurma.
  - Performans ve hata kayıtları: süre bütçesi aşımları, `error`/`warn`/`panic` kayıtları (`telemetri.md` §2).
- **Kesinlikle toplanmayanlar (`private` süzgeci):**
  - Yazarın yazdığı diyalog, sahne başlığı, karakter adı, değişken değerleri ve özel dosya/varlık içerikleri (`docs/design/motor-modulleri.md` §6.1).
  - Gerçek ad, e-posta, IP adresi veya cihaz seri numarası.
- **Ses ve ekran kaydı kuralı:** Gözlem amaçlı ekran veya sesli düşünme kaydı alınırsa bunun için ayrı açık onay istenir; kayıtlar yalnızca ekip içi analiz boyunca saklanır, bulgular rapora geçirilince silinir.
- **Yerel toplama ve aktarım:** Uzak sunucu (K49) henüz yoksa olaylar yazarın cihazında yerel JSONL dosyasında birikir (`telemetri.md` §6). Oturum sonunda yazarın onayıyla yalnızca anonimleştirilmiş özet paketi (`rowl-telemetry-cli` çıktısı) alınır.

## 8. Bulguların editör tasarımına dönüşü

Deneme bittikten sonra ham telemetri ile gözlem notları tek bir bulgu listesine çevrilir:
1. **Veri çıkarımı:** `rowl-telemetry-cli` ile görev süreleri, en çok geri alınan komutlar, panel geçiş döngüleri ve hata olayları çıkarılır; takılınan ekranların görüntüsü `rowl_view_snapshot` ile eklenir.
2. **Sınıflandırma:** Her bulgu dört sınıftan birine yazılır: *engelleyici* (görevi durdurdu), *sürtünme* (fazla tıklama/arama), *dil hatası* (terim anlaşılmadı), *beklenen ama eksik* (yazar aradı ama bulamadı).
3. **Tasarım geri beslemesi:**
   - **Denetçi ve metinler (K27):** Anlaşılmayan etiketler `editor.tr.json` içinde sadeleştirilir; varsayılan açık alanlar güncellenir.
   - **Panel varsayılanları (K10, K9, K12):** Sık açılıp kapanan veya hiç bulunamayan paneller için varsayılan `"Yazma"` / `"Test"` yerleşimleri ve `PhonePanelBehavior` değerleri düzeltilir.
   - **Geçmiş ve birleştirme (K36):** Metin ve sürükleme komut birleştirme pencereleri ölçülen `Ctrl+Z` şaşkınlıklarına göre ayarlanır.
   - **Öğretici ve destek girdisi (K40, K54):** İpuçlarının gerektiği yerler başlangıç şablonuna ve ilk açılış ipuçlarına yazılır.
4. **Doğrulama:** Engelleyici bulgular düzeltildikten sonra ikinci yazarla (veya doğrulama turunda) aynı görev seti tekrarlanarak iyileşme doğrulanır.

## 9. Veri modeli ve dosya biçimi etkisi (K1 uyumu)

- **Proje ve kayıt dosyalarına etki yok:** K52 denemesi `project.rowl.json`, `rowl.scene/1`, `variables.json` ve oyuncu kayıt biçimlerini (`docs/design/veri-modeli.md`) **değiştirmez**.
- **Geçmiş deposu aynı kalır:** `.rowl/history/` biçimi (`docs/design/editor-cekirdegi.md` §3) korunur; yalnızca komut birleştirme zaman penceresi yapılandırma değeri güncellenir.
- **Editör yerel ayarı ve telemetri:** Yazarın telemetri rızası proje dosyasına değil, editörün kullanıcı yerel ayarlarına yazılır (projeyi paylaşırken git'e girmez). K11 `editor.action` kataloğuna panel ve deneme dalı olay adları eklenir; tümü `private` süzgecinden geçer.

## 10. Hangi fazda yapılır (faz haritası §10 uyumu)

| Faz | K52 işi | Dayanak |
|---|---|---|
| **Faz 0 (şimdi)** | Bu belge ile deneme protokolünün, 10 görevin ve KVKK/GDPR sınırlarının onaylanması | `docs/design/faz0-yol-haritasi.md` K52 |
| **Faz 1–2** | `rowl-telemetry` içinde `private` alan atma kuralının ve `rowl-telemetry-cli` oturum özetinin hazır olması | K11, `motor-modulleri.md` §6.1 |
| **Faz 3 (Editör — ana iş)** | Şema tabanlı Denetçi, K36 geçmiş deposu, K9/K10 panel düzeni, K24 sahne görünümü ve K12 telefon sade kipi çalışınca 1–2 yazarla denemeler yapılır; bulgular **Faz 3 kapanmadan** editöre işlenir | `faz0-yol-haritasi.md` §10 |
| **Faz 5–6** | Tek tıkla hata bildirme (K54) ve geniş kapsamlı açık beta (K56) bu deneyimin devamı olarak açılır | K54, K56 |

## 11. Açık sorular (Chaple'a) ve kalan listesi

**Açık sorular (Chaple'a):**
1. Faz 3'teki 1–2 gerçek yazar nasıl bulunacak (yakın çevre, yerel yazar/oyun topluluğu; profil dağılımı uygun mu)?
2. Oturumlarda yalnız gözlem notu + K11 JSONL telemetrisi mi alınsın, yoksa yazarın ayrı rızasıyla ekran/ses kaydı da kullanılsın mı?
3. Telefon görevi (Görev 10) yazarın kendi Android telefonuna APK kurularak mı, yoksa test cihazında yüz yüze mi yapılsın?
4. Denemeye katılan yazarlara küçük bir teşekkür (ör. 1.0 sürümü hediyesi) öngörülüyor mu?

**Kalan listesi:**
- Faz 0: Bu belgenin Chaple tarafından onaylanması.
- Faz 1: `rowl-telemetry` `private` alan ayıklama kuralının ve `editor.action` şemasının K11 kataloğuna eklenmesi.
- Faz 3 (deneme öncesi): Görev 1–10 için örnek varlık paketinin, sade Türkçe rıza ekranının ve çıkış görüşmesi sorularının hazırlanması.
- Faz 3 (deneme sonrası): K36 komut birleştirme penceresi ve K10 varsayılan panel yerleşimlerinin gerçek yazar verisiyle kalibre edilmesi.

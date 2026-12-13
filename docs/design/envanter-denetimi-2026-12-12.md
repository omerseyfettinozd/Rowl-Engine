# K22 envanter denetimi — yer ve faz varlığı (2026-12-12)

- Denetlenen: `docs/design/ozellik-envanteri.md` tamamı (§1–§6 tabloları, §0, §7, §8, §9, §10).
- Çapraz kaynak: `docs/design/faz0-yol-haritasi.md` §10 (Faz 0–6 ve K listeleri).
- Dar ölçüt: satırda "Yeni motorda yeri" ve "Faz" hücresi dolu mu?
- Geniş ölçüt: §8'de "belirsiz" denen yer tabloya işlenmiş mi; §0 kararları (K42–K45, K4, K1) tabloda güncel mi; yeri §10'da bir fazda mı?

## Özet

- Fiili satır sayısı: 183 (OY 73, HK 22, VP 20, ED 44, PL 12, GT 12).
- Belge §7 toplamı 181 diyor. Fark OY-18b ve OY-54b satırları.
- Fiili durum dağılımı: tam 120, kısmi 37, yalnız belgede 26. §7 kısmi sayısını 35 yazmış.
- Dar ölçütle yeri+fazı tam: 183/183 satır. Boş hücre: 0.
- Faz dağılımı: Faz 1: 27, Faz 2: 64, Faz 3: 46, Faz 4: 23, Faz 5: 3, Faz 6: 20.
- Görevdeki "Faz 1..5" aralığı §10'daki Faz 6'yı dışlıyor. Denetimde Faz 6 geçerli sayıldı. Gerekçe: envanter satır 30 ve §10 Faz 6'yı tanımlıyor.
- "kapsam dışı/kaldırıldı" faz değeri hiçbir satırda yok.
- Geniş ölçütle eksik: 18 satır. 17'si §8'in belirsiz listesinde. 1'i ek bulgu (OY-36).
- §8'deki 17 kodun tablosunda yer ve faz hücresi dolu. Eksik, hücrenin boşluğu değil.
- Eksik türü: yer tek sahibiyle kesin değil, ya da §0 kararı tabloya işlenmemiş (K42–K45 hiçbir satırda geçmiyor).
- §10 notu: K41 §10'da hiçbir fazda yok ama 13 satırda geçiyor. 52 satırda yerdeki K'nın §10 fazı satır fazıyla eşleşmiyor (ör. VP-01: K14/Faz 1, K14 §10'da Faz 2). Bunlar dar ölçütte eksik sayılmadı. §10 "dayandığı kararlar" listeliyor; karar fazı ile uygulama fazı ayrı olabilir. Desen Chaple onayına bırakıldı.

## Eksikler tablosu

| Özellik | Eksik: yer/faz | Öneri: yer/faz ve gerekçe |
|---|---|---|
| OY-14 Sesli geçmiş tekrarı | Yer: §8 "K13/K6 arasında" diyor | Öneri: ana yer K13, destek K6; Faz 6 korunur. Gerekçe: benzer OY-13 backlog ekranı tek başına K13. |
| OY-27 Galeri (CG) | Yer: §8 kilit açma modeli sahibi yok diyor; tablo K13+K1 | Öneri: K42 (ana) + K13 + K1; Faz 6 korunur. Gerekçe: §0 K42 galeriyi açıkça sayıyor. |
| OY-28 Müzik odası | Yer: §8 kilit açma modeli sahibi yok diyor; tablo K13+K6 | Öneri: K42 (ana) + K13 + K6; Faz 6 korunur. Gerekçe: §0 K42 müzik odasını açıkça sayıyor ve benzer OY-27 de K42. |
| OY-29 Başarımlar | Yer: §8 kilit açma modeli sahibi yok diyor; tablo K13+K1 | Öneri: K42 (ana) + K13 + K1; Faz 6 korunur. Gerekçe: §0 K42 başarımları `persistent` değişkenlere bağlıyor. |
| OY-31 Bölüm seçme ekranı | Yer: §8 K13/K6 arasında diyor; tablo yalnız K13 | Öneri: K42 + K13; Faz 6 korunur. Gerekçe: §0 K42 bölüm seçme ekranını açıkça sayıyor. |
| OY-36 Ekran okuyucu / sertifika (ek bulgu) | Faz: satır metni "kapsam dışı ilan edilmiş" diyor ama faz 6 yazıyor | Öneri yok. Bkz. Chaple kararı gerekenler. |
| OY-53 Gölgelendirici/art-işlem/parçacık | Faz: §0 yeri K4'e bağladı, tablo K4/Faz 6; K4 §10'da Faz 2 | Öneri: yer K4 kesin; Faz 6 korunur. Gerekçe: aynı K4'lü yalnız belgede özellik OY-50 de Faz 6, çalışan K4 özellikleri Faz 2. |
| HK-04 `condition` bileşeni | Yer: §8 K1 mi K7 mi açık diyor; §0 "K1'de kaldırıldı, yerini `when` aldı" diyor, tablo eski haliyle K1+K7 | Öneri: yer "K1 (`when`; `condition` kaldırıldı)" + K7 destek; faz "kaldırıldı" (karşılığı `when`, K7 ile Faz 2). Gerekçe: §0 kaldırma kararını yazıyor; benzer HK-06 koşul işi K7/Faz 2. |
| HK-19 Görsel (blok) betik | Yer: §8 blok editörü sahibi yok diyor; tablo yalnız K7 | Öneri: K43 + K7; Faz 6 korunur. Gerekçe: §0 K43 blok betiği Luau'ya derlenen editör olarak tanımlıyor. |
| HK-20 Noktala-tıkla araçları | Yer: §8 hiçbir K üstlenmiyor diyor; tablo yalnız K13 | Öneri: K44 (ana) + K13; Faz 6 korunur. Gerekçe: §0 K44 noktala-tıklayı açıkça sayıyor. |
| HK-21 Editörde yapay zekâ yardımcısı | Yer: §8 K36 çekirdek mi K41 arayüz mü belirsiz diyor; tablo yalnız K36 | Öneri: K45 + K36; Faz 6 korunur. Gerekçe: §0 K45 yapay zekâ yardımcısını sayıyor; benzer ED-42 de K45. |
| HK-22 Zamanlı seçim / mini oyun | Yer: §8 hiçbir K üstlenmiyor diyor; tablo yalnız K7 | Öneri: K44 (ana) + K7; Faz 6 korunur. Gerekçe: §0 K44 zamanlı seçim ve mini oyunları sayıyor; betik tarafı benzer HK-06 gibi K7. |
| ED-10 Varlık Mağazası | Yer: §8 mağaza modeli ayrı karar diyor; tablo yalnız K33, §0 §12+K33+K38 diyor | Öneri: yer K33+K38. Faz önerisi yok. Bkz. Chaple kararı gerekenler. |
| ED-41 Editör mobilde | Faz: yer K12 yazılı ama K12 §10'da Faz 3, satır Faz 6 | Öneri: yer K12 korunur; Faz 6 korunur. Gerekçe: yalnız belgede editör özellikleri ED-10 ve ED-42 de Faz 6. |
| ED-42 Başlangıç şablonları + öğreticiler | Yer: §8 K36/K41 belirsiz diyor; tablo yalnız K36 | Öneri: K45 + K36; Faz 6 korunur. Gerekçe: §0 K45 şablon ve öğreticileri sayıyor; benzer HK-21 de K45. |
| PL-11 Düşük cihaz bütçesi | Yer: §8 K37/K38 arası diyor; ikisi de §10'da Faz 6 değil | Öneri yok. Bkz. Chaple kararı gerekenler. |
| GT-09 Hata kopya özeti | Yer: §8 "bir kısmı" diyor; tablo tek satır K11/Faz 4 | Öneri: satırı böl — çökme günlüğü K11+K38, Faz 4; sorun listesi K37 altyapı, kapsam dışı ürün fazı. Gerekçe: çökme günlüğünün benzeri OY-69 zaten K11+K38/Faz 4. |
| GT-12 CI / dışa aktarma betikleri | Faz: §8 ürün özelliği değil altyapı diyor; K37 §10'da Faz 1, satır Faz 6 | Öneri: faz "kapsam dışı (ürün fazı yok)"; yer K37 altyapı. Gerekçe: §8 satırı ürün özelliklerinden ayırıyor; benzer GT-08 test kapıları da K37 altyapısı. |

## Chaple kararı gerekenler
**Çözüldü (Chaple, 2026-12-12; yol haritası karar 31–32):** ED-10 Faz 6; PL-11 K37 + K38, Faz 2; OY-36 Faz 6 (kapsam dışı değil); §10: K41 → Faz 3, K42–K45 → Faz 6, desen kabul.


Bunlarda benzer özelliklerden tek yönlü öneri çıkmıyor:

- ED-10 fazı: Faz 5 mi (benzer VP-06 mod yöneticisi K33/Faz 5), Faz 6 mı (yalnız belgede panel deseni)? Yeri §0'a göre K33+K38 öneriliyor.
- PL-11 sahibi ve fazı: K37 mi (benzer GT-04 ölçüm K37/Faz 2), K38 mi (benzer PL satırları K38)? Faz 6 korunacak mı?
- OY-36: faz "kapsam dışı" mı, Faz 6 mı? Satır metni kapsam dışı diyor. K17 kararı ekran okuyucuyu sonraya bırakıyor.
- §10 güncellemesi: K41 (13 satırda geçiyor, 5 satırda tek yer) ve §0'daki K42–K45 §10'da hiçbir fazda listeli değil. Hangi fazlara yazılacaklar? 52 satırlık "karar fazı farklı, satır fazı farklı" deseni bilinçli mi kabul edilecek?

## Uygulama (2026-12-12)

- `docs/design/ozellik-envanteri.md` satırlarına uygulanan öneriler ("Yeni motorda yeri" ve gerektiği yerde "Faz" hücreleri; başka hücreler değişmedi):
  - OY-14: `K13 + K6`, Faz 6 — hücre zaten önerideki gibiydi; yalnız §8 maddesi çözüldü işaretlendi.
  - OY-27: `K42 (ana) + K13 + K1`, Faz 6.
  - OY-28: `K42 (ana) + K13 + K6`, Faz 6.
  - OY-29: `K42 (ana) + K13 + K1`, Faz 6.
  - OY-31: `K42 + K13`, Faz 6.
  - OY-53: `K4`, Faz 6 — hücre zaten önerideki gibiydi; yalnız §8 maddesi çözüldü işaretlendi.
  - HK-04: `K1 (`when`; `condition` kaldırıldı) + K7 (destek)`, Faz: `kaldırıldı`.
  - HK-19: `K43 + K7`, Faz 6.
  - HK-20: `K44 (ana) + K13`, Faz 6.
  - HK-21: `K45 + K36`, Faz 6.
  - HK-22: `K44 (ana) + K7`, Faz 6.
  - ED-10: `K33+K38` (yalnız yer; Faz 6'ya dokunulmadı).
  - ED-41: `K12`, Faz 6 — hücre zaten önerideki gibiydi; yalnız §8 maddesi çözüldü işaretlendi.
  - ED-42: `K45 + K36`, Faz 6.
  - GT-09: `K11+K38 (çökme günlüğü); sorun listesi K37 altyapı` (satır bölünmedi; Faz 4 korunur).
  - GT-12: `K37 altyapı`, Faz: `kapsam dışı (ürün fazı yok)`.
- §8 "belirsiz" listesindeki ilgili maddelere `→ çözüldü 2026-12-12 (envanter-denetimi)` notu eklendi (PL-11 maddesi hariç). §7 toplamları düzeltildi: 183 satır, kısmi 37 (OY grubu 73 / kısmi 20).
- Kalan Chaple kararları (4): ED-10 fazı (Faz 5 mi, Faz 6 mı — yeri `K33+K38` uygulandı); PL-11 sahibi ve fazı (K37 mi, K38 mi; Faz 6 korunacak mı — satıra dokunulmadı); OY-36 fazı ("kapsam dışı" mı, Faz 6 mı — satıra dokunulmadı); §10 güncellemesi (K41 ve K42–K45'in fazları; 52 satırlık desen — dokunulmadı).

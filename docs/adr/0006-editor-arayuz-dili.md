# ADR 0006 — Editörün arayüz dili (K41)

- **Durum:** Kabul edildi, koşullu (Chaple, 2026-11-30): metin gecikmesi ek denemesi (`spikes/editor-text/`) 33 ms bütçesini tutmazsa yeniden açılır
- **Tarih:** 2026-11-30
- **Deneme:** `spikes/editor-ui/` (sayılar ve yöntem: `MEASURE.md`)

## Bağlam
Motor Rust (kesin). Editör için iki yol: eski editörün yolu olan C#/Avalonia (95 bin satır deneyim) ya da
tamamen Rust. Hedef kullanıcı **çok yazı yazan, kod bilmeyen yazar** (K27); editör PC ve tablette tam,
telefonda sade kip (karar 3). Hedefler: Linux, Windows, macOS, Android, iOS.

## Adaylar
| Aday | Sürüm | Lisans | Eleme |
|---|---|---|---|
| Avalonia + Dock | 11.3.23 (karşılaştırma: 12.2.0) | MIT | Geçti |
| egui + egui_dock (eframe, wgpu) | 0.37 / 0.22 | MIT/Apache (gömülü yazı tipleri OFL/UFL) | Geçti (metin eksikleri aşağıda) |
| Slint (masa başı) | 1.19 | GPL-3.0 · özel "royalty-free" · ticari | **Elendi:** izinli listede değil |
| Makepad (masa başı) | 1.0 | MIT | Denenmedi: ikincil kaynaklara göre ekran okuyucu yok ([AccessKit işi açık](https://github.com/intendednull/buiy/blob/main/docs/prior-art/makepad/history.md)), IME kısmi ([2026 Rust GUI taraması](https://blog.wybxc.cc/blog/rust-gui-survey-2026/)); belirgin üstünlük görülmedi |

## Deneme görevi ve eşikler
Aynı mini editör iki yolda: 1000 nesneli hiyerarşi, JSON şemadan 20 alanlı denetçi, 5400 karakterlik metin,
ortak wgpu sahne görünümü, 4 panelli dock (telefonda tek panel + sekme). Eşikler: `butceler.md` §3.

## Ölçümler (Linux, geliştirme makinesi; referans masaüstü değil)
| | Avalonia 11 AOT | Avalonia 12 AOT | egui | Bütçe |
|---|---|---|---|---|
| Açılış (sn) | 0,57 | 0,56 | 0,33 | ≤ 2,5 |
| Tuş → harf (ms) | 32 | 22 | 3,4 | ≤ 16 |
| Seçim → Denetçi (ms) | 32 | 25 | 3,4 | ≤ 30 |
| Alan → sahne (ms) | 32 | 10 | 3,4 | ≤ 33 |
| Bellek tepe (MB) | 535 | 538 | 236 | ≤ 800 |
| Linux dağıtım (MB) | 64 | — | 34 | ≤ 250 |
| Android APK (MB) | 31 | 33 | 23 | ≤ 120 |
| Arapça (sağdan sola) | ✅ | ✅ | ❌ sözcük sırası ters | |
| Renkli emoji | ✅ | ✅ | ❌ tek renk, birleşik emojiler parçalı | |
| Linux ekran okuyucu ağacı | ❌ yok | ✅ | ✅ | |

### Android (Honor, üst-orta; Redmi ölçülmedi)
| | Avalonia 11 | Avalonia 12 | egui | Bütçe |
|---|---|---|---|---|
| Açılış (sn) | 2,1 | 2,3 (tam AOT 1,4) | 0,44 | ≤ 4 |
| **Ekran klavyesiyle yazma** | ✅ | ✅ | ❌ **hiç çalışmıyor** | zorunlu |
| Tuş → harf, 5400 / 500 karakter (ms) | 215 / 66 | 176 / 66 | 17 / 17 (uygulama içi) | ≤ 33 |
| Seçim → Denetçi (ms) | 82 | 50 | 17 | ≤ 80 |
| Alan → sahne (ms) | 33 | 33 | 17 | ≤ 80 |
| Bellek PSS (MB) | 377 | 384 | 130 | ≤ 400 |
| Ekran okuyucu ağacı | kısmi | ✅ | ❌ yok | |
| Dokunma | ✅ | ✅ | ✅ | |

Gecikmeler iki adayda farklı noktada ölçülür (±1 kare); egui'nin üstünlüğü yönü olarak güvenilir, oranı değil.

## Eleme (deneme sonucu)
**egui, bu sürüm ve yapılandırmayla elendi:** Android'de editöre klavyeden tek harf yazılamadı (eframe 0.37 +
winit 0.30, GameActivity) ve ekran okuyucu ağacı boştu. Hedef kullanıcı yazar; tablet "tam editör" (karar 3).
Bunu aşmak kendi Android giriş katmanımızı yazmak ya da winit'e yama taşımak demek (ne kadar süreceği
denenmedi). Linux'ta ayrıca Arapça sözcük sırası ters ve renkli emoji yok.

## Puan tablosu (şablon ağırlıkları)
| Ölçüt (ağırlık) | Avalonia 11 | Avalonia 12 | egui |
|---|---|---|---|
| Hız (×3) | 2 | 3 | 5 |
| Mod / genişletme (×3) | 4 | 4 | 3 |
| Bellek güvenliği (×2) | 4 | 4 | 5 |
| Olgunluk ve bakım (×2) | 4 | 4 | 2 |
| Kullanım kolaylığı (×1) | 4 | 4 | 3 |
| Derleme süresi ve boyut (×1) | 3 | 3 | 4 |
| **Toplam / 60** | **41** | **44** | **45 (elendi)** |

Puanlar yargıdır. egui sayıda 1 puan önde ama elemeye takılıyor. Mod puanı: C# editör eklentisi derlenmiş
kitaplık olarak yüklenebilir (**NativeAOT bunu kapatır**; o zaman ReadyToRun, masaüstü açılışı ~1,0 sn).
Rust'ta kararlı eklenti ABI'si yok; eklenti Luau/WASM + şema ile olur.

## Karar (öneri)
**Editör Avalonia ile yazılsın, sürüm 12.** Neden: iki adaydan Android'de yazı yazılabileni bu; Türkçe harf,
Arapça, renkli emoji ve ekran okuyucu ağacı çalışıyor; 11'e göre daha hızlı, Linux erişilebilirliği ve
Android 16 uyumu var.

**Açık risk (onaydan sonra ilk iş):** Android'de tuş gecikmesi bütçeyi tutmuyor (500 karakterde 66 ms,
5400'de 176 ms; bütçe 33). Linux'ta da 22 ms (bütçe 16). Denenecekler: satır satır sanallaştıran düzenleyici
(AvaloniaEdit), diyaloğu satır başına ayrı kısa alanda düzenlemek, `TextBox` yerleşim maliyetinin profili.
500 karakterde bile 66 ms olduğundan yalnız metni bölmek yetmeyebilir; tutmazsa telefon bütçesi ya da bu
karar yeniden açılır.

**Sınanmayanlar:** Redmi; TalkBack ve Orca ile dinleme; Linux'ta gerçek IME (fcitx/ibus); Windows/macOS/iOS
çalıştırma (yalnız çapraz derleme); iOS ve web'de Avalonia derlemesi; Avalonia 12'de masaüstünde yazma.

## Diğer kararlara etkisi
- **K3 (köprü):** Avalonia seçilirse köprü kalır (`rowl-ffi`, csbindgen/cbindgen, hata ve panik sözleşmesi).
  egui seçilseydi kalkardı.
- **K9 (Dock):** `Dock.Avalonia` çalışıyor, yerleşim kaydedilip geri yükleniyor. Tuzaklar: System.Text.Json
  serileştiricisi döngü hatası veriyor (Newtonsoft gerekti); NativeAOT'ta kırpma ayarı ister.
- **K24 (sahne gömme):** Kare kopyalama 1280×720'de 1,4–2,7 ms, masaüstünde yeterli. Sıfır kopya Linux
  (Vulkan fd), Windows (D3D11) ve macOS (IOSurface) için API düzeyinde mümkün görünüyor; **Android'de
  tanıtıcı yok**, telefonda kopyalama kalır (çözünürlük sınırlanır). Denenmedi.
- **K12 (her cihazda editör):** Android'de sade kip çalışıyor (dokunma, yazma, sekmeler); metin gecikmesi ve
  bellek (384/400 MB) K12'nin işi. iOS ve web derlenmedi.
- **K31:** `rowl2/editor/` .NET çözümü + `rowl-ffi`.

## Sonuçlar
İyi: olgun metin ve masaüstü denetimleri, eski deneyim korunur. Kötü: iki dil, köprü bakımı, 2–3 kat bellek,
gecikme ve açılışta egui'nin gerisinde, Android'de metin gecikmesi. Kabul edilen risk: bu gecikme ve iOS
(hiç denenmedi).

## Yeniden bakma koşulu
- egui'ye bidi + renkli emoji + Android klavye girişi + erişilebilirlik gelirse,
- metin gecikmesi denemesi bütçeyi tutturamazsa,
- Avalonia veya Dock lisansı değişirse.

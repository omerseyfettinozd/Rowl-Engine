# ADR 0006 — Editörün arayüz dili (K41)

- **Durum:** Önerildi (taslak: **Android ölçümü bekliyor**)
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
| Android APK (MB) | 31 | — | 23 | ≤ 120 |
| Arapça (sağdan sola) | ✅ | ✅ | ❌ sözcük sırası ters | |
| Renkli emoji | ✅ | ✅ | ❌ tek renk, birleşik emojiler parçalı | |
| Linux ekran okuyucu ağacı | ❌ yok | ✅ | ✅ | |
| Android (açılış, IME, TalkBack, dokunma) | bekliyor | denenmedi | bekliyor | |

Gecikmeler iki adayda farklı noktada ölçülür (±1 kare); egui'nin üstünlüğü yönü olarak güvenilir, oranı değil.

## Puan tablosu (şablon ağırlıkları)
| Ölçüt (ağırlık) | Avalonia 11 | Avalonia 12 | egui |
|---|---|---|---|
| Hız (×3) | 3 | 4 | 5 |
| Mod / genişletme (×3) | 4 | 4 | 3 |
| Bellek güvenliği (×2) | 4 | 4 | 5 |
| Olgunluk ve bakım (×2) | 4 | 4 | 3 |
| Kullanım kolaylığı (×1) | 4 | 4 | 3 |
| Derleme süresi ve boyut (×1) | 3 | 3 | 4 |
| **Toplam / 60** | **44** | **47** | **47** |

Puanlar yargıdır; gerekçeleri:
- Mod: C# editör eklentisi derlenmiş kitaplık olarak yüklenebilir, **ama NativeAOT bunu kapatır** (o zaman
  ReadyToRun, açılış ~1,0 sn). Rust'ta kararlı eklenti ABI'si yok; eklenti Luau/WASM + şema ile olur.
- Olgunluk: egui 0.x sürümleriyle kırıcı değişiklik yapar; bidi ve emoji eksik.

**Şablonun ölçmediği, hedef kullanıcı için belirleyici olan:** metin (bidi, emoji, IME) ve ekran okuyucu.
Eşit toplamda bunlar Avalonia 12 lehine ayırır.

## Karar (öneri, geçici)
**Avalonia ile devam, sürüm 12** (11 değil). Neden: yazarın metni doğru görünüyor ve düzenleniyor, 12 ile
Linux ekran okuyucu ağacı var ve gecikmeler bütçeye yaklaşıyor. egui daha hızlı, küçük ve köprüsüz; ama
metin eksikleri bizim kapatamayacağımız (kütüphane içi) işler.

Kesinleşmeden önce gerekli: Honor ölçümü; Avalonia 12'de yazma/IME ve Android denemesi (12 yalnız Linux'ta
açılış, gecikme ve erişilebilirlik ağacı için sınandı); tuş gecikmesi (22 ms) 16 ms bütçesinin üstünde.

## Diğer kararlara etkisi
- **K3 (köprü):** Avalonia seçilirse köprü kalır (`rowl-ffi`, csbindgen/cbindgen, hata ve panik sözleşmesi).
  egui seçilseydi kalkardı.
- **K9 (Dock):** `Dock.Avalonia` çalışıyor, yerleşim kaydedilip geri yükleniyor. Tuzaklar: System.Text.Json
  serileştiricisi döngü hatası veriyor (Newtonsoft gerekti); NativeAOT'ta kırpma ayarı ister.
- **K24 (sahne gömme):** Kare kopyalama 1280×720'de 1,4–2,7 ms, masaüstünde yeterli. Sıfır kopya Linux
  (Vulkan fd), Windows (D3D11) ve macOS (IOSurface) için API düzeyinde mümkün görünüyor; **Android'de
  tanıtıcı yok**, telefonda kopyalama kalır (çözünürlük sınırlanır). Denenmedi.
- **K12 (her cihazda editör):** Android sonucu bekliyor. iOS ve web derlenmedi.
- **K31:** `rowl2/editor/` .NET çözümü + `rowl-ffi`.

## Sonuçlar
İyi: olgun metin ve masaüstü denetimleri, eski deneyim korunur. Kötü: iki dil, köprü bakımı, 2,3 kat bellek,
Linux'ta egui'den yavaş. Kabul edilen risk: Avalonia'nın Android/iOS olgunluğu (K12).

## Yeniden bakma koşulu
- egui'ye bidi + renkli emoji + Android IME gelirse,
- Avalonia Honor'da §3 bütçelerini tutmazsa,
- Avalonia veya Dock lisansı değişirse.

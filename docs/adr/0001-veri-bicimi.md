# ADR 0001 — Proje ve kayıt dosyalarının biçimi

- **Durum:** Yeniden açıldı (karar 14, 2026-11-29): Chaple ölçüm istiyor. `spikes/format/` sonuçlarıyla güncellenecek
- **Tarih:** 2026-11-29
- **Tasarım:** `docs/design/veri-modeli.md`

## Bağlam
Yeni veri modelinde sahne, şema, değişken ve kayıt dosyaları üç yerden okunup yazılacak:
- Rust motor,
- C# editör,
- elle (yazar, modcu, git farkı).

Bugün her şey JSON (nlohmann / System.Text.Json).

## Adaylar
| Aday | Lisans (okuyucu) | Eleme |
|---|---|---|
| JSON (serde_json / System.Text.Json) | MIT/Apache · MIT | Geçti |
| RON (Rusty Object Notation) | MIT/Apache | Geçti; C# okuyucusu yok, elle yazmak gerekir |
| TOML | MIT/Apache · (Tomlyn, BSD-2) | Geçti; iç içe derin yapıda (nesne → bileşen → alan) okunması zor |

## Değerlendirme
Bu kararın hız tarafı ölçülmedi. Sahne dosyaları küçük (KB düzeyi) ve her biçim yeterince hızlı, bu yüzden ayırt edici değil. Ayırt eden ölçütler: iki dilde destek, araç ekosistemi, elle düzenleme ve git farkı.

| Ölçüt (ağırlık) | JSON | RON | TOML |
|---|---|---|---|
| Hız (×3) | 5 | 5 | 4 |
| Mod/genişletme (×3): şema doğrulama, araç | 5 (JSON Schema, her dilde doğrulayıcı) | 2 | 3 |
| Bellek güvenliği (×2) | 5 | 5 | 5 |
| Olgunluk (×2) | 5 | 3 | 4 |
| Kolaylık (×1): elle yazma, yorum | 3 (yorum yok) | 4 | 4 |
| Boyut/derleme (×1) | 5 | 5 | 5 |
| **Toplam / 60** | **57** | **46** | **48** |

## Karar
JSON.
- Her dosya `"format": "rowl.<tür>/<sürüm>"` taşır.
- Şemalar JSON Schema olarak da yayınlanır; editör, motor ve dış araçlar aynı doğrulamayı yapar.
- Biçimlendirme sabittir: 2 boşluk girinti, anahtarlar şemadaki sırayla, dosya sonunda satır sonu. Böylece git farkları kararlı olur.

## Sonuçlar
- **İyi:**
  - İki dilde de hazır, hızlı, olgun okuyucu var.
  - Modcular ek araç kurmadan düzenleyebilir.
- **Kötü:** JSON'da yorum yok.
  - **Önlem:** Şemada `description` alanı; editör açıklamaları Denetçi'de gösterir.

## Yeniden bakma koşulu
Sahne dosyaları 1 MB'ı aşarsa ya da yükleme ölçümünde ayrıştırma süresi sahne değişiminin %30'unu geçerse ikili bir önbellek biçimi (ör. paket içinde `postcard`) eklenir. Kaynak dosyalar JSON kalır.

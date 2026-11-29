# ADR 0000 — Şablon ve karar süreci

Faz 0'daki her teknoloji kararı bu şablonla yazılır. Dosya adı `NNNN-konu.md`.
Ölçüm ayrıntısı denemenin `spikes/<konu>/MEASURE.md` dosyasında durur; ADR onu özetler.
Son söz Chaple'ındır: durum "Önerildi" olarak yazılır, Chaple onaylayınca "Kabul edildi" olur.

## Ortak ölçütler

**Eleme (biri bile tutmazsa aday elenir)**
- Ticari kullanım serbest: MIT, Apache-2.0, zlib, BSD, kamu malı. GPL ve statik bağlanan LGPL elenir.
- **Her cihaz (oyun + editör):** Oyunu oynatan motor da, editör tarafı da Linux, Windows, macOS, Android ve iOS üzerinde çalışabilir (derlenir ve resmi/etkin desteği var). Denemede yalnız Linux test edilir; diğerleri belgeden ve CI/derleme hedefinden doğrulanır, "ölçülmedi" diye açıkça yazılır.
- **Gözlemlenebilir:** Telemetri kancası takılabilir (süre, hata, olay); kara kutu değil. Bkz. `docs/design/telemetri.md`.

**Puanlama (1–5, ağırlıklı)**

| Ölçüt | Ağırlık |
|---|---|
| Hız | ×3 |
| Mod / genişletme desteği | ×3 |
| Bellek güvenliği (unsafe yüzeyi) | ×2 |
| Olgunluk ve bakım (son 12 ay sürüm, katkıcı) | ×2 |
| Kullanım kolaylığı | ×1 |
| Derleme süresi ve ikili boyutu | ×1 |

En yüksek puan 60.

## Deneme (spike) kuralları
- En çok 1–2 gün; kod atılabilir, üretim kodu değildir.
- Yer: `spikes/<konu>/` (kendi Cargo çalışma alanı; kök depoya bağımlılık eklemez).
- Aynı görev her adayla yapılır; ölçümler aynı makinede, `--release` ile alınır.
- Başsız ölçüm tek başına kabul değildir; görsel/ses denemeleri gerçek pencere ve gerçek GPU'da da ölçülür.
- `MEASURE.md`: komut, makine (CPU/GPU/çekirdek), sayılar, eşikle karşılaştırma.

---

# ADR NNNN — <Karar başlığı>

- **Durum:** Önerildi | Kabul edildi | Reddedildi | Yerini aldı: ADR NNNN
- **Tarih:** YYYY-AA-GG
- **Deneme:** `spikes/<konu>/`

## Bağlam
Hangi soruyu çözüyoruz, neden şimdi, bugünkü C++ motorda ne var.

## Adaylar
| Aday | Sürüm | Lisans | Eleme |
|---|---|---|---|

## Deneme görevi ve eşikler
| Görev | Eşik |
|---|---|

## Ölçümler
| Aday | Ölçüm 1 | Ölçüm 2 | … |
|---|---|---|---|

## Puan tablosu
| Ölçüt (ağırlık) | Aday A | Aday B | Aday C |
|---|---|---|---|
| **Toplam / 60** | | | |

## Karar
Seçilen aday, sabitlenen sürüm, neden.

## Sonuçlar
İyi olan, kötü olan, kabul ettiğimiz risk.

## Yeniden bakma koşulu
Hangi olay olursa bu kararı tekrar açarız (ör. kıran sürüm, lisans değişikliği, eşik aşımı).

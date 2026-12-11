# Faz 0 seçimleri — güncellik taraması (2026-12-11)

Kaynak: crates.io ve NuGet API (son kararlı sürüm, son güncelleme, 90 günlük indirme), GitHub depo etkinliği, web araması.
Denemelerde kullanılan sürüm: `rewrite/faz0-kararlar` dalındaki `spikes/` dosyaları.

## Özet

- Kabul edilmiş kararların hiçbiri yeniden açılmayı gerektirmiyor. Seçilen kütüphanelerin hepsi bakımda.
- 3 kütüphanenin yeni ana sürümü çıkmış (wgpu, ed25519-dalek, zstd). Faz 1 başında yükseltilir.
- 3 konu izlenecek: cosmic-text ↔ parley, Fluent'in bakım durumu, Basis Universal Rust bağı.

## Tablo

| Konu | Seçim | Denenen | Güncel (2026-12) | Durum |
|---|---|---|---|---|
| K4 çizim | wgpu | 30 | 31.0.1 (2026-12-05) | 🔁 Yükselt. 3 ayda bir ana sürüm normal. GLES ölçümü 31 ile yapılsın |
| K5 metin | cosmic-text | 0.19 | 0.19.0 (son sürüm 2026-04, depo 2026-10'da etkin) | 👀 İzle. Rakip parley (Linebender) 2026-12-02'de sürüm çıkardı, HarfRust'a geçti. Faz 1 öncesi küçük karşılaştırma önerilir |
| K6 ses | cpal | 0.18.2 | 0.18.2 | ✅ Güncel |
| K6 ses | opus | 0.4.0 | 0.4.0 | ✅ Güncel |
| K7 betik | mlua + Luau | 0.12.3 | 0.12.3 (2026-11-22); Luau 2026-12-04'te etkin | ✅ Güncel |
| K2 ECS | bevy_ecs | 0.20.1 | 0.20.1 | ✅ Güncel |
| K3 köprü | csbindgen | 1.9.8 | 1.9.8 (son sürüm 2026-05, 7 açık konu) | ✅ Güncel, küçük ve sakin proje |
| Editör | Avalonia | 12.2.0 (ADR 0006 karşılaştırması) | 12.2.1 | ✅ Güncel (yama sürümü) |
| Editör | Dock / AvaloniaEdit | 12.x / 12.0.0 | 12.2.0 / 12.0.0 | ✅ Güncel |
| K8 eklenti | wasmtime / wasmi | — | 51.0.1 / 2.0.5 | ✅ İkisi de etkin. iOS için Pulley derleniyor, iOS hız ölçümü yayımlanmamış → K8 denemesi bunu ölçmeli |
| K15 video | dav1d | — | 0.12.1 (2026-11-28) | ✅ Etkin |
| K18 çeviri | Fluent (fluent-rs) | — | fluent-bundle 0.16.0 (2025-05) | 👀 Mozilla bakım kipinde. Kararda Fluent yalnız okuma-yazma katmanı olduğu için risk düşük. Rust'ta MF2 (`mf2` sandığı) henüz olgun değil |
| K18 çeviri | Linguini (C#) | — | 0.11.0 | ✅ |
| K13 düzen | taffy | — | 0.16.1 (2026-11-30) | ✅ Etkin |
| K17 erişim | AccessKit | — | 0.25.2 | ✅ Etkin |
| K34 paket | ed25519-dalek | 2 | 3.0.0 (2026-07) | 🔁 Yükselt. İkincil kaynağa göre imzalar aynı, rastgele sayı kaynağı getrandom oldu; birincil kaynaktan doğrulanmadı |
| K34/K36 | blake3 | 1.8 | 1.8.9 | ✅ |
| K34/K36 | zstd | 0.13 | 0.14.5 | 🔁 Yükselt |
| K19 | rayon | — | 1.12.0 | ✅ |
| K11 | tracing | 0.1.44 | 0.1.44 | ✅ |
| Dağıtım | Velopack | — | 1.2.161 (1.3 önizlemede) | ✅ |
| K14 varlık | ktx2 | — | 0.5.0 | ✅ |
| K14 varlık | basis-universal (Rust bağı) | — | 0.3.1 (**2023-11**) | ⚠️ Bağ 2 yıldır güncellenmemiş. K14 denemesinde sıkıştırma ya derleme anında resmî Basis aracıyla yapılsın ya da başka bağ seçilsin |

## Yapılacaklar

1. Faz 1 başında: wgpu 31, ed25519-dalek 3, zstd 0.14 yükseltmesi. Paket imza testleri (28/28) yeniden koşulsun.
2. GLES ölçümü wgpu 31 ile yapılsın.
3. K14 denemesine Basis kodlayıcı yolu eklensin.
4. İsteğe bağlı: cosmic-text ↔ parley küçük karşılaştırması (Türkçe, ruby, sağdan sola, emoji, hız).
5. K8 denemesi iOS'ta Pulley ↔ wasmi hızını ölçsün.

## Doğrulanamayanlar

- wgpu 31'in GLES'e özel değişiklik listesi bulunamadı.
- Avalonia 12.2'nin mobil sürüm notları bulunamadı.
- ed25519-dalek 3.0 değişiklik listesi yalnız ikincil kaynaktan.

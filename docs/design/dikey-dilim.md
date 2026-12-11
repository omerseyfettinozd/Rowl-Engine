# Dikey dilim (Faz 0 §7) — plan

Amaç: Faz 0'da kazanan parçaları **tek küçük oyunda birlikte** çalıştırmak. Parçalar ayrı ayrı ölçüldü
(`olcumler-2026-12-11.md`); dilim, birlikte çalıştıklarının kanıtıdır. Onaylanırsa Faz 1 başlar.

Yer: `spikes/slice/`. Faz 0 deneme kodudur; `rowl2/`'ye taşınmaz (`kod-duzeni.md` §3), ürün kodu Faz 1'de
kurallara uyarak yeniden yazılır. Yine de crate sınırları `rowl2` ağacını taklit eder ki Faz 1'e ders taşısın.

## İçerik (yol haritası §7)
- 1 mekân (çayır), 2 karakter (Margot, Evelyn), diyalog, 1 seçim (2 sonlu), müzik.
- Kaydet / yükle; **hikâye değiştikten sonra yükleme** dahil (`veri-modeli.md` §9 kuralları).
- 1 Luau betiği (seçime göre değişken yazar).
- Telemetri (JSONL, `telemetri.md`).
- Linux ve Android'de çalışır; editörden 1 alanı düzenleme; hikâye botu dilimi baştan sona gezer.

## Kazanan parçalar
| Parça | Seçim | Kaynak |
|---|---|---|
| Veri | JSON, `rowl.<tür>/1` | ADR 0001, `veri-modeli.md` |
| Sahne / ECS | bevy_ecs 0.20.1 | ADR 0002 |
| Çizim / metin | wgpu 31 + winit 0.30 + cosmic-text 0.19; Android'de yüzeysiz Vulkan yoklaması + GL geri dönüşü; askıda cihaz tutulur | ADR 0004, ölçüm K19/K26 |
| Varlık | KTX2 UASTC (+zstd) hedef; dilimde PNG/JPEG de kabul (KTX2 yazıcısı spesifikasyona uygun değil) | K14 |
| Ses | cpal 0.18.2 + kendi küçük karıştırıcı, Vorbis için lewton | ADR 0005 |
| Betik | Luau, mlua 0.12.3 (`luau`, `vendored`), motorun geri kalanı mlua türü görmez | ADR 0007 |
| Koşul dili | storybot `expr.rs` (K25) | K37 |
| Köprü | C ABI (`extern "C"`), C# tarafı P/Invoke | ADR 0003 |
| Editör | Avalonia + sahne görünümü (kopya kip) | ADR 0006, 0008 |
| Bot | storybot yaklaşımı: bütün dallar + altın kare | K37 |

## Crate'ler
```
spikes/slice/
  Cargo.toml                 # çalışma alanı
  game/                      # örnek proje (rowl.project/1 …), varlıklar samples/first_light'tan
  crates/
    slice-frame/             # SÖZLEŞME: çekirdek → oyuncu kare tanımı + girdi olayları (şef yazar)
    slice-core/              # proje yükleme, hikâye çalışma anı (bevy_ecs), koşullar, Luau, kayıt/yükleme, telemetri
    slice-audio/             # cpal + karıştırıcı + lewton
    slice-player/            # winit + wgpu + cosmic-text; masaüstü ikili + Android cdylib (aynı kod)
    slice-ffi/               # editör için C ABI (alan düzenleme + anlık görüntü)
    slice-bot/               # başsız gezgin: bütün dallar, kayıt/yükleme senaryoları, altın kare
  editor/                    # Avalonia: tek alan düzenleme + sahne görüntüsü
```

## Kilometre taşları
1. **M1 çekirdek (başsız):** `slice-core` + `slice-bot` + örnek oyun. Bot bütün dalları gezer, Luau betiği koşar,
   kayıt/yükleme ve "hikâye değişti" senaryoları geçer, telemetri JSONL yazılır. PC + Honor (`adb shell`).
2. **M2 oyuncu:** `slice-player` + `slice-audio`: arka plan, iki karakter, metin kutusu, seçim düğmeleri
   (dokunma/fare/klavye), müzik. Linux penceresi + Android APK.
3. **M3 editör:** `slice-ffi` + Avalonia: bir alanı (ör. bir diyalog satırı) değiştir → oyun görüntüsü güncellenir.
4. **M4 kabul:** K26 bütçeleri (`butceler.md`), altın kareler (PC + Honor, GL + Vulkan), bot geçişi,
   ölçüm raporu; **Chaple gerçek pencerede dener**.

## Çıkış ölçütü (yol haritası §7b'den)
- Linux ve Android'de çalışıyor, ölçümler K26 eşiklerinin altında.
- Bot bütün dalları hatasız geziyor; kayıt/yükleme senaryoları geçiyor.
- Editörde alan düzenleme oyuna yansıyor.
- Chaple gerçek pencerede denedi.

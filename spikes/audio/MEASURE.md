# K6 — Ses denemesi: ölçümler (ARA SONUÇ, yarım)

> Durum: **yarım** (2026-11-30). Kota sınırı yüzünden ölçüm turu ortasında durduruldu.
> ADR (`docs/adr/0005-ses.md`) henüz yazılmadı. Eşikler: `docs/design/butceler.md` (K26).

## Makine ve komutlar
- Linux CachyOS 7.3, Ryzen 9 8940HX, PipeWire 1.6.11 (ALSA üzerinden cpal), `--release`, lto=thin.
- Test sesleri: `tools/gen_assets.sh` (ffmpeg sentez tonu → OGG Vorbis / Ogg Opus; lisanssız).
  10 dk'lık dosyalar `assets/gen/` altında üretilir, depoya girmez.
- Ölçüm: `tools/measure.sh [kira rodio cpal ma]` → `results/*.txt`.
  `ROWL_MUTE=1` → hoparlöre sessizlik gider, karışım yine kaydedilir (ölçümler sessiz).
  `ROWL_BUF=256` → üç adayda aynı aygıt tamponu. `ROWL_FMT=opus` → senaryoda Opus müzik.
- Lisans + unsafe: `python3 -I tools/audit.py [hedef-üçlü]`.

## Adaylar (dört ikili, aynı `common::Audio` yüzeyi)
| Klasör | Aday | Not |
|---|---|---|
| `kira-spike` | kira 0.12.6 | Kanal = alt iz, kısma = VolumeControl etkisi, Opus = kira `Decoder` |
| `rodio-spike` | rodio 0.23.0 | İz/tween yok: kanal = Player + karıştırıcı, geçişler 5 ms denetim iş parçacığı. Çözme ses iş parçacığında |
| `cpal-spike` | cpal 0.18.2 + kendi karıştırıcı | lewton/Opus çözücü iş parçacığı + rtrb; ses iş parçacığında tahsis/kilit yok |
| `ma-spike` | miniaudio 0.11.26 (maudio-sys 0.1.10) | ma_engine + ses grupları, FFI; Opus = Rust veri kaynağı (vtable) |

## Opus çözme yolu (ölçüldü)
| Çözücü | Hız (gerçek zamanın katı) | Not |
|---|---|---|
| lewton (Vorbis) | 492× | saf Rust |
| opus-decoder 0.1.1 (saf Rust) | **2×** | 30 sn dosyada; tek akış bir çekirdeğin yarısı → **elenir** |
| libopus (opusic-sys 0.7.9, BSD-3, statik cmake) | 436× | `ogg` 0.9 kap + `opus` 0.4 bağlaması; Android NDK desteği var |

Symphonia (kira/rodio'nun çözücüsü) Opus çözemez; dördünde de Opus `common/src/opus_file.rs` ile takıldı.

## Başlama gecikmesi (çağrı → ses iş parçacığında ilk sıfır olmayan örnek, n=20, ms)
Bütçe (masaüstü ref.): efekt ≤ 30, müzik ≤ 150.

| Aday | Tampon | Müzik OGG medyan / maks | Müzik Opus medyan / maks | Efekt medyan / maks |
|---|---|---|---|---|
| kira | varsayılan (512) | 7.10 / 11.57 | 6.06 / 10.29 | 6.09 / 10.16 |
| kira | 256 | 4.37 / 6.29 | 3.12 / 4.96 | 3.25 / 4.99 |
| rodio | varsayılan (2048!) | 27.47 / 39.77 | 27.41 / 39.71 | ölçülemedi (hata, aşağıda) |
| rodio | 256 | 3.85 / 6.20 | 3.26 / 5.14 | ölçülemedi |
| cpal+own | varsayılan (512) | 7.06 / 11.65 | 5.92 / 10.30 | **ölçülmedi** |
| cpal+own | 256 | ilk tur (Opus öncesi): 4.42 / 6.97 | **ölçülmedi** | **ölçülmedi** |
| miniaudio | varsayılan | ölçülmedi | tek deneme: 6.36 / 20.60 | ölçülmedi |

Gecikmeyi kütüphane değil aygıt tamponu belirliyor; dördü de bütçenin çok altında.
rodio efekt hatası: boş `Mixer` Player'dan düşüyor (rodio belgesinde yazılı). Düzeltme kodda
(`Zero` kaynağı eklendi) ama **yeniden ölçülmedi**.

## Bellek (12 sn akış, VmHWM KB) — ilk tur, Opus öncesi, hoparlörlü
| Aday | 30 sn dosya | 10 dk dosya |
|---|---|---|
| kira | 15000 | 14948 |
| rodio | 10340 | 10272 |
| cpal+own | 11628 | 11528 |

Üçünde bellek dosya boyutundan bağımsız (tamamen çözülse 10 dk = ~230 MB olurdu). miniaudio ve Opus: **ölçülmedi**.

## Lisans ve unsafe (Linux, `results/audit-linux.txt`)
| Aday | Crate | Kendi unsafe | Bağımlılık unsafe satırı | C kodu | Lisans dışı |
|---|---|---|---|---|---|
| kira | 52 | 0 | 6297 | libopus | yok |
| rodio | 53 | 0 | 5595 | libopus | yok |
| cpal+own | 33 | 0 | 4858 | libopus | yok |
| miniaudio | 28 | 28 (FFI sınırı) | 607 (+ üretilmiş bağlamalar) | miniaudio ~220 bin satır + libopus | yok |

## Ölçülmedi (sıradaki iş)
1. `tools/measure.sh kira rodio cpal ma` baştan (sessiz): gecikme tablosundaki boşluklar, bellek (Opus + miniaudio), senaryo.
2. Senaryo: CPU %, tık analizi (`d2_peak`), WAV kaydı — dört aday, OGG + Opus. **Hiç ölçülmedi.**
3. 10 dk kesinti testi: `ROWL_MUTE=1 ./target/release/<aday>-spike soak 600 gen/long_10min.opus` (dördü paralel).
4. İkili boyutu (stripped).
5. Platform derleme kanıtı: Windows, macOS, iOS, wasm (kira/cpal webaudio; miniaudio yalnız emscripten).
6. Android (Honor DNY-NX9, "üst-orta"): APK + `scripts/android.sh`; efekt/müzik gecikmesi, 10 dk kesinti, bellek, ekran kapat-aç sonrası sesin dönmesi. Redmi: ölçülmedi (bağlanamıyor).
7. Chaple'a dinletme komutu (tık kontrolü), sonra ADR 0005.

## Chaple için dinleme komutu (senaryo, 19 sn)
```bash
cd spikes/audio && cargo build --release && ROWL_BUF=256 ./target/release/kira-spike scenario
```
`kira` yerine `rodio`, `cpal`, `ma` yazılabilir. Dinlenecek yerler: 10–12. sn müzik geçişi, 5. ve 8,3. sn kısma, 17–19. sn kapanış.

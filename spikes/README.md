# Faz 0 denemeleri

Her klasör bir karar denemesidir (bkz. `docs/adr/0000-sablon.md`).
Kod atılabilir; üretim kodu değildir. Her klasör kendi Cargo çalışma alanıdır ve
`MEASURE.md` bırakır.

| Klasör | Karar |
|---|---|
| `ecs/` | K2 — ECS temeli |
| `bridge/` | K3 — editör–motor köprüsü |
| `render-text/` | K4 + K5 — çizim ve metin |
| `audio/` | K6 — ses |
| `script/` | K7 — betik dili: Luau ↔ Lua 5.4 (ADR 0007) |
| `editor-dock/` | K9 — pencere yerleştirme |
| `telemetry/` | K11 — telemetri (henüz yok) |
| `embed-view/` | K24 — sahne görünümünü editöre gömme (henüz yok) |
| `editor-ui/` | K41 — editör arayüz dili: Avalonia ↔ egui (ADR 0006) |
| `storybot/` | K37 — hikâye botu, koşul değerlendiricisi (K25), altın kareler (`embed-view/engine/examples/golden.rs`) |
| `runtime/` | K11 + K19 — telemetri katmanı (mmap halka, JSONL, SQLite sorguları) ve oyun döngüsü ölçümleri (ECS zamanlayıcı, kare temposu, sanal saat, boşta işlemci) |
| `package/` | K34 + K46 — imzalı paket v2 (ed25519 + blake3), saldırı ve rastgele bozma denemeleri, karıştırma maliyeti, Luau mod yalıtımı |
| `modapi/` | K33 — mod bildirimi, bağımlılık ve sıra çözücü, üstüne yazma raporu, kayıt uyumu |
| `markup/` | K35 — zengin metin: eski ayrıştırıcının Rust portu ve eşlik testi (eski kütüphaneye karşı), cosmic-text yerleşimi, ruby, değişken kaçışı |
| `history/` | K36 — editör geçmiş deposu: önce günlük + atomik yazma, içerik adresli nesneler + delta, kalıcı geri al, deneme dalı, saklama + GC, çökme testi (PC + Honor) |
| `wasm/` | K8 — WASM eklentisi: wasmtime ↔ wasmi (henüz yok) |
| `format/` | K1 / ADR 0001 — dosya biçimi: JSON · RON · TOML · ikili (henüz yok) |
| `editor-mobile/` | K12 — editörün Android'de çalışması (henüz yok) |

Durum bilgisi tek yerde tutulur: `docs/design/faz0-yol-haritasi.md` §5. `bridge/`, `render-text/`, `audio/` ve `editor-dock/` şu an kendi alt oturum dallarında; PR ile bu dala gelecek.

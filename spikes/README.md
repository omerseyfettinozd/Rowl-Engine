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
| `script/` | K7 — betik dili (henüz yok) |
| `editor-dock/` | K9 — pencere yerleştirme |
| `telemetry/` | K11 — telemetri (henüz yok) |
| `embed-view/` | K24 — sahne görünümünü editöre gömme (henüz yok) |
| `editor-ui/` | K41 — editör arayüz dili: Avalonia ↔ Rust arayüzü (henüz yok) |
| `editor-mobile/` | K12 — editörün Android'de çalışması (henüz yok) |

Durum bilgisi tek yerde tutulur: `docs/design/faz0-yol-haritasi.md` §5. `bridge/`, `render-text/`, `audio/` ve `editor-dock/` şu an kendi alt oturum dallarında; PR ile bu dala gelecek.

# ADR 0007 — Betik dili: Luau (kod üretimi kapalı)

- **Durum:** Kabul edildi (Chaple, 2026-11-30). Açık kanıt: iOS derlemesi Faz 4'te (Mac/bulut), bkz. "Kabulden önce"
- **Tarih:** 2026-11-30
- **Deneme:** `spikes/script/` (ham sayılar: `MEASURE.md`)
- **İlgili:** K7, K25, K34, K43

## Bağlam

Betik iki yerde kullanılır:
1. Hikâye koşulları (`when`): yalnız okuma, çok sık.
2. Yazar ve mod betikleri (`on_enter`, `on_line`, `on_exit`).

Modlar güvenilmeyen koddur. Eski C++ motor Lua 5.4 kullanıyor; korumalı alanı elle kurulu (`lua_sandbox.cpp`: kota ayırıcısı, komut kancası, desen sınırlayıcı, salt okunurluk onarımları). iOS çalışma anında kod üretimine (JIT) izin vermez.

## Adaylar

| Aday | Sürüm | Lisans | Eleme |
|---|---|---|---|
| **Luau** (`mlua`, `luau`) | Luau 748, mlua 0.12.3 | MIT | Geçti; web kanıtlandı, **iOS kanıtı eksik** |
| Lua 5.4 (`mlua`, `lua54`) | 5.4.9 | MIT | Geçti sayılmadı: iOS ve web kanıtı yok; 5 ms sert sınırı desen aramasında tutmuyor |
| Rhai (masa başı) | 1.27.0 | MIT/Apache-2.0 | `wasm32-unknown-unknown` ve iOS `cargo check` geçti |
| WASM eklentisi (masa başı, K8) | — | — | Ayrı katman |

## Deneme görevi ve eşikler

| Görev | Eşik |
|---|---|
| Dosya, işletim sistemi, ağ erişimi | Yok |
| Sonsuz döngü ve uzun C çağrısı | 5 ms sert sınırda kesilir |
| Bellek | Sınırda hata, süreç ayakta |
| Motor tabloları ve koşul değişkenleri | Salt okunur |
| Koşul | ≤ 0,1 ms (orta Android) |
| Geri çağrı | ≤ 1 ms tipik |
| Hedefler | Linux, Windows, macOS, Android, iOS, web oyuncu |

## Ölçümler (p99)

| Ölçüm | Luau | Lua 5.4 |
|---|---|---|
| Koşul, Linux / Honor büyük / küçük çekirdek | 0,91 / 1,51 / 8,15 µs | 1,52 / 2,46 / 11,7 µs |
| `on_enter`, aynı sıra | 4,1 / 8,8 / 41 µs | 2,9 / 4,6 / 22 µs |
| 1000 koşul derleme, ortanca | 10 / 20 / 80 ms | 4 / 7 / 32 ms |
| Korumalı alan denemeleri | Hepsi geçti (Linux, Honor, wine) | **2 desen saldırısı süreci asılı bırakıyor** |
| Korumalı alan emeği | Yerleşik `sandbox`, `set_readonly`, kesme | Vekil tablolar, kanca düzeltmesi, desen sınırlayıcı (yazılmadı) |
| Ek boyut, Android arm64 | 2,8 MB (libc++ dahil) | 0,5 MB |

Redmi ölçülmedi.

## K25: JIT olmadan

- Luau'nun yorumlayıcısı bütçeleri küçük çekirdekte bile en az 10 kat payla geçiyor.
- Codegen yalnız saf hesap döngülerinde 1,3–2× kazandırıyor; koşul ve geri çağrıda fark yok.
- Codegen Android'de (Honor) ilk betik hatasında **süreci düşürüyor** (yakalanamayan C++ istisnası).
- **Öneri: `luau-jit` özelliği hiçbir platformda açılmaz.** Böylece iOS, Android ve masaüstü aynı davranır ve yazılabilir-çalıştırılabilir bellek gerekmez.
- iOS derlemesi ve mağazaların indirilen betik/mod kuralları incelenmedi; K25'te açık kalır. WASM yorumlayıcısı K8'in işi.

## Puan tablosu

| Ölçüt (ağırlık) | Luau | Lua 5.4 | Gerekçe |
|---|---|---|---|
| Hız (×3) | 4 | 4 | Koşulda Luau, geri çağrı ve derlemede 5.4 önde; ikisi de bütçede |
| Mod / genişletme (×3) | 5 | 2 | Korumalı alan yerleşik ve denemelerde delinmedi; 5.4'te elle ve açık kaldı |
| Bellek güvenliği (×2) | 2 | 2 | İkisi de C/C++ çekirdek, aynı `mlua` `unsafe` yüzeyi |
| Olgunluk ve bakım (×2) | 5 | 5 | İkisi de olgun ve bakımlı (Luau'nun son sürümü 0.748) |
| Kullanım kolaylığı (×1) | 4 | 3 | İsteğe bağlı türler; luau-lsp 5/5 hatayı yakaladı ve tamamlama verdi |
| Derleme süresi ve boyut (×1) | 2 | 4 | 49 sn / 2–2,8 MB ↔ 17 sn / 0,5–0,6 MB |
| **Toplam / 60** | **47** | **39** | |

Rhai ve WASM puanlanmadı (ölçülmediler).

- **Rhai:** saf Rust, web ve iOS'ta C araç zinciri olmadan derleniyor, korumalı alan sınırları yerleşik. Ama dili Lua değil, isteğe bağlı statik türleri yok, modcu için hazır bilgi birikimi az; hızı ölçülmedi. Web ya da iOS yolu kapanırsa ilk yedek.
- **WASM:** modcunun derleyici kurması gerekir; satır içi koşul ve kısa yazar betiği için uygun değil. İleri eklenti katmanı olarak K8'de.
- **Saf Rust Luau portları** (`luau` 0.739 "luau-rs", `rustia` 0.2): web ve iOS sorununu kökten çözebilirler. İlki kendini "çok deneysel" diye tanımlıyor, ikisi de genç. Denenmedi; izlenir.

## Karar (öneri)

- **Luau**, `mlua = "=0.12.3"`, özellikler `luau` + `vendored`; **`luau-jit` yok**.
- Betik, motorun içinde kendi crate'inin arkasında durur. Motorun geri kalanı `mlua` türü görmez; böylece web için ikinci bir arka uç ya da başka bir VM takılabilir.

## K34: korumalı alan kuralları

- Her VM'de bellek sınırı (başlangıç 64 MiB; 1000 koşul ~3,5 MB kullandı, ölçümle düşürülebilir) ve her çağrıda 5 ms süre sınırı.
- Süre aşıldıysa betik hatayı yutsa bile çağrı başarısız sayılır.
- **Uygulama (2026-12-23):** 1000'den az kesme gören çağrı 50 ms'ye kadar sürebilir; süreyi betik değil, meşgul bilgisayar doldurmuştur. Her çağrı kendi boş ortamında koşar, aralarında hiçbir şey kalmaz. `math.random` kapalıdır: yüklenen oyun ve geri sarma başka sayı görürdü.
- `getfenv`, `setfenv`, `newproxy`, `collectgarbage`, `loadstring`, `require` silinir; modül yükleme motorun kendi API'sinden geçer.
- Yalnız **kaynak metin** yüklenir, bayt kodu kabul edilmez.
- Her mod kendi ortamında çalışır: denemede aynı VM'deki genel adlar betikler arasında görünür kaldı. Mod başına ortam mı ayrı VM mi, K33/K34'te karar.
- Motor API'si de sınırlı olmalı: kesme, Rust işlevinin içinde geçen süreyi durduramaz.
- Koşullar salt okunur ortamda derlenir; yazma girişimi hata verir.
- Koşullar sahne başına derlenip önbelleğe alınır (küçük çekirdekte 1000 koşul 80 ms).
- Süre aşımı, bellek hatası ve betik hatası telemetri olayı olur (K11). Denemeye telemetri kancası takılmadı; `guarded` tek giriş noktası olarak buna uygun.

## K43: görsel (blok) betik

- Bloklar **okunur Luau metni** üretir; ayrı bir çalışma motoru gerekmez, korumalı alan ve kota aynen geçerlidir.
- Koşul blokları yalnız ifade üretir ve salt okunur ortamda çalışır.
- Üretilen kodda sonsuz döngü de 5 ms'de kesilir.
- Değişken türleri (`variables.json`) hem blokların yuva türleri hem de üretilecek `.d.luau` tanımları olabilir. `luau-lsp` bu tanımlarla API hatalarını yakalıyor ve tamamlıyor; `luau-analyze` tek başına tanım dosyası alamıyor.

## Web (karar 9a)

Luau, wgpu ile **aynı `wasm32-unknown-unknown` ikilisinde** çalışıyor (wasi-sdk 34, wasm-bindgen; `spikes/script/web/`). Başsız Chrome'da korumalı alan denemeleri geçti, koşul p99 3,5 µs, wgpu (WebGL2) aynı sayfada çizdi; paket gzip'li 1,35 MB.

Bedeli: `__wasm_call_ctors` bir kez çağrılmalı (yoksa asılır), ortak ayırıcı, 8 işlevlik WASI karşılığı, saat soyutlaması, Wasm istisnalarını destekleyen tarayıcı. Derleme hattına wasi-sdk eklenir (K20).

**Yedek** (kullanılmadı): Luau ayrı wasm modülü olur ve oyuncuyla JavaScript üzerinden konuşur.

## Sonuçlar

- **İyi:** Eski motorun elle yazılmış savunmalarının çoğu gereksiz kalır; koşullar hızlı; her platformda aynı yorumlayıcı.
- **Kötü:** C++ çekirdeği (~74 bin satır) Rust güvenliği dışında; Android pakete `libc++_shared.so` girer; boyut ve derleme süresi Lua 5.4'ten büyük.
- **Kabul edilen / açık risk:** iOS derlemesi kanıtlanmadı. Web yolu mlua'da belgeli ama wasm-bindgen ile birlikte kullanımı belgede yok; bakımını biz üstleniriz. Firefox, Safari ve telefon tarayıcısı denenmedi.
- Eski Lua 5.4 betikleri Luau'da olduğu gibi çalışmayabilir (Luau'da `goto` ve ayrı tam sayı alt türü yok); dönüştürücü bunu denetlemeli. Denemede ölçülmedi.

## Kabulden önce

1. iOS: `aarch64-apple-ios` derlemesi (Apple SDK'lı bir makine gerekiyor).

Dikey dilimde kapanacak: winit + wgpu + betik aynı web oyuncusunda, Firefox ve telefon tarayıcısı.

## Yeniden bakma koşulu

- Web yolu bir mlua / wasi-sdk / wasm-bindgen yükseltmesinde ya da hedef tarayıcılardan birinde bozulursa (seçenekler: Luau'yu ayrı wasm modülü yapmak, saf Rust Luau portu, Rhai).
- iOS derlemesi başarısız olursa.
- Saf Rust bir Luau uygulaması kararlı sürüme ulaşırsa.
- `mlua` bakımı durursa ya da lisans değişirse.
- Orta ya da alt uç cihazda koşul / geri çağrı bütçesi aşılırsa.

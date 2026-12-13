# ADR 0010 — İleri eklenti: WASM (K8)

- **Durum:** Kabul (Chaple, 2026-12-12: ileri eklenti motoru wasmi; masaüstü wasmtime ileride isteğe bağlı aday)
- **Tarih:** 2026-12-12
- **Deneme:** `spikes/wasm/` (ham sayılar `spikes/wasm/results/`; özet `docs/design/olcumler-2026-12-11.md` §K8 WASM)
- **İlgili:** K8, K25, K33, K34; ADR 0007 (Luau)

## Bağlam

- WASM, ileri eklenti katmanıdır. Betik katmanı değildir.
- Luau, hikâye koşulları ve yazar/mod betikleri içindir (`when`, `on_enter`, `on_line`, `on_exit`; ADR 0007).
- WASM eklentisi için modcunun derleyici kurması gerekir. Satır içi koşul ve kısa yazar betiği için uygun değildir.
- **Karar 10:** Faz 0'da küçük deneme + ADR; asıl yapım Faz 5.
- Chaple, 2026-12-08: "küçük deneme şimdi, yapım sonra".
- Asıl yapım Faz 5'tedir. Buna rağmen mimari şimdiden uygun kurulur: eklenti, motora yalnız host çağrı sözleşmesiyle konuşur.
- iOS çalışma anında kod üretimine (JIT) izin vermez. Play de indirilen kodun JIT ile çalıştırılmasına izin vermez (K25).
- Cranelift Android'de teknik olarak çalışıyor. Yine de mobilde yorumlayıcı gerekir.

## Adaylar

| Aday | Sürüm | Lisans | Eleme |
|---|---|---|---|
| **wasmi** | 2.0.5 | MIT/Apache-2.0 | Geçti |
| wasmtime (Cranelift) | 51.0.1 | Apache-2.0 WITH LLVM-exception | **Elendi (mobilde):** K25 JIT yasağı nedeniyle mobilde kullanılamaz. **Masaüstünde ayrı rol:** yalnız masaüstü için sonraki isteğe bağlı ikinci motor adayı |
| wasmtime (Pulley) | 51.0.1 | Apache-2.0 WITH LLVM-exception | **Elendi:** wasmi'den 2,0–11,4 kat yavaş (PC mandel 756,9/66,6 ms), ~45 kat yavaş yükleniyor (derleme PC 50,09/1,11 ms; Honor 39,08/0,86 ms) |

### Platform ve telemetri (eleme)

| Aday | Platform (ölçüm/belge/hedef) | Telemetri kancası |
|---|---|---|
| wasmi | Linux ölçüldü (PC), Android ölçüldü (Honor); Windows: mingw ikilisi Wine altında koştu (2026-12-12, `spikes/wasm/results/windows-wine-ozet.txt`): doğruluk aynı, host çağrısı 32→36 ns, iş yükleri ×0,93–1,22, `mandel` ×1,77 (kayan nokta; gerçek Windows'ta doğrulanmalı); web: tarayıcıda (wasm içinde wasm) çalışıyor (2026-12-12, `spikes/wasm/web`, `results/web-ozet.txt`): PC Firefox yerelden 2,7–14 kat, emülatör Chrome 4–23 kat yavaş (en kötüsü `mandel`), derleme PC 2 ms / emülatör 40 ms; macOS, iOS doğrulanmadı | Açık: yakıt (fuel) ile kesme süresi, bellek sınırı hatası ve host çağrısı süresi ölçüldü (JSON alanları); ürün telemetri olayı Faz 5'te host çağrı sözleşmesine bağlanacak |
| wasmtime (Cranelift) | Linux ölçüldü (PC), Android teknik olarak ölçüldü ama mobilde elendi (K25 JIT); Windows, macOS Cargo hedefleri var, ölçülmedi; iOS doğrulanmadı (JIT kapalı) | Açık: yakıt+epoch kesmesi, bellek sınırı hatası ve host çağrısı süresi ölçüldü |
| wasmtime (Pulley) | wasmtime ile aynı crate/hedefler (Linux ve Android ölçüldü, elendi); Windows, macOS, iOS doğrulanmadı | Açık: yakıt+epoch kesmesi, bellek sınırı hatası ve host çağrısı süresi ölçüldü |

## Deneme görevi ve eşikler

| Görev | Koşul |
|---|---|
| Aynı WASM, üç motor | Aynı sonuç |
| Bellek sınırı | 16 MiB sınırı aşılınca temiz hata; ardından yeni örnek sorunsuz |
| Sonsuz döngü | Kesilir |
| Host çağrısı | Süresi ölçülür |
| Hedefler | Her platformda aynı davranış |

## Ölçümler

Değerler milisaniye cinsinden ortanca (yakıt sayacı kapalı).

| Cihaz | Motor | Derleme | fib(32) | sieve | mandel | Host çağrısı |
|---|---|---|---|---|---|---|
| PC | wasmtime Cranelift | 52,7 | 16,4 | 8,4 | 18,4 | 17 ns |
| PC | wasmtime Pulley | 50,1 | 245 | 154 | 757 | 227 ns |
| PC | wasmi 2 | 1,1 | 123 | 66 | 67 | 50 ns |
| Honor | wasmtime Cranelift | 34,8 | 14,9 | 7,4 | 14,7 | 10 ns |
| Honor | wasmtime Pulley | 39,1 | 265 | 122 | 529 | 143 ns |
| Honor | wasmi 2 | 0,9 | 83 | 31 | 57 | 34 ns |

- **Doğruluk:** Üç motorda sonuçlar aynı.
- **Bellek sınırı:** 16 MiB sınırı aşılınca temiz hata veriyor. Ardından yeni örnek sorunsuz çalışıyor.
- **Kesme (PC):** Sonsuz döngüyü kesme toplam süresi Cranelift'te 3,3 ms, wasmi'de 19,2 ms, Pulley'de 50,1 ms (epoch). **Kesme (Honor):** Cranelift'te 2,1 ms, wasmi'de 9,8 ms, Pulley'de 50,9 ms.
- **Yakıt:** Kesme denemesinde wasmi yakıtla kesildi. wasmtime yakıt ve epoch kullandı.
- **Cranelift Android'de:** Teknik olarak çalışıyor. Ancak Play, indirilen kodun JIT ile çalıştırılmasına izin vermiyor (K25). Bu yüzden mobilde yine yorumlayıcı gerekir.

## Puan tablosu

| Ölçüt (ağırlık) | wasmi | wasmtime (Cranelift) | wasmtime (Pulley) | Gerekçe |
|---|---|---|---|---|
| Hız (×3) | 3 | 5 | 1 | fib/sieve/mandel ortancalarında Cranelift wasmi'den 3,6–7,9 kat hızlı (PC fib 16,4/122,5 ms); Pulley wasmi'den 2,0–11,4 kat yavaş (PC mandel 756,9/66,6 ms; PC fib 245/123 ms) |
| Mod / genişletme (×3) | 5 | 2 | 2 | Aynı WASM konuğu üç motorda aynı sonuç verdi; wasmi her platformda tek motor (host çağrısı PC 50 ns, Honor 34 ns); Cranelift mobilde K25 nedeniyle elendi, Pulley'de hız avantajı ölçülmedi |
| Bellek güvenliği (×2) | 4 | 4 | 3 | 16 MiB sınırı üç motorda da temiz hata verdi, ardından yeni örnek sorunsuz çalıştı; kesme toplamı PC 19,2/3,3/50,1 ms, Honor 9,8/2,1/50,9 ms (wasmi/Cranelift/Pulley) |
| Olgunluk ve bakım (×2) | 4 | 5 | 3 | wasmi 2.0.5; wasmtime 51.0.1 (Cranelift ve Pulley aynı pakette, Pulley bu ADR'de ayrı yorumlayıcı yolu olarak puanlandı) |
| Kullanım kolaylığı (×1) | 4 | 3 | 2 | Aynı deneme konuğu çalıştırıldı; örnekleme PC 36,2/15,2/13,6 µs, Honor 8,2/23,4/26,3 µs; host çağrısı başına PC 50/17/227 ns, Honor 34/10/143 ns (wasmi/Cranelift/Pulley) |
| Derleme süresi ve ikili boyutu (×1) | 5 | 2 | 2 | Derleme ortancası PC/Honor: wasmi 1,11/0,86 ms; Cranelift 52,7/34,8 ms; Pulley 50,1/39,1 ms (PC'de 50,1–52,7 ms, Honor'da 34,8–39,1 ms). İkili boyutu ölçülmedi |
| **Toplam / 60** | **49** | **44** | **25** | Cranelift puanı mobilde elendiği için tek motor kararını değiştirmez; masaüstünde ayrı rol olarak kalır |

## Karar (öneri)

1. **İlk sürümde tek motor: wasmi.** Paketle gelen (gömülü) WASM her platformda aynı yorumlayıcıyla çalışır. İndirilen WASM ayrıdır: iOS'ta kapalıdır ve Apple'dan yazılı onay gelene kadar kapalı kalır (K25); Android'de indirilen kod ancak JIT olmadan, yorumlayıcıyla çalıştırılır.
2. **wasmtime (Cranelift) yalnız masaüstü için sonra, isteğe bağlı.** JIT yasağı kalktığı platformda gerekirse eklenir.
3. **Pulley yok.** Hız ve yükleme ölçümlerinde elendi.
4. Denemede wasmi 2.0.5 ve wasmtime 51.0.1 kullanıldı. Ürün sürümleri Faz 5'te `Cargo.lock` ile sabitlenir.
5. **Katman sınırı:** Luau betik katmanıdır; koşul ve kısa yazar/mod betiği çalıştırır. WASM ileri eklenti katmanıdır; derleyici gerektiren işler içindir.
6. WASM eklentisinin bildirimi aynı mod bildirimini kullanır. `kind: "plugin"` eklenir (Faz 5, K33).
7. Asıl yapım Faz 5'tedir. Şimdiden host çağrı sözleşmesi kurulur; eklenti motorun içini görmez.

## Sonuçlar

- **İyi:** wasmi hızla yükleniyor. Bellek sınırı ve kesme üç motorda da çalışıyor. Üç motorda sonuçlar aynı.
- **Kötü:** Cranelift, wasmi'den 3,6–7,9 kat hızlı. wasmi'de kesme PC'de 19,2 ms, Honor'da 9,8 ms sürüyor.
- **Risk:** Mobilde JIT yasağı (K25) sürerse Cranelift yolu kullanılamaz. Yorumlayıcıda kalınır.
- **Risk:** iOS, Windows ve macOS ölçülmedi. "Her platformda tek motor" önerisi bu ölçüsüzlüğe rağmen yazıldı; kanıt sayılmaz.

## Ölçülmedi

- iOS ölçülmedi; belge/Cargo hedefi durumu yukarıdaki platform tablosundadır.
- Windows yalnız Wine altında ölçüldü (yukarıdaki tablo); gerçek Windows ölçülmedi.
- macOS ölçülmedi; belge/Cargo hedefi durumu yukarıdaki platform tablosundadır.
- Bu ADR için yeni ölçüm yok. Sayılar 2026-12-11 turundandır (`spikes/wasm/results/`).

## Yeniden bakma koşulu

- iOS ölçümü wasmi'yı kabul edilemez bulursa.
- Masaüstü hız farkı, Cranelift'in isteğe bağlı yolunu ilk sürüme çekerse.
- wasmi'de kıran sürüm, bakım durması ya da lisans değişikliği olursa.
- Play ya da App Store kuralları, indirilen WASM eklentisini açıkça kapatırsa.

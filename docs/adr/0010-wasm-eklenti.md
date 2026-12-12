# ADR 0010 — İleri eklenti: WASM (K8)

- **Durum:** Önerildi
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
| wasmtime (Cranelift) | 51.0.1 | Apache-2.0 WITH LLVM-exception | Koşullu geçti: yalnız masaüstü, sonra isteğe bağlı |
| wasmtime (Pulley) | 51.0.1 | Apache-2.0 WITH LLVM-exception | **Elendi:** wasmi'den 2–11 kat yavaş, 50 kat yavaş yükleniyor |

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
| Honor | wasmi 2 | 0,9 | 84 | 31 | 57 | 34 ns |

- **Doğruluk:** Üç motorda sonuçlar aynı.
- **Bellek sınırı:** 16 MiB sınırı aşılınca temiz hata veriyor. Ardından yeni örnek sorunsuz çalışıyor.
- **Kesme:** Sonsuz döngüyü kesme süresi Cranelift'te 3,3 ms, wasmi'de 19 ms, Pulley'de 50 ms (epoch).
- **Yakıt:** Kesme denemesinde wasmi yakıtla kesildi. wasmtime yakıt ve epoch kullandı.
- **Cranelift Android'de:** Teknik olarak çalışıyor. Ancak Play, indirilen kodun JIT ile çalıştırılmasına izin vermiyor (K25). Bu yüzden mobilde yine yorumlayıcı gerekir.

## Puan tablosu

Sayısal puan (1–5) verilmedi. Karar, eleme ölçütleri ile hız, yükleme ve kesme ölçümlerine dayandırıldı.

| Ölçüt | Sonuç |
|---|---|
| Hız | Cranelift en hızlı; wasmi'den 4–8 kat hızlı |
| Yükleme | wasmi açık ara hızlı; Cranelift ve Pulley 50 ms dolayında |
| Kesme | Cranelift 3,3 ms; wasmi 19 ms; Pulley 50 ms (epoch) |
| Mobil JIT | Cranelift yasaklı; yorumlayıcı gerekir (K25) |

## Karar (öneri)

1. **İlk sürümde tek motor: wasmi.** Her platformda aynı motor kullanılır. iOS dahil aynı davranış hedeflenir.
2. **wasmtime (Cranelift) yalnız masaüstü için sonra, isteğe bağlı.** JIT yasağı kalktığı platformda gerekirse eklenir.
3. **Pulley yok.** Hız ve yükleme ölçümlerinde elendi.
4. Denemede wasmi 2.0.5 ve wasmtime 51.0.1 kullanıldı. Ürün sürümleri Faz 5'te `Cargo.lock` ile sabitlenir.
5. **Katman sınırı:** Luau betik katmanıdır; koşul ve kısa yazar/mod betiği çalıştırır. WASM ileri eklenti katmanıdır; derleyici gerektiren işler içindir.
6. WASM eklentisinin bildirimi aynı mod bildirimini kullanır. `kind: "plugin"` eklenir (Faz 5, K33).
7. Asıl yapım Faz 5'tedir. Şimdiden host çağrı sözleşmesi kurulur; eklenti motorun içini görmez.

## Sonuçlar

- **İyi:** wasmi hızla yükleniyor. Bellek sınırı ve kesme üç motorda da çalışıyor. Üç motorda sonuçlar aynı.
- **Kötü:** Cranelift, wasmi'den 4–8 kat hızlı. wasmi'de kesme 19 ms sürüyor.
- **Risk:** Mobilde JIT yasağı (K25) sürerse Cranelift yolu kullanılamaz. Yorumlayıcıda kalınır.
- **Risk:** iOS, Windows ve macOS ölçülmedi. "Her platformda tek motor" önerisi bu ölçüsüzlüğe rağmen yazıldı; kanıt sayılmaz.

## Ölçülmedi

- iOS ölçülmedi.
- Windows ölçülmedi.
- macOS ölçülmedi.
- Bu ADR için yeni ölçüm yok. Sayılar 2026-12-11 turundandır (`spikes/wasm/results/`).

## Yeniden bakma koşulu

- iOS ölçümü wasmi'yı kabul edilemez bulursa.
- Masaüstü hız farkı, Cranelift'in isteğe bağlı yolunu ilk sürüme çekerse.
- wasmi'de kıran sürüm, bakım durması ya da lisans değişikliği olursa.
- Play ya da App Store kuralları, indirilen WASM eklentisini açıkça kapatırsa.

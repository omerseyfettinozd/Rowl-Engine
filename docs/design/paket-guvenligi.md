# K34 + K46: Paket ve korumalı alan güvenliği, varlık koruma

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Deneme:** `spikes/package/`. Ham sayılar `spikes/package/MEASURE.md`.
- **İlgili:**
  - K1 (veri modeli §10 paket),
  - K7 / ADR 0007 (Luau korumalı alan kuralları),
  - K25 (iOS: indirilen içerik yalnız veri),
  - K33 (mod API), K48 (mağaza işletmesi),
  - eski motor `docs/PACKAGE_THREAT_MODEL.md`.

## 1. Sorun
- Eski `.rowlpkg` biçimi (zstd + SHA-256) yalnız **kazara bozulmayı** yakalıyor. Belgesi bunu açıkça "mimari tavan" diye yazıyor.
- Kötü niyetli biri veriyi ve özeti birlikte yeniden yazarsa paket yine geçiyor.
- Modlar güvenilmeyen kod çalıştırıyor. Bir modun öbürünü ya da oyunu bozmaması gerekir.

## 2. Paket biçimi v2 (öneri)
- **Yapı:** başlık + kayıt verisi + JSON dizin + imza sonu.
- **Ne imzalanır:** İmza `"rowl-pkg-v2" + başlık + blake3(dizin)` üzerinden ed25519 ile atılır.
- **Kayıt özetleri:** Dizinde her kaydın saklanan baytlarının blake3 özeti bulunur. Tek imza bütün dosyayı kapsar.
- **Ne zaman denetlenir:**
  - Açılışta yalnız imza ve dizin denetlenir: 130 MB pakette 0,7 ms.
  - Her kayıt okunurken kendi özeti denetlenir. Sahne yüklemesi 4 MB için 1,75 ms; salt kopya 0,2 ms.
  - Paketin tamamı yalnız kurulumda ya da "paketi doğrula" düğmesinde denetlenir (55 ms).
- **Neden blake3:** SHA-256'dan 3,3 kat hızlı (2489 / 751 MB/sn). Eski SHA-256 alanı taşınmaz.
- **Okuyucu sınırları** (dosya içeriğine güvenmeden önce denetlenir):
  - **yol kuralları:** göreli olmalı, `/` ile ayrılmalı. Şunlar yasak:
    - `..`, `.` ve boş bölüm,
    - `\`, `:`, NUL ve denetim karakterleri;
  - büyük/küçük harf duyarsız tek ad,
  - kayıtlar üst üste binemez,
  - sıkıştırma oranı ≤ 200, kayıt ≤ 4 GiB,
  - açılan boyut tam beyan edilen boyut olmalı.
- **Kanıt:**
  - 28 saldırı denemesinin 28'i reddedildi.
  - 50 000 rastgele bozmada imzalı paket hiçbirini kabul etmedi, 0 çökme.
- Oran sınırı (200), tekrarlı büyük veri dosyalarında yanlış alarm verebilir. Gerçek projelerle ayarlanır.

## 3. Anahtarlar ve güven (öneri)
| Kim | Anahtar | Nerede | Kural |
|---|---|---|---|
| Oyun yazarı | Editör ilk dışa aktarmada üretir (ed25519) | İşletim sisteminin güvenli deposu (Keychain / Windows Credential Manager / Secret Service; Android'de Keystore ile sarılmış) | Oyun ikilisine yazarın **açık** anahtarı gömülür. Oyuncu sürümü yalnız o anahtarla imzalı paketleri açar: ana paket, güncelleme, ek içerik |
| Mod yazarı | Kendi anahtarı | Aynı | Oyuncu ilk kurulumda modun anahtar kimliğini görür ve onaylar. Sonraki güncellemeler aynı anahtarla gelmek zorunda |
| Rowl mağazası (K48, ileride) | Mağaza anahtarı | Sunucu | Denetlenen modlara ikinci imza atar ("mağaza onaylı") |
| Geliştirme | — | — | Editör ve geliştirme sürümü imzasız paketi açar, uyarı gösterir |

- **Anahtar kaybolursa:** Oyunun yeni sürümü yeni açık anahtarla mağazadan yayımlanır. Mağaza güncellemesi ikiliyi değiştirdiği için oyun kilitlenmez.
- Editör ilk dışa aktarmada yedek almayı önerir.
- **İmzasız mod (öneri):** Masaüstü ve Android'de yalnız "geliştirici kipi" ayarı açıkken yüklenir. iOS'ta betikli mod hiç yoktur (K25).

## 4. Betik korumalı alanı (ADR 0007 kurallarına ekler)
1. **Her mod kendi Luau VM'inde çalışır.**
   - Ortak VM'de bellek kotası ortaktı: bir mod kotayı doldurunca öbürü bellek alamadı. Ayrı VM'de etkilenmedi.
   - Sonsuz döngüye giren mod öbürünü durdurmadı.
   - Maliyet: VM başına ~430 KB ve 0,3 ms kurulum. 20 mod ≈ 9 MB.
   - Oyunun kendi betikleri (yazarın) tek VM'de çalışır.
2. **Motor modlar arasında değişebilir tablo paylaşmaz.** Olay verisi dondurulur (`set_readonly`) ya da kopyalanır. Denemede paylaşılan tabloyu bir mod değiştirdi, öbürü gördü.
3. **Motor modlar arasında işlev taşımaz.** Bir modun işlevi başka moda ulaşırsa sahibinin ortamında çalışır; yetkisi de onunla gider.
4. **İzinler yetenek tablosuyla verilir.** Mod bildirimi (K33) izin ister, motor yalnız izin verilen API'yi ortama koyar. İzinsiz mod o API'yi hiç görmez.
   - `files`: yalnız modun kendi klasörü. Yol denetimi Rust'ta yapılır, paket yol kurallarıyla aynıdır.
   - **Ağ:** ilk sürümde modlara yok. İleride motorun aracılığıyla, alan adı listesi ve oyuncu onayıyla verilir.
   - **Yerel kütüphane** (`.so` / `.dll`): hiçbir zaman yok.
5. **Kotalar:**
   - bellek: VM başına (varsayılan 16 MiB, ADR 0007'deki 64 MiB oyunun kendi VM'i için),
   - süre: çağrı başına 5 ms.
   - Aşımlar telemetri olayı olur (K11).
6. Bu deneme ADR 0007 kurallarını yeniden kontrol etti: kütüphaneler salt okunur, `getfenv` vb. silinmiş, yalnız kaynak metin yükleniyor.

## 5. K46: Varlıkları koruma (öneri)
- **Gerçekçi hedef:** Sıradan çıkarmayı zorlaştırmak; ZIP açıcıyla ya da dosya gezgininde resmi görememek. Kararlı biri oyun ikilisinden anahtarı bulabilir. Bu her motorda böyledir; belgede ve editörde açıkça yazılır.
- **Yöntem:**
  - İsteğe bağlı **karıştırma**: her kayıt sıkıştırmadan sonra chacha20 ile şifrelenir.
  - Anahtar, oyun ikilisine gömülü bir gizden türetilir. Kayıt başına nonce yoldan türetilir.
  - Özet ve imza şifreli baytları kapsar.
- **Maliyet** (PC, 1,7 GHz sınırlı):
  - 4 MB sahne 1,75 ms → 5,96 ms,
  - paketin tamamı 67 → 202 ms.
  - AES-256-GCM bu makinede daha yavaş çıktı (606 / 969 MB/sn).
- **Varsayılan kapalı.** Yazar dışa aktarma ekranında açar. Açıkken pakete yazarın lisans notu (`LICENSE`) da eklenir; oyun "hakkında" ekranında gösterilir.
- Mod paketlerinde karıştırma yoktur. Modun içeriği açık olmalıdır; denetim ve topluluk için.

## 6. Açık noktalar
- ~~Honor ölçümü~~ **yapıldı (2026-12-06):** 28/28 saldırı reddi, 50 000 bozmada 0 kabul / 0 çökme, yalıtım 18/18. Sahne yükleme karıştırmasız 5,5 ms / karıştırmalı 13,3 ms; AES-GCM telefonda 99 MB/sn, chacha20 490 MB/sn. Ayrıntı `spikes/package/MEASURE.md` §Honor.
- Android Keystore ed25519 anahtarını doğrudan tutmuyor (sürüme bağlı). Sarma yöntemi Faz 1'de denenecek.
- Sıkıştırma oranı sınırı gerçek projelerle ayarlanacak.
- Mağaza ikinci imzası, iptal listesi: K48 ile.
- Bayt kodu yerine kaynak metin kuralı (ADR 0007) karıştırmalı pakette de geçerli. Betikler pakette karıştırılsa bile VM'e kaynak olarak girer.

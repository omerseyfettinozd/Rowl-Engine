# Gelir modeli: ödeme, üyelik ve komisyon (K21 ayrıntısı)

- **Durum:** Araştırma + öneri (2026-12-12). **Chaple (2026-12-12): Premium ilk çıkışta değil, çıkıştan sonra; şimdi yalnız temel (K58).** Karar değil; ilkeler Chaple'ın 2026-12-09 kararıdır (`faz0-yol-haritasi.md` §12).
- **Bağlı:** K21 iş modeli, K38 platform hizmetleri, K48 mağaza, K49 sunucu, K53 reklam, K58 çevrim içi mimari (önerildi).
- **Uyarı:** Komisyon, fiyat ve vergi oranları sık değişir. Kaynakların çoğu ikincil; her rakam karar öncesi resmî sayfadan ve mali müşavirle doğrulanır. Doğrulanmamışlar "doğrulanacak" diye işaretli.

## 1. İlke (Chaple'ın sözleriyle)
- Hiç para vermeden oyun yapılır ve her yere çıkarılır.
- Para yalnız iki durumda alınır:
  1. Kullanıcı **desteklemek isterse** (gönüllü).
  2. Kullanıcı **bize gider çıkaran çevrim içi hizmetleri** kullanırsa (üyelik ya da komisyon).
- Yazarın oyun gelirinden pay **alınmaz**.

Ölçüt: "Bu özellik bize her ay para kaybettiriyor mu?" Evet ise ücretli olabilir. Hayır ise ücretsizdir.

## 2. Her zaman ücretsiz olanlar (söz)
| Alan | Ne |
|---|---|
| Motor ve editör | Tüm özellikler; PC, tablet, telefon |
| Çıktı | Her platforma dışa aktarma (Windows, macOS, Linux, Android, iOS, web), imzalama araçları |
| Yerel işler | Kayıt, sürüm geçmişi, git "Gönder / Al", modlar, betik, telemetrinin yerelde okunması |
| Para kazanma temeli | Yazarın kendi reklam hesabını ve mağaza satın almasını bağlaması (K53 temeli) |
| Az bulut | Küçük bir ücretsiz bulut alanı ve web'de birkaç oyun yayını (çıkıştan sonra, ilk Premium adımıyla birlikte; kota ile) |
| Kendi sunucusu | İsteyen kendi sunucusunu kurabilir; veri standart biçimde, dışa aktarılabilir |

Mac'siz iPhone derlemesi dışında (Apple Mac şart koşuyor) hiçbir şey ücrete bağlı değildir. Mac'i olan, iOS'a ücretsiz çıkar.

## 3. Gelir kalemleri
### A. Gönüllü destek (gideri yok, işlev kilidi yok)
| Yol | Nasıl | Karşılığı (işlev değil) |
|---|---|---|
| **Steam Destekçi Paketi** | Ücretsiz editöre ücretli DLC. Krita modeli: Steam satışları Krita'nın ana gelir kaynağı olarak anlatılıyor | Teşekkür ekranında ad, rozet, özel editör teması/simgesi |
| Sitede tek seferlik destek | Aracı satıcı (bkz. §4) | Aynı |
| Aylık destek | Site aboneliği ya da Ko-fi tarzı sayfa | Destekçi rozeti, geliştirme günlüğü, deneme kanalı (K39) |
| Mobil mağazada destek | Uygulama içi "destek ol" satın alması | Aynı |

Beklenti gerçekçi tutulmalı: Krita'nın düzenli bağışı ayda yaklaşık 2.300 € (235 kişi, 2025). Büyük kitle olmadan destek tek başına geçindirmez; yine de en az sürtünmeli gelirdir.

### B. Premium üyelik (bize gider çıkaran bulut hizmetleri)
| Hizmet | Bize maliyeti | Ücretsiz kota (öneri) | Premium |
|---|---|---|---|
| Bulut proje deposu + cihazlar arası eşitleme | Depolama + trafik | Az (ör. 1–2 GB) | Çok |
| Bulut kayıt (platformdan bağımsız) | Depolama | Yok (platform bulutları ücretsiz yol) | Var |
| Web'de oyun yayınlama (rowl sitesinde) | Trafik | 1–3 oyun, küçük boyut | Daha çok ve büyük |
| Canlı ortak çalışma | Sürekli açık sunucu | Yok | Var |
| Analitik + çökme paneli | Veritabanı + işlem | Temel sayılar | Tam panel |
| Hazır reklam yönetimi (çok ağ, gelir paneli) | Sunucu + bakım | Temel (tek ağ, elle) | Var |
| Mobil yapay zekâ köprüsü (K45) | Model ücreti | Yok | Kotalı |
| Mac'siz iOS derleme | macOS makine dakikası | Yok | Ayda birkaç derleme |

**Kademe önerisi (fiyatlar Chaple'ın kararı, emsal için):**
| Kademe | Emsal (GDevelop) | Rowl önerisi |
|---|---|---|
| Ücretsiz | 3 bulut projesi | Az bulut + birkaç web yayını |
| Plus | Silver ~5 $/ay | ~4–5 $/ay: daha çok bulut, web yayını, bulut kayıt |
| Pro | Gold ~10–11 $/ay | ~9–12 $/ay: ortak çalışma, tam analitik, iOS derleme kotası |
| Ekip (sonra) | Pro/İş planları | Koltuk başına |

GDevelop fiyatları ikincil kaynaklardan; 12 Ocak 2026'da %20 zam yapıldığı kendi forumunda duyurulmuş. Türkiye ve düşük gelirli ülkeler için bölgesel fiyat şart.

**Kural:** Abonelik bitince proje kilitlenmez; buluttaki her şey indirilebilir kalır (karar 2026-12-09).

### C. Kullandıkça öde (kredi)
Ara sıra kullanan için abonelik yerine kredi paketi:
- **iOS bulut derlemesi:** GitHub macOS makinesi dakikası ~0,062 $ (Enterprise belgesi). 30 dakikalık derleme ~1,9 $ maliyet. Kredi fiyatı maliyet + pay.
- **Yapay zekâ kotası** aynı mantıkla.

### D. Komisyon
| Yer | Emsal | Öneri |
|---|---|---|
| **Varlık mağazası** (görsel, ses, şablon, eklenti) | Fab üreticiye %88, Unity %70, itch.io satıcı seçer (önerilen %10) | Üreticiye %85–88, Rowl'a %12–15. Ücretsiz paketlerden pay yok |
| Ücretli modlar (Faz 5 sonrası) | — | Mağazayla aynı oran |
| Yazarın oyun satışı ya da reklamı | Unreal %5 (1 M$ üstü) | **Pay yok** (ilke) |

Mağaza kitle birikince açılır (K48). Önce ücretsiz paylaşım.

### E. Kendi ek paketlerimiz
Hazır görsel, ses, şablon paketleri (G5). Tek seferlik satış; ücretsiz örnek paket her zaman editörle gelir.

### F. Sonraya: kurumsal ve eğitim
Okul/kurum lisansı, öncelikli destek, özel geliştirme, konsol aktarımı (G10). Talep gelince.

## 4. Parayı nasıl toplarız (Türkiye'den)
| Kanal | Ne satılır | Kesinti | Durum |
|---|---|---|---|
| **Steam** | Destekçi Paketi (DLC), içerik paketleri | %30 (yüksek satışta %25/%20) | Ödeme USD, SWIFT ile Türk bankasına. W-8BEN ile ABD stopajı düşer (oran doğrulanacak) |
| **Apple App Store** | Uygulama içi destek, Premium aboneliği | Küçük İşletme Programı %15; abonelikte 2. yıldan sonra %15 | ABD'de dış ödeme bağlantısı şu an komisyonsuz (dava sürüyor); AB'de ayrı kurallar; Türkiye'de uygulama içi ödeme zorunlu |
| **Google Play** | Aynı | Aboneliklerde %15 (bazı bölgelerde %10 + ödeme ücreti) | Kaynaklar çelişkili; doğrulanacak |
| **Web sitesi** | Premium, destek, kredi, mağaza | Aracı satıcıya göre (aşağıda) | Aracı satıcı (Merchant of Record) şart |

**Web için aracı satıcı (vergiyi, KDV'yi, faturayı alıcı ülkede onlar üstlenir):**
| Aracı | Türkiye'den satıcı | Kesinti | Not |
|---|---|---|---|
| **Paddle** | Kabul ediliyor (ikincil kaynak) | %5 + 0,50 $; SWIFT ödemesi 15 $ | Ödeme USD/EUR/GBP, ayda bir. **İlk aday** |
| **Polar** | Kendi belgesinde Türkiye ödeme listesinde | Ödemede +%0,25 + 0,25 $, kur farkı ≤%1, aylık 2 $ (işlem ücreti doğrulanacak) | Yazılım/geliştirici odaklı. **İkinci aday** |
| Lemon Squeezy | **Kullanılamaz** | — | 16 Kasım 2026'da yeni mağaza alımı durdu, 31 Mart 2027'de kapanıyor |
| Stripe (doğrudan) | **Desteklemiyor** | — | Türkiye iş konumu listesinde yok |
| iyzico | Yurt içi TL için | ~%2,99 + 0,25 TL'den başlıyor | Yurt dışı kart onayı belirsiz; yalnız TL satışı için yedek |

**Tek hesap, çok kanal:** Hangi kanaldan alınırsa alınsın satın alma **Rowl Hesabı**na yazılır (yetki tablosu). Kullanıcı Steam'den destekçi olup telefonda da rozetini görür.
- Steam istemcisi içindeki satın alma Steam Cüzdanı ile olmak zorunda; Steam sürümünde dış siteye satış bağlantısı verilmez. Sitede alınmış üyeliği tanımak genel uygulama (Valve'in resmî metni bulunamadı, doğrulanacak).
- iOS'ta da aynı: uygulama içinde Apple ödemesi; dışarıda alınmış üyeliği tanımak kurallarla sınırlı (doğrulanacak).

## 5. Şirket ve vergi (mali müşavirle doğrulanır)
- **Şahıs şirketi** en basit başlangıç.
- **Genç girişimci istisnası:** 2026'da yılda 400.000 TL'ye kadar kazanç gelir vergisinden istisna, 3 yıl (şartlar var).
- **Hizmet ihracı kazanç indirimi:** Yurt dışına satılan yazılım hizmetinde kazancın %80'i indirilir; bir kaynak 30 Nisan 2026 tarihli 11257 sayılı Cumhurbaşkanı Kararı ile %100'e çıktığını söylüyor (çelişkili). Döviz zamanında yurda getirilmeli.
- İki istisna birlikte uygulanabiliyor (kaynaklara göre).
- **Steam:** W-8BEN (şahıs) ya da W-8BEN-E (şirket); yoksa %30 stopaj.
- **KVKK/GDPR:** Hesap ve bulut verisi için aydınlatma metni, veri işleyen sözleşmesi (K11, K54).
- **Ne zaman şirket:** İlk ücretli satıştan önce. Genç girişimci süresi şirketin açılmasıyla başladığı için gereksiz erken açılmamalı.

## 6. Maliyet ve başabaş (kaba)
- **Sunucu:** Hetzner 2026'da iki kez zam yaptı (Nisan +%30–43, Haziran yeni siparişlerde daha fazla). Küçük sunucu ~5–6 €/ay; nesne deposu 6,49 €/ay + GB başı ücret.
- **Başlangıç tahmini:** 2–3 küçük sunucu + depo + yedek + alan adı + e-posta ≈ **30–60 €/ay**.
- **Başabaş:** ~5 $'lık Plus üyelikten aracı/mağaza kesintisi sonrası ~4 $ kalırsa **~10–15 abone** sunucuyu öder. iOS derlemesi ve yapay zekâ kullanıma göre değiştiği için krediyle satılmalı, sabit üyeliğe sınırsız konmamalı.
- **Risk:** Ücretsiz kota kötüye kullanılırsa maliyet kaçar. Önlem: kota, oran sınırı, hesap doğrulama.

## 7. Ne zaman yapılır
| Faz | Para tarafında iş |
|---|---|
| **0 (şimdi)** | Bu belge + K58 temel kancalar (`cevrimici-temel.md`) |
| **1** | Dosyalar eşitlemeye hazır: `save_id`, `device_id`, `profile_id` (K58); hesap bağı sunucuda, dosyada yok |
| **3** | Editörde boş hesap/yetki arayüzleri (K58) (yerelde her şey açık) |
| **4** | Yalnız boş kancaların yerinde olduğunun kontrolü; para işi yok |
| **İlk çıkış** | **Çevrim içi ve ücretli hiçbir şey yok** (Chaple, 2026-12-12) |
| **Çıkıştan sonra (1. adım)** | Steam Destekçi Paketi, mobil destek, şirket + aracı satıcı hesabı, destek ol ekranı |
| **Çıkıştan sonra (2. adım)** | İlk Premium hizmeti (öneri: bulut proje + web yayını) + iOS derleme kredisi |
| **Daha sonra** | Ortak çalışma, analitik paneli, reklam yönetimi, varlık mağazası (kitle birikince), ekip kademesi |

## 8. Kaçınılacaklar (dersler)
- Sonradan kural değiştirmek, yükleme başına ücret (Unity 2023).
- Oyunlara zorunlu reklam ya da "Rowl ile yapıldı" ekranını parayla kaldırtmak.
- Ücretli kademeye işlev kilitlemek (yerelde çalışan her şey ücretsiz).
- Abonelik bitince projeyi kilitlemek.
- Tek ödeme sağlayıcısına bağımlı kalmak (Lemon Squeezy dersi): yetki tablosu bizde, sağlayıcı değiştirilebilir.

## 9. Chaple kararı gerekenler
**Ertelendi (Chaple, 2026-12-12):** aşağıdaki 6 soru ilk çıkıştan sonra kararlaştırılır; o zamana kadar motorda yalnız K58 kancaları.

1. Kademe sayısı ve fiyatlar (Plus/Pro), Türkiye fiyatı.
2. Destekçi Paketi fiyatı ve karşılıkları (rozet, tema, ad).
3. İlk Premium hizmeti hangisi?
4. Varlık mağazası komisyon oranı (%12 mi %15 mi?).
5. Web aracı satıcısı: Paddle mı Polar mı (ikisine de başvuru gerekir)?
6. Şirket ne zaman kurulur (mali müşavir görüşmesi).

## Kaynaklar
- GDevelop: [fiyatlar](https://gdevelop.io/pricing/individual), [zam duyurusu](https://forum.gdevelop.io/t/price-increase-gdevelop-updates/73954), [çevrim içi hizmet üyelikleri](https://gdevelop.io/blog/new-premium-subscriptions-online-services)
- Krita: [fon](https://fund.krita.org/), [mağaza gelirleri](https://krita.org/en/posts/2021/bumping-the-store-prices-for-krita-5-0/)
- Paddle: [ödeme ve ülkeler](https://founderpayouts.com/provider/paddle/), [Paddle vs Lemon Squeezy Türkiye](https://ahmetcanal.com/en/yazilar/paddle-vs-lemon-squeezy-turkiye), [Türkiye'den SaaS ödemesi](https://ceaksan.com/en/saas-payment-infrastructure-turkey)
- Polar: [desteklenen ülkeler](https://polar.sh/docs/merchant-of-record/supported-countries), [ödeme ücretleri](https://polar.sh/docs/features/finance/payouts.md)
- Lemon Squeezy: [kapanış](https://docs.lemonsqueezy.com/migration)
- iyzico: [ücret](https://support.wix.com/tr/article/connecting-iyzico-as-a-payment-method)
- Apple: [Küçük İşletme Programı](https://developer.apple.com/app-store/small-business-program/), [dış bağlantı kuralları](https://newly.app/how-to/app-store-external-purchase-link)
- Google Play: [ücretler 2026](https://pricepush.app/blog/google-play-subscription-fees-2026-real-math)
- Steam: [mikro işlemler](https://partner.steamgames.com/doc/features/microtransactions), [vergi SSS](https://partner.steamgames.com/doc/finance/taxfaq), [Steam dışı satış](https://www.tebex.io/resources/selling-direct-to-players-while-staying-compliant-to-steam)
- Mağaza oranları: [Fab](https://dev.epicgames.com/documentation/en-us/fab/fab-documentation), [Unity/Fab karşılaştırma](https://tech-insider.org/unity-asset-store-vs-fab-vs-cgtrader-2026/)
- Vergi: [genç girişimci 2026](https://www.muhasebetr.com/yazarlarimiz/evrenozmen/0301/), [hizmet ihracı indirimi](https://vergimerkezi.com.tr/yazilim-hizmet-ihraci-istisnasi-2026-yuzde-80-kazanc-indirimi-sartlari/), [%100 iddiası](https://www.aliozansahin.com/yazilim-hizmeti-ihracati-istisnasi-2026/), [Steam vergi rehberi](https://evrenozmen.com.tr/bagimsiz-oyun-gelistiricileri-vergi)
- Sunucu: [Hetzner fiyat ayarı](https://docs.hetzner.com/general/infrastructure-and-availability/price-adjustment/), [GitHub Actions fiyatı](https://docs.github.com/en/billing/reference/actions-runner-pricing)

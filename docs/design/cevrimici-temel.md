# K58 — Çevrim içi hizmetlerin temeli (yalnız kancalar)

- **Durum:** Önerildi (2026-12-12).
- **Chaple kararı (2026-12-12):** Premium ve çevrim içi hizmetler **ilk çıkışta yok**, çıkıştan bir süre sonra gelir. İlk çıkışı geciktirmemek için şimdi yalnız temel atılır: sonradan eklemek pahalı olacak yerler bugünden doğru kurulur.
- **Bağlı:** K1 veri modeli, K11 telemetri, K21 iş modeli, K29 iş birliği, K32 motor modülleri, K36 editör çekirdeği, K38 platform hizmetleri, K49 sunucu; `gelir-modeli.md`.

## 1. Kapsam
**Yapılacak (ucuz kancalar):** kurallar, veri biçiminde birkaç alan, editörde iki boş arayüz.
**Yapılmayacak (çıkıştan sonra):** sunucu, veritabanı, hesap sistemi, ödeme, bulut eşitleme, Premium, varlık mağazası, ortak çalışma. Rowl sunuculu hiçbir hizmet yok; platformların kendi bulutları (Steam Cloud, Google Play, K38/karar 27, Faz 4) bu kuralın dışında.

Ölçüt: Bir kanca **ilk çıkışa iş eklemiyorsa ya da bir günden az sürüyorsa** şimdi atılır. Fazlası çıkıştan sonraya kalır.

## 2. Kurallar (Faz 1'den itibaren her kodda)
1. **Motor çekirdeği ağ görmez.** Oyun ve editör hiç internet olmadan tam çalışır. Ağ arayüzü (trait) katman 1'de tanımlanır, uygulaması `rowl-online` (katman 4) içinde durur (editörde servis katmanı); çekirdek yalnız trait'i görür, uygulamayı oyuncu/editör kurulumu (katman 5, composition root) takar; çekirdek crate'ler `rowl-online`'a bağımlı olamaz. Bu, modül sınır testine eklenir (K32).
2. **Ödeme motorda yok.** Abonelik/hesap/ödeme sağlayıcısı SDK'sı motorda yok. K53'ün ortak `ads`/satın alma arayüzü motordadır (yazarın oyunu için); platform bağlayıcıları ayrı eklentidir.
3. **Gizli anahtar gömülmez.** Oyuna ve editöre sunucu anahtarı, API gizli anahtarı konmaz. Kimlik doğrulama ileride kullanıcı başına belirteçle (OAuth/PKCE) yapılır; belirteç işletim sisteminin güvenli deposunda durur (`ISecureStorage`, editor-modulleri §3.2 ve §9 soru 6).
4. **Özellik kilidi tek yerde.** Ücretli bir özellik ileride yalnız tek bir "yetki servisi"nden sorulur; kod içine dağınık "Premium mu?" kontrolü yazılmaz.
5. **Yerelde çalışan hiçbir şey kilitlenmez** (gelir modeli ilkesi). Yetki servisi yalnız sunucu gerektiren özellikleri ayırır.
6. **Ağa çıkış rızayla.** Telemetri gönderimi dahil her ağ çağrısı kullanıcının açtığı bir ayara bağlıdır (K11).

## 3. Veri biçimi kancaları (Faz 1, `veri-modeli.md`)
Bulut eşitleme ileride geldiğinde dosya biçimini değiştirmemek için:

| Kanca | Nerede | Neden | Durum |
|---|---|---|---|
| Projenin kalıcı kimliği | `project.rowl.json` → `project_uuid` | Bulutta projeyi tanımak | Var (veri-modeli §4; yeni biçimde alan adı Faz 1'de kesinleşir; kayıtta `game_id` olarak geçer) |
| Her öğede UUID v7 | Sahne, nesne, bileşen, seçenek | İki cihazdaki değişiklikleri birleştirmek | ✅ Var |
| Bilinmeyen alanları koruma | Bileşen verisinde §7 göç kuralı; proje ve kayıtta K39 ileri uyumu + §9 salt okunur kuralı | Yeni sürümün eklediği alanı eski sürüm silmesin | ✅ Var |
| **Kaydın kendi kimliği** | `rowl.save/1` → `save_id` (UUID v7) | Yuva numarası cihazlar arasında çakışır; bulutta "aynı kayıt mı?" sorusu kimlikle çözülür | Veri modeline işlendi (§9); kod Faz 1 |
| **Kaydın cihazı** | `rowl.save/1` → `device_id` (cihaza özgü rastgele UUID; donanım bilgisi değil) | Çakışmada "telefondaki mi, PC'deki mi?" göstermek | Veri modeline işlendi (§9); kod Faz 1 |
| Eşitleme bilgisi içerikte değil | Ayrı `.rowl/sync/` klasörü (yerel, git'e girmez) | Eşitleme durumu (son gönderilen sürüm, özet) içerik dosyalarını kirletmez; git farkını bozmaz | **Kural olarak yazılacak**; klasör eşitleme gelince oluşur |
| Oyuncu profili kimliği | `player-profile.json` → `profile_id` (UUID) | Bulut kayıtta profili hesaba bağlamak | Henüz yok; ek-icerik.md §4 player-profile genişlemesiyle birlikte Faz 1 |

Hesap kimliği dosyalara **yazılmaz**. Proje ya da kayıt ile hesap arasındaki bağ sunucuda tutulur. Böylece hesapsız kullanıcının dosyaları hiç değişmez ve paylaşılan projede başkasının hesap bilgisi taşınmaz.

Kayıt imzası açıksa (karar 17) `save_id` ve `device_id` imzaya girer; imzasız kayıtta sunucu bunları istemci beyanı sayar.

## 4. Editör kancaları (Faz 3, `editor-modulleri.md`)
| Arayüz | Bugünkü (yerel) uygulaması | İleride |
|---|---|---|
| `IAccountService` | Her zaman "hesapsız / yerel kullanıcı" döner | Rowl Hesabı girişi |
| `IEntitlementService` | Her özellik için "açık" döner | Sunucudan yetki; çevrimdışıyken son bilinen yetki süreli önbellek |

İkisi de Core katmanında arayüz olarak durur, uygulaması katman 4'te. Faz 3'te yalnız bu boş hâlleri yazılır; arayüzde bir "Hesap" ekranı **yoktur**.

## 5. Zaten hazır olanlar (yeniden yapılmaz)
- Telemetri gönderici takılacak yer: `Sink` arayüzü (dosya / yerel / uzak), OTel veri modeli (K11).
- Güvenli kayıt: geçici dosya + yeniden adlandırma (K36).
- Çakışma kuralı: "benimki / onunki / birleştir" (K29); bulut eşitlemede de aynısı kullanılır.
- Paket imzası ve doğrulama (K34): ileride sunucudan inen içerik aynı yoldan doğrulanır.

## 6. Ertelemenin bedeli
| Erteleneni | Kancası atılırsa | Kancasız ertelenirse |
|---|---|---|
| Bulut kayıt / proje eşitleme | Sunucu + eşitleme kodu yazılır, dosyalar aynı kalır | Kayıt biçimi göçü; yuva çakışmasında oyuncu kaydı kaybolabilir |
| Hesap ve Premium | Yetki servisinin gerçek hâli yazılır | Kilit kontrolleri editörün her yerinden toplanır |
| Ağa çıkan her şey | Yeni modül eklenir | Çekirdekten ağ kodunu ayıklamak; web ve çevrimdışı sürüm bozulur |
| Ödeme | Hesap tarafına eklenir | Motora sızmışsa oyunların lisans ve mağaza uyumu bozulur |

## 7. Faz planı
| Faz | İş | Süre tahmini |
|---|---|---|
| 0 | Bu belge; `veri-modeli.md` ve modül belgelerine kancaların işlenmesi | Belge işi |
| 1 | `save_id`, `device_id`, `profile_id` alanları; `.rowl/sync/` kuralı; çekirdekte ağ yasağı testi | < 1 gün |
| 3 | `IAccountService`, `IEntitlementService` boş uygulamaları | < 1 gün |
| İlk çıkış | Çevrim içi hiçbir şey yok. Rowl sunuculu hiçbir hizmet yok; platformların kendi bulutları (Steam Cloud, Google Play, K38/karar 27, Faz 4) bu kuralın dışında | — |
| Çıkıştan sonra | `gelir-modeli.md` §7 sırasıyla: destek paketi, sonra ilk Premium hizmeti | Ayrı planlanır |

## 8. Açık sorular
- `device_id`: Donanımdan türetilmez, rastgeledir; tek başına kişisel veri sayılmaz ama hesapla eşleşince kişisel veri olur — o andan itibaren aydınlatma metni ve rıza kuralları (K54) uygulanır. Karar: her zaman yazılır.

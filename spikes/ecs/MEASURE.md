# K2 ölçümü: ECS temeli (bevy_ecs / hecs / flecs)

## Makine ve sürümler

- **CPU:** AMD Ryzen 9 8940HX with Radeon Graphics, 32 çekirdek
- **GPU:** Kullanılmadı. Deneme yalnız CPU üzerinde ve pencere açmadan koşar.
- **İşletim sistemi:** Linux
- **Derleyici:** rustc 1.99.1 (58cf8f9c3 2026-10-13)
- **Adaylar:**
  - `bevy_ecs` 0.20.1
  - `hecs` 0.11.2
  - `flecs_ecs` 0.2.2: Rust bağlayıcısı, flecs C çekirdeğiyle birlikte gelir.

## Nasıl koşulur

```sh
cd spikes/ecs
cargo run --release              # üç aday sırayla
cargo run --release -- bevy      # tek aday: bevy | hecs | flecs
scripts/buildtime.sh             # temiz derleme süresi ve ikili boyutu
```

- Ölçüm 3 kez koşuldu. Ham çıktılar `results/linux-run-1.txt`, `results/linux-run-2.txt` ve `results/linux-run-3.txt` dosyalarında.
- `flecs_ecs` derlemesi için C derleyicisi gerekir.

## Görevler (`src/main.rs`)

Hazırlık:
- 1000 nesnelik büyük sahne üretilir. Bu sahne `to_string_pretty` ile yazılınca 1,01 MB JSON tutar.
- 40'ar nesnelik iki küçük sahne üretilir.
- Her adayda önce `acme.weather` mod şeması çalışma anında kaydedilir.

Görevler:

1. **10k nesne güncelleme:** 10 000 hareketli nesne oluşturulur. 50 tik ısınma yapılır, ardından 1000 tik ölçülür. Medyan ve p99 alınır.
2. **1 MB sahne gidiş-dönüş:** Aşağıdaki dört adım 20 kez tekrarlanır ve her aşamanın medyanı alınır:
   - `serde_json` ile ayrıştırma
   - ECS'ye yükleme
   - ECS'den sahneye geri çıkarma
   - `serde_json` ile yazma

   Her turda çıkan sahnenin girdiyle eşit olup olmadığı da denetlenir.
3. **Sahne değişimi:** İki küçük sahne arasında 2000 kez "temizle + yükle" yapılır. Ayrıştırma bu süreye dahil değildir. Medyan ve p99 alınır.
4. **Mod bileşeni:** Büyük sahne yüklüyken `acme.weather` taşıyan 250 nesneye sorgu ve değişiklik uygulanır (`bump_dynamic`). İşlem 1000 kez ölçülür, medyan alınır.

## Sonuçlar (3 koşunun ortancası, ms)

| Görev | bevy_ecs | hecs | flecs_ecs |
|---|---|---|---|
| 10k güncelleme, medyan | 0,0284 | 0,0207 | **0,0104** |
| 10k güncelleme, p99 | 0,0365 | 0,0271 | **0,0158** |
| 1 MB: ayrıştır | 4,37 | 4,34 | 4,37 |
| 1 MB: yükle | 2,08 | **2,01** | 3,00 |
| 1 MB: çıkar | **4,12** | 4,15 | 5,17 |
| 1 MB: yaz | 2,24 | 2,17 | **2,14** |
| 1 MB: toplam¹ | 12,84 | **12,67** | 14,66 |
| 1 MB: gidiş-dönüş eşit | evet (3/3) | evet (3/3) | evet (3/3) |
| Sahne değişimi (40 nesne), medyan | 0,1218 | **0,1101** | 0,1565 |
| Sahne değişimi (40 nesne), p99 | 0,1430 | **0,1249** | 0,1917 |
| Mod bileşeni sorgusu (250 adet), medyan | 0,0151 | 0,0084² | 0,0247 |

¹ Her koşu kendi aşama medyanlarını toplar. Tablodaki değer bu üç toplamın ortancasıdır, yukarıdaki aşama satırlarının toplamı değildir.
² Bu sayı ötekilerle karşılaştırılamaz. hecs'te mod bileşenleri gerçek tür değildir, tek bir "torba" bileşende tutulur; tür bazlı sorgu ve değişiklik takibi yapılmaz.

## Derleme ve ikili boyutu (`scripts/buildtime.sh`)

Her ECS için yalnız o ECS'yi kullanan en küçük program derlendi.

| ECS | Temiz derleme (sn, 3 koşu ortanca) | İkili boyutu (KB, strip) | Bağımlılık sayısı |
|---|---|---|---|
| bevy_ecs | 25,7 | 577 | 61 |
| hecs | **3,9** | **368** | **5** |
| flecs_ecs | 51,5 | 1260 | 24 |

## Güvenlik notları

- **bevy_ecs:** Dinamik bileşen `ComponentDescriptor` ve `insert_by_id` ile gerçek bileşen türü olarak kaydolur. Bunun için 3 unsafe blok gerekti (`insert_by_id`, `Ptr::deref`, `deref_mut`); üçü de tek modülde. Kodun geri kalanı güvenli Rust.
- **hecs:** Deneme kodunda unsafe yok. Dinamik bileşen desteği olmadığı için mod bileşenleri torbada tutuldu.
- **flecs_ecs:** C çekirdeği (~40 bin satır) güvenli Rust'ın dışında kalır. Bağlayıcıda çift verisini okumak için 2 ek unsafe gerekti.

## Eşikle karşılaştırma

- **Sahne değişimi:** Bütçe tıklamadan yeni kareye kadar masaüstünde ≤ 100 ms, orta Android'de ≤ 200 ms (`butceler.md`). Ölçülen ECS payı 0,11–0,16 ms; bu, masaüstü bütçesinin binde 2'sinden az. Android'de ölçülmedi.
- **Temiz derleme:** Motorun tamamı için bütçe ≤ 3 dk. En küçük programla adaylar 3,9–51,5 sn tuttu. Artımlı derleme (bütçe ≤ 15 sn) ölçülmedi.
- **1 MB gidiş-dönüş:** Süre eşiği yok. Eşitlik koşulu üç adayda da üç koşuda tuttu.

## Gözlemler

- **Ham yineleme:** flecs 10k güncellemede en hızlı; medyanı bevy_ecs'in yaklaşık %37'si.
- **flecs sahne işleri:** flecs yükleme, çıkarma, sahne değişimi ve mod sorgusunda üç aday arasında en yavaş. Nedeni incelenmedi.
- **1 MB gidiş-dönüşte ECS payı:**
  - Ayrıştırma (4,34–4,37 ms) ve yazma (2,14–2,24 ms) `serde_json` işidir ve adaydan bağımsızdır. Toplam sürenin yaklaşık yarısı bu ikisinden gelir.
  - Adaylar arasındaki fark yükle + çıkar adımlarında: bevy_ecs 6,20, hecs 6,16, flecs 8,17 ms.
- **Kararlılık:**
  - Medyanlar koşular arasında çok az oynadı. 10k güncellemede aralıklar: bevy 0,0281–0,0285, hecs 0,0206–0,0207, flecs 0,0103–0,0105 ms.
  - p99 değerleri daha oynak. 10k p99 aralıkları: bevy 0,0354–0,0498, hecs 0,0260–0,0403 ms.
- **Derleme maliyeti:**
  - hecs, temiz derleme süresi ve bağımlılık sayısında açık farkla önde.
  - flecs en ağır aday ve her hedefte C derleyicisi ister.

## Ölçülmeyenler

- **Android, iOS, wasm, Windows, macOS:** Hiçbirinde derleme yapılmadı ve ölçüm alınmadı.
  - bevy_ecs ve hecs saf Rust.
  - flecs C çekirdeği her hedefte C derleyicisi ister.
- **Orta Android'de sahne değişimi:** 200 ms bütçesine karşı ölçülmedi.
- **Artımlı derleme süresi:** Ölçülmedi.
- **Diğer:** Çok iş parçacıklı sistem zamanlama, bellek kullanımı ve telemetri kancası ölçülmedi.

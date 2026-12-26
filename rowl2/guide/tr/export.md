# Dışa aktarma

`Ctrl+E` ile **Dışa aktar** paneli açılır. Oyunun adını, sürümünü ve simgesini ver, nerede oynanacağını seç, **Oyunu çıkar** de.

| Çıktı | Ne çıkar |
|---|---|
| **Windows** | Kurulum dosyası. Çift tıklanır, Başlat menüsüne girer. İmzasız olduğu için Windows ilk seferde uyarır. |
| **Windows, kurulumsuz** | Zip. Açılır, içindeki oyuna çift tıklanır. |
| **Linux** | Zip. İçindeki oyun çalıştırılır; `install.sh` menüye ekler. |
| **Android** | APK. Telefona doğrudan kurulur. |
| **Google Play** | AAB. Yalnız Google Play Console'a yüklenir. |
| **Web** | Zip. İçindekiler bir siteye ya da itch.io'ya yüklenir. **Tarayıcıda dene** ile önce dene. |
| **Güncelleme** | Eski sürümü olanlar için küçük dosya. |
| **macOS (denenmedi)**, **iPhone ve iPad (denenmedi)** | Hiçbir Apple cihazında denenmedi; imza için Mac gerekir. |

## Anahtarın

İlk dışa aktarmada bir anahtar dosyası oluşur. Oyunların onunla imzalanır; telefon, güncellemeyi bu imzadan tanır.

> Anahtarın yedeğini al ve kimseye verme. Kaybolursa telefondaki oyunlarını bir daha güncelleyemezsin. **Anahtarın yedeğini kaydet** düğmesi bunun içindir.

## Güncelleme vermek

1. Eski sürümün dosyasını çıktı klasöründe bırak.
2. Sürüm numarasını artır ve **Güncelleme** çıktısını al.
3. Oyuncu dosyayı bilgisayardaki oyunun klasörüne koyar; oyun açılırken kendini yeniler.

Telefonda ve web'de oyunun tamamı yenilenir. Kayıtlar her durumda sürer: satırların yeri değişse de kayıt aynı satırı bulur.

## Telefondaki kimlik

`com.ornek.oyun` gibi bir addır. Oyunu birilerine verdikten sonra değiştirme; telefon onu başka bir oyun sayar.

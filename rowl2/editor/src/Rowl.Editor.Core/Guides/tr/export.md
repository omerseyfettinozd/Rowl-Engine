# Dışa aktarma

{{key:export}} ile {{Panel.Export}} paneli açılır. Oyunun adını, sürümünü ve simgesini ver, nerede oynanacağını seç, {{Export.Start}} de.

| Çıktı | Ne çıkar |
|---|---|
| {{Export.For.setup}} | Kurulum dosyası. Çift tıklanır, Başlat menüsüne girer. İmzasız olduğu için Windows ilk seferde uyarır. |
| {{Export.For.windows}} | Zip. Açılır, içindeki oyuna çift tıklanır. |
| {{Export.For.linux}} | Zip. İçindeki oyun çalıştırılır; `install.sh` menüye ekler. |
| {{Export.For.android}} | APK. Telefona doğrudan kurulur. |
| {{Export.For.play}} | AAB. Yalnız Google Play Console'a yüklenir. |
| {{Export.For.web}} | Zip. İçindekiler bir siteye ya da itch.io'ya yüklenir. {{Export.Play}} ile önce dene. |
| {{Export.For.update}} | Eski sürümü olanlar için küçük dosya. |
| {{Export.For.macos}}, {{Export.For.ios}} | Hiçbir Apple cihazında denenmedi; imza için Mac gerekir. |

## Anahtarın

İlk dışa aktarmada bir anahtar dosyası oluşur. Oyunların onunla imzalanır; telefon, güncellemeyi bu imzadan tanır.

> Anahtarın yedeğini al ve kimseye verme. Kaybolursa telefondaki oyunlarını bir daha güncelleyemezsin. {{Export.KeySave}} düğmesi bunun içindir.

## Güncelleme vermek

1. Eski sürümün dosyasını çıktı klasöründe bırak.
2. Sürüm numarasını artır ve {{Export.For.update}} çıktısını al.
3. Oyuncu dosyayı bilgisayardaki oyunun klasörüne koyar; oyun açılırken kendini yeniler.

Telefonda ve web'de oyunun tamamı yenilenir. Kayıtlar her durumda sürer: satırların yeri değişse de kayıt aynı satırı bulur.

## Telefondaki kimlik

`com.ornek.oyun` gibi bir addır. Oyunu birilerine verdikten sonra değiştirme; telefon onu başka bir oyun sayar.

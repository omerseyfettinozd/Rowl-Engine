# Değişkenler ve koşullar

Değişken, oyunun aklında tuttuğu bir şeydir: kaç para var, anahtar alındı mı, oyuncunun adı ne. {{Panel.Variables}} panelinden eklenir.

## Tür

| Tür | Örnek |
|---|---|
| {{Value.bool}} | `kapi_acik` |
| {{Value.int}} | `para` |
| {{Value.float}} | `sevgi` |
| {{Value.string}} | `ad` |
| Liste | `gorulen_yerler` |
| Tablo | `puanlar`, her adın kendi değeri var |

Adında Latin harfleri, rakam ve alt çizgi olabilir. Olağan değişken her yeni oyunda baştan başlar; {{Value.persistent}} olanı bütün kayıtlar için birdir ve yeni oyunda silinmez.

## Değiştirmek

- Sahne başlarken: bir nesneye {{Schema.SetVariables}} bileşeni ekle.
- Oyuncu bir şey seçince: gidilen sahnede değiştir.
- Belirli bir satırda ya da bir hesapla: [betik](scripts.md).

## Koşul

Seçenekler, çıkışlar, tıklanabilir alanlar, başarımlar ve ekran parçaları koşul alır. Koşulu cümle gibi kurarsın; yanındaki düğme metnini açar. Metin olarak:

| Yazılış | Anlamı |
|---|---|
| `para >= 3` | en az üç |
| `ad == "Deniz"` | eşit |
| `kapi_acik` | doğruysa |
| `not kapi_acik` | doğru değilse |
| `para >= 3 and kapi_acik` | ikisi birden |
| `para >= 3 or kapi_acik` | en az biri |
| `has(inventory, "anahtar")` | listede var mı |
| `#gorulen_yerler >= 4` | kaç tane |
| `(para + 2) * 3 > 20` | hesap |

Eşit sormak iki eşittir işaretidir. Eşit değil: `~=`.

Yazım yanlışı ya da olmayan bir ad {{Panel.Issues}} panelinde görünür.

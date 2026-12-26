# Yazı etiketleri

Konuşmalarda, seçeneklerde ve ekran yazılarında geçer. Açılan etiket kapanmalıdır: `<b>kalın</b>`. İç içe yazılabilir. Yanlış yazılan etiket oyunu durdurmaz; yazı olarak görünür ve {{Panel.Issues}} panelinde çıkar.

| Etiket | Ne yapar | Değer |
|---|---|---|
| `<b>…</b>` | Kalın | |
| `<i>…</i>` | Eğik | |
| `<u>…</u>` | Altı çizili | |
| `<color=#ff8800>…</color>` | Renk | `#RRGGBB` |
| `<size=48>…</size>` | Yazı boyu | 1–512 |
| `<font=ad>…</font>` | Başka yazı tipi | Projedeki yazı tipi |
| `<speed=0.5>…</speed>` | Harflerin geliş hızı; 1 olağan, 2 iki kat hızlı | 0–100 |
| `<pause=0.8>` | Yazarken bekler | 0–60 saniye |
| `<br>` | Alt satır | |
| `<shake intensity=2>…</shake>` | Harfler titrer | Ne kadar |
| `<wave speed=2 amplitude=4>…</wave>` | Harfler dalgalanır | Hız ve yükseklik |
| `<ruby=okunuş>…</ruby>` | Üstüne okunuşunu yazar | Metin |
| `<link=ad>…</link>` | Yeri adıyla işaretler | Ad |

`<pause>` ve `<br>` kapanmaz.

## Özel işaretler

| Yazılış | Görünen |
|---|---|
| `{para}` | Değişkenin değeri; ekran yazılarında `{var_para}` |
| `{{` | `{` |
| `\<` | `<` |

Oyuncunun yazdığı bir değer etiket sayılmaz; adına `<b>` yazan oyuncu onu olduğu gibi görür.

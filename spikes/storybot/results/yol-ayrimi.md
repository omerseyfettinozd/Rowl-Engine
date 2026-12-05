# Hikâye botu raporu

- Durum sayısı: 17 (0.06 ms)
- Sahne: 8/10 · Seçenek: 6/9 · Kenar: 3/6
- Yalnız veri (K25): hayır (betikli koşul var)

## Sorunlar (1)

- **choice_all_false** — Mağara  · yol: Yol Ayrımı → seç "Çayıra git" ⟶ Çayır → devam ⟶ Köy → seç "Feneri yak"

## Yükleme sorunları (1)

- orphan: kırık bağlantı → nowhere

## Betikli koşullar (alt küme dışı) (1)

- secret: `string.lower(route) == "x"`: Luau kütüphanesi ya da işlev: string

## Ulaşılamayan sahneler (2)

- Margot
- Unutulmuş Sahne

## Hiç seçilemeyen seçenekler (3)

- Mağara → "Hazineyi al" (koşul: `gold > 100`)
- Mağara → "Kapıyı aç" (koşul: `route == "x"`)
- Köy → "Margot ile konuş" (koşul: `met_margot and affinity.margot ~= nil`, kilitli gösterildi)

## Sonlar (2)

- **Han** (2 durum) · en kısa yol: Yol Ayrımı → seç "Çayıra git" ⟶ Çayır → devam ⟶ Köy → seç "Hanı satın al"
- **Son B** (2 durum) · en kısa yol: Yol Ayrımı → seç "Çayıra git" ⟶ Çayır → devam ⟶ Köy → seç "Yola devam"


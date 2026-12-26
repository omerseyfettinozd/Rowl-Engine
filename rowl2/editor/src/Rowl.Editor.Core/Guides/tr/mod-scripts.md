# Modda betik

Modun iki yerde betiği olabilir:

- Kendi sahnelerindeki {{Schema.Script}} bileşenlerinde.
- Oyunun her sahnesinde çalışan tek bir dosyada. {{Panel.Export}} panelinde {{Export.Mod.More}} altından seçilir.

```lua
function on_enter()
  if rowl.scene == "Kasaba" and not rowl.var_get("gece_acildi") then
    rowl.set("Gökyüzü", "sprite.tint", "#334466", 2)
  end
end
```

## Sınırlar

- Her modun betikleri ayrı bir motorda çalışır. Bir mod ötekinin işlevlerini göremez; değişkenler üzerinden anlaşırlar.
- Betik kendi dosyalarını, `depends` içinde saydığı modlarınkini ve oyununkini çağırabilir.
- Yeni oyunda silinmeyen değişkenlere yazmak için {{Export.Mod.Persistent}} iznini iste. Oyuncu bunu görür.
- Dosya, internet ve saat yoktur; çağrı en çok 5 milisaniye sürer.
- iPhone ve iPad'de betikli mod kurulmaz. Yalnız sahne, resim ve çeviri getiren mod her yerde çalışır.

## Çakışmamak

Değişkenlerinin adına modunun adını ekle: `gece_acildi`. Oyunda aynı adlı değişken varsa seninki kullanılmaz ve uyarılırsın.

## Denemek

Mod projesini {{key:play}} ile oynat. Bilgisayardaki oyunda denemek için: `oyun --mod "Gece-1.0.0.rowlmod"`.

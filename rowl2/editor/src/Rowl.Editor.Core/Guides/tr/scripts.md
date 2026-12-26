# Betikler

Hazır parçaların yetmediği yerde kendi kuralını yazarsın: bir mini oyun, bir hesap, satırın ortasında bir ses. Çoğu oyunun betiğe ihtiyacı yoktur.

## Bloklar

{{Panel.Code}} paneli bloklarla açılır. Her blok bir cümledir; boşluklarına yazarsın ya da listeden seçersin. {{Block.Add}} yeni blok koyar, sürükleyerek taşırsın. Boş yeri kalan blok kaydedilmez, neyin eksik olduğunu söyler.

{{Block.ShowCode}} düğmesi aynı betiği Luau diliyle gösterir. İkisi aynı metindir: birinde yaptığın ötekinde görünür.

## Ne zaman çalışır

- Bir sahnede: betiği aç ve {{Code.UseHere}} de.
- Her sahnede: {{Code.Everywhere}}. Sahnenin kendi betiklerinden önce çalışır.

```lua
-- Sahneye girilince çalışır.
function on_enter()
  if rowl.var_get("para") >= 3 then
    rowl.play("audio/coin.ogg")
  end
end

-- Her satırda çalışır.
function on_line(line)
  if line == 2 then
    rowl.set("Lamba", "sprite.opacity", 0, 1.5) -- 1,5 saniyede söner
  end
end

-- Oyuncu seçince çalışır.
function on_choice(option)
  rowl.var_change("secimler", "push", option)
end
```

Bir işlevin yarattığı değerler çağrılar arasında kalmaz. Kalıcı olmasını istediğin şeyi değişkene yaz.

## Zar

`math.random(1, 6)` bir zar atar. Kayıt yüklenince ya da geri dönülünce aynı sayı gelir; oyuncu yeniden yükleyerek zarı değiştiremez.

## Yapamadıkları

- Başka sahneye atlayamaz. Bir değişkeni değiştir, yolu koşulla seç. Böylece akış ve bot bütün yolları görür.
- Dosya, internet ve saat yoktur.
- Bir çağrı en çok 5 milisaniye sürer. Hata veren ya da uzayan çağrı hiçbir şeyi değiştirmez ve sorun olarak yazılır.

Bütün işlevler: [Betik işlevleri](ref-scripts.md).

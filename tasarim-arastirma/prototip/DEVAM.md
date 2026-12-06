# Prototip: kaldığım yer (2026-12-06)

İstek: geliştiriciyi kısıtlayan her yeri kaldır, prototipe gerçek motor gibi her şeyi kur, sonra boş projede baştan sona dene.

Yarım durum (yerel kopya şu an ÇALIŞMAZ; yayımlanmış artifact eski sürümde, sağlam):

Yapıldı:
- `ifade.js` (yeni): koşul/işlem dili (ve, veya, değil, rastgele()), `checkX`, `runStmts`, `interp` ({değişken} metinde)
- `proje.js` (yeni): çoklu proje, şablonlar (boş, görsel roman, yazı oyunu, dikey), localStorage kaydı, içe/dışa aktarma, `fileUrl` (veri adresi), yazı tipi yükleme, yeni `V.projeler`
- `core.js`: `let S`, yeni KIND blok türleri, `posX`, `selectH`, `bgOf`/`bgArt`/`bgName`, `snap` tüm proje, `ayarlar` görünümü
- `icons.js`: code, note, fx ikonları

Sıradakiler:
1. index.html: core.js'ten sonra ifade.js + proje.js; `route()` öncesi `boot()`
2. shell.js: eski V.projeler/A.openProj/A.tpl sil; sol panel 3 sekme (Sahneler, Karakterler, Değişkenler), bölüm ekle/adlandır/taşı, değişken denetçisi, projMenu → ayarlar; palet kodu yedekte: scratchpad/palette.js (shell.js 76–96. satırlar zaten yerinde)
3. yaz.js: yeni bloklar (if/elif/else/end, set, wait, sound, bg, show/hide, fx, input, script, note), seçili bloğun altına ekleme, yukarı/aşağı taşı, seçenek koşulu + işlem, serbest konum, 'nuri' sabitlerini kaldır
4. oyna.js: yeni çalışma zamanı (sahnede çok karakter, koşul dalları, çağır ve dön, bekle, efekt, ses, oyuncu girdisi, tema)
5. ayarlar.js (yeni): Genel (ekran oranı, başlangıç), Oyuncu teması (canlı önizleme), Diller/çeviri tablosu, Dışa aktar, Denetim
6. karakter/animasyon/sahne/varlik: createObjectURL → fileUrl, 'nuri' sabitleri, kutu → tema
7. Boş projede uçtan uca dene, eleştir; yayımla (slug a6df309b-9f06-44e0-aff9-b3ee570dd7e7, base 1796577011-1989); kasaya kopyala + defter notu

Kısıt denetimi bulguları (kullanıcıya rapor edilecek): yalnız Fener açılıyor, şablonlar çalışmıyor, sabit 4 değişken ve düzenleyicisi yok, koşul/değişken/bekle/ses/efekt bloğu yok, konum yalnız Sol/Orta/Sağ, bölüm eklenemiyor, proje ayarları ve oyuncu teması kapalı, kayıt yok, dışa aktarma yok, 'nuri' sabitleri.

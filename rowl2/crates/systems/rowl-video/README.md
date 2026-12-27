# rowl-video

Oyundaki videolar: ara sahne, hareketli arka plan ve saydam karakter.

- **Dosya:** WebM (Matroska) içinde AV1. Ses aynı dosyadadır, onu `rowl-audio` çalar.
- **Saydamlık:** resmin altına ikinci bir resim konur, onun parlaklığı üsttekinin ne kadar dolu olduğunu söyler. Dosyada `ROWL_ALPHA=below` etiketi vardır; editör böyle dönüştürür.
- **Çözücü:** tarayıcıda tarayıcının kendisi, başka her yerde `rav1d` (saf Rust, ayrı iş parçacığı).
- **Zaman dışarıdan gelir:** `Reel::show(zaman)` o anın resmini verir; geç kalan resimler atlanır, geri gidilebilir.

Videos in a game. Time comes from outside, and `Reel::show` gives the picture of that moment.

## Sınama videoları

`tests/videos/` içindekiler ffmpeg ile yapıldı (`-c:v libaom-av1 -crf 20 -b:v 0 -cpu-used 4 -pix_fmt yuv420p`):

- `steps.webm`: 64×36, saniyede 10 resim, her resim öncekinden 20 basamak parlak (`geq=lum='16+20*N'`, `-g 5`).
- `clear.webm`: solu kırmızı, sağı boş; Opus ses; `-metadata ROWL_ALPHA=below`.
- `other.webm`: VP9, açılmaması gerekir.

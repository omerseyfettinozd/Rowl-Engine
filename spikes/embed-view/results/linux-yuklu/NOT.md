# Yüklü makinede copy ↔ shared karşılaştırması (2026-12-05 ~23:00)

- Ölçüm sırasında yük ortalaması ~6,3 (başka uygulamalar açıktı); copy sonuçları temiz ölçümün
  (../linux-nvidia-copy-*) yaklaşık 2 katı. Mutlak değerler değil, **aynı koşulda arka arkaya** yapılan
  karşılaştırma geçerli.
- GPU: NVIDIA RTX 5070 (Avalonia da NVIDIA'da çiziyor; UUID eşleşti). AMD iGPU'da shared denenemedi:
  Avalonia NVIDIA'da, wgpu AMD'de → farklı GPU, bellek paylaşılamaz.
- shared ilk sürüm: CPU eşitlemesi (GPU bitene kadar bekle) + UpdateAsync bekle + RAF → sıralı döngü,
  kare ~14,4 ms. Gecikme ortanca 21 ms (720p ve 1080p). copy aynı koşulda 9–11 ms (720p), 25 ms (1080p).
- Sonuç: paylaşım teknik olarak çalışıyor (görüntü doğru), ama bu basit sürüm copy'den iyi değil.
  Daha iyisi için: çift görüntü + dışa aktarılan semaforlar (UpdateWithSemaphoresAsync) + bekleme yok.

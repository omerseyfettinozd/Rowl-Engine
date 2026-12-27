# rav1d 1.1.0

Yalnız `src/arm/asm-offsets.h`. crates.io'daki paketten bütün `.h` dosyaları çıkarılmış, oysa ARM derlemesi bunu ister. Kaynağı: <https://github.com/memorysafety/rav1d>, etiket `v1.1.0`, değiştirilmedi (BSD-2-Clause).

`.cargo/config.toml` bu klasörü derleyicinin baktığı yerlere (`CPATH`) ekler. `rav1d` yükseltilirken dosya da o sürümden alınmalı; paket onu içermeye başlarsa bu klasör silinir.

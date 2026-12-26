# rowl-a11y

Işığa duyarlı oyunculara zarar verebilecek parlamaları, gösterilen resimleri ölçerek bulur (WCAG 2.2, 2.3.1).
Editör, oyun içinde oynanırken bunu kullanır. Yazar içindir; sertifika yerine geçmez.

Ekran okuyucuya giden ağaç burada değildir: `rowl-stage` (`aloud.rs`) hazırlar, `rowl-platform` (`reader`) sisteme verir.

Finds pictures that flash so that they can harm.

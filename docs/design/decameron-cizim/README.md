# Decameron çizimleri: nasıl üretiliyor

`ornek-sayfa.jpg`, Chaple'ın onayladığı ayardır (27 Aralık 2026: "bu ayar iyi, böyle kalsın"). Kurallar ve gerekçe: [resim dili](../decameron-resim-dili.md).

## Yeniden üretmek

```bash
PY=~/.cache/rowl-cizim/py/bin/python ./uret.sh ./sayfa.sh ~/.cache/rowl-cizim/deneme/yeniden
```

On resim ve bir sayfa, yaklaşık 2,5 dakika. 27 Aralık'ta sıfırdan koşuldu: on ham resim de önceki üretimle piksel piksel aynı çıktı (aynı kart, aynı program sürümü). Başka kartta tohum aynı olsa da ufak farklar beklenir.

## Dosyalar

| Dosya | İşi |
|---|---|
| `sayfa.sh` | Bütün istemler, tohumlar, boyutlar ve üretim sırası |
| `ciz.sh` | Tek resim: `ciz.sh çıktı.png en boy tohum "istem" [-r kaynak.png]` |
| `murekkep.py` | Grileri atar, `--boz 1.5` yüzü yamultur; `--tohum` sabit, sonuç hep aynı |
| `panel.py` | Panelleri eğik oluklu sayfaya dizer; düzen `P` listesinde |
| `uret.sh` | Yalnız bu bilgisayar (R9T Studio): kart serbest, işlemci boost kapalı, fan son hız; bitince eski moda döner |
| `kaynak/` | `anne.png` Dürer 1514; `yuz1.png`, `yuz2.png` Hollar/Leonardo (Met 360781, 360756). Kamu malı |
| `ham/` | Mürekkepten önceki çizimler (gri, WebP). Kişi kaynağı olarak bunlar verilir |

## Kaynak zinciri

```text
anne.png ─ y1 ─ k2 ─┬─ k6  kilise paneli
                    └─ p6  yakın plan
yuz1.png ─ y3 ─ z5 ─── z6  itiraf paneli
yuz2.png ─ y4 ──────── z1  cenaze paneli
(kaynaksız) ────────── z2  karga paneli
```

Pampinea önce Dürer'in annesinin kemik yapısıyla yaşlı çizilir (y1), sonra aynı yüz gençleştirilir (k2). Doğrudan genç kadın istenirse yüz yine düzgünleşir.

Yeni sahnede kişi kaynağı: Pampinea `k2`, Ciappelletto `y3`, mezarcılar `y4`.

## `murekkep.py` ne yapıyor

1. Resmi üç kat büyütür.
2. İki dalgayla kaydırır: iri dalga göz, burun ve çeneyi yerinden oynatır (`--boz`), ince dalga kalemi titretir.
3. Her noktayı çevresinin parlaklığına göre siyah ya da beyaz yapar; kenarlara biraz pürüz ekler.
4. Küçültür.

Yüzü olmayan ya da az olan resimde `--boz 0` kullanılabilir (karga paneli öyle); 1,5 yüz için onaylı değerdir.

## Kurulum

`~/.cache/rowl-cizim` altında; silinirse yeniden kurulur:

| Dosya | Kaynak |
|---|---|
| `bin/sd-cli` | [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp/releases) `master-1339-75c49f8`, Linux Vulkan |
| `m/klein4b-q8.gguf` | [leejet/FLUX.2-klein-4B-GGUF](https://huggingface.co/leejet/FLUX.2-klein-4B-GGUF) `flux-2-klein-4b-Q8_0.gguf`, sha256 `0bba6951…66fa28` |
| `m/flux2-vae.safetensors` | [Comfy-Org/flux2-klein-4B](https://huggingface.co/Comfy-Org/flux2-klein-4B) `split_files/vae/`, sha256 `868fe7b3…6ce8f3` |
| `m/qwen3-4b-q6.gguf` | [unsloth/Qwen3-4B-GGUF](https://huggingface.co/unsloth/Qwen3-4B-GGUF) `Qwen3-4B-Q6_K.gguf`, sha256 `002b8b61…690022` |
| `py/` | Python sanal ortamı: numpy, scipy, pillow |

## Bilinen pürüzler

- Karga panelindeki ölünün yüzü ötekilerden düzgün.
- Kilise panelinde Pampinea'nın eli kadraj dışında.
- Oyundaki sahneler henüz eski renkli resimleri kullanıyor; ilk iş onları bu tarza çevirmek.

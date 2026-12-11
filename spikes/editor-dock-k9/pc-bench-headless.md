[açılış] Main→Opened 2763 ms | Main→ilk kare 2782 ms | süreç→ilk kare 2823 ms | açılışta düzen yükleme 47,9 ms

## Otomatik ölçüm (--bench)
- Açılış: Main→Opened 2763 ms, Main→ilk kare 2782 ms, süreç başı→ilk kare 2823 ms
- Boşta kareler: 119 kare | p50 17,2 ms | p95 17,3 ms | p99 17,4 ms | en kötü 17,6 ms | >16.7 ms: 104 | >25 ms: 0
- Sekme taşıma işi (Move + yerleşim): medyan 26,90 ms | p95 109,11 ms | en kötü 197,79 ms (n=120)
- Sekme taşıma kareleri: 239 kare | p50 0,0 ms | p95 128,2 ms | p99 144,4 ms | en kötü 163,7 ms | >16.7 ms: 119 | >25 ms: 119
- Bölme çizgisi işi (yerleşim): medyan 2,36 ms | p95 2,84 ms | en kötü 10,86 ms (n=240)
- Bölme çizgisi kareleri: 719 kare | p50 0,0 ms | p95 16,6 ms | p99 16,7 ms | en kötü 16,9 ms | >16.7 ms: 10 | >25 ms: 0
- Yüzen pencere açma (Float + yerleşim): medyan 22,51 ms | p95 146,18 ms | en kötü 146,18 ms (n=5)
- Düzen kaydet: medyan 0,30 ms | p95 0,97 ms | en kötü 110,28 ms (n=30) | dosya 1025 bayt
- Düzen yükle (+ uzlaştır + yerleşim): medyan 121,05 ms | p95 156,49 ms | en kötü 158,21 ms (n=30)
- Kaydet→yükle sonrası tüm paneller yerinde: evet (panel 4/4, Günlük yüzen pencerede: True)
```json
{
  "Version": 1,
  "Main": {
    "Kind": "split",
    "Id": "main",
    "Proportion": "NaN",
    "Orientation": "Horizontal",
    "Children": [
      {
        "Kind": "tools",
        "Id": "slot-left",
        "Proportion": 0.2,
        "Panels": [
          "hierarchy"
        ],
        "Active": "hierarchy",
        "Alignment": "Left"
      },
      {
        "Kind": "tools",
        "Id": "slot-center",
        "Proportion": 0.58,
        "Panels": [
          "graph"
        ],
        "Active": "graph",
        "Alignment": "Top"
      },
      {
        "Kind": "tools",
        "Id": "slot-right",
        "Proportion": 0.22,
        "Panels": [
          "inspector"
        ],
        "Active": "inspector",
        "Alignment": "Right"
      }
    ]
  },
  "Windows": [
    {
      "X": 2,
      "Y": 44,
      "Width": 921,
      "Height": 207,
      "Panels": [
        "log"
      ],
      "Active": "log"
    }
  ],
  "Pinned": {
    "Left": [],
    "Right": [],
    "Top": [],
    "Bottom": []
  }
}
```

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
[açılış] Main→Opened 3242 ms | Main→ilk kare 3263 ms | süreç→ilk kare 3306 ms | açılışta düzen yükleme 53,6 ms

## Otomatik ölçüm (--bench)
- Açılış: Main→Opened 3242 ms, Main→ilk kare 3263 ms, süreç başı→ilk kare 3306 ms
- Boşta kareler: 119 kare | min 16,1 ms | p50 17,2 ms | p95 17,3 ms | p99 17,6 ms | en kötü 17,7 ms | >16.7 ms: 107 | >25 ms: 0
- Sekme taşıma işi (tümü): medyan 31,91 ms | p95 89,34 ms | p99 141,52 ms | min 22,18 ms | en kötü 142,93 ms (n=120)
- Sekme taşıma ayrıntısı: Move medyan 22,02 ms | p95 67,85 ms | p99 109,20 ms | min 17,53 ms | en kötü 112,52 ms (n=120) | Measure medyan 0,01 ms | p95 0,02 ms | p99 0,02 ms | min 0,00 ms | en kötü 0,02 ms (n=120) | Arrange medyan 0,00 ms | p95 0,01 ms | p99 0,01 ms | min 0,00 ms | en kötü 0,01 ms (n=120)
- Görünüm kurma süresi (faz içinde): Move medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=120) | Measure medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=120) | Arrange medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=120)
- Sekme taşıma sırasında yeniden oluşturulan görünümler: yok
- Sekme taşıma kareleri: 259 kare | min 0,0 ms | p50 0,0 ms | p95 160,0 ms | p99 192,3 ms | en kötü 226,1 ms | >16.7 ms: 129 | >25 ms: 129
- Bölme çizgisi işi (yerleşim): medyan 3,40 ms | p95 4,36 ms | p99 7,50 ms | min 0,06 ms | en kötü 14,85 ms (n=240)
- Bölme çizgisi kareleri: 719 kare | min 0,0 ms | p50 0,0 ms | p95 16,5 ms | p99 16,7 ms | en kötü 18,7 ms | >16.7 ms: 7 | >25 ms: 0
- Yüzen pencere açma (Float + yerleşim): medyan 23,76 ms | p95 165,36 ms | p99 165,36 ms | min 19,95 ms | en kötü 165,36 ms (n=5)
- Düzen kaydet: medyan 0,33 ms | p95 0,88 ms | p99 1,09 ms | min 0,28 ms | en kötü 1,09 ms (n=30) | dosya 1025 bayt
- Düzen yükle ayrıntısı: toplam medyan 135,14 ms | p95 185,25 ms | p99 194,30 ms | min 83,02 ms | en kötü 194,30 ms (n=30) | dosya medyan 0,17 ms | p95 0,33 ms | p99 0,49 ms | min 0,15 ms | en kötü 0,49 ms (n=30) | model medyan 0,05 ms | p95 0,06 ms | p99 0,07 ms | min 0,04 ms | en kötü 0,07 ms (n=30) | eski pencereler medyan 17,18 ms | p95 25,04 ms | p99 25,29 ms | min 7,45 ms | en kötü 25,29 ms (n=30) | InitLayout medyan 0,07 ms | p95 0,09 ms | p99 0,10 ms | min 0,06 ms | en kötü 0,10 ms (n=30) | Layout ata medyan 8,06 ms | p95 11,68 ms | p99 62,36 ms | min 7,17 ms | en kötü 62,36 ms (n=30) | yüzen pencereler medyan 12,78 ms | p95 68,58 ms | p99 77,39 ms | min 10,97 ms | en kötü 77,39 ms (n=30) | Reconcile medyan 0,04 ms | p95 0,06 ms | p99 0,08 ms | min 0,04 ms | en kötü 0,08 ms (n=30) | Measure medyan 0,01 ms | p95 0,01 ms | p99 0,01 ms | min 0,00 ms | en kötü 0,01 ms (n=30) | Arrange medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=30)
- Düzen yüklemede görünüm kurma süresi: uygulama medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=30) | yerleşim geçişi medyan 0,68 ms | p95 0,91 ms | p99 4,80 ms | min 0,55 ms | en kötü 4,80 ms (n=30)
- Düzen yükleme sırasında yeniden oluşturulan görünümler: graph=30, hierarchy=30, inspector=30
- Uzlaştırma (ölçülen 30 yük toplamı): 30 çağrı, 120 araç tarandı, 0 kaldırıldı, 0 panel eklendi
- Görünüm önbelleği: kapalı | taşıma sırasında isabet 0 | kaçırma 0 | geri dönüş 0 | saklanan 0
- Kaydet→yükle sonrası tüm paneller yerinde: evet (panel 4/4, Günlük yüzen pencerede: True)
```json
{
  "bench": "editor-dock",
  "viewCache": false,
  "fresh": true,
  "openedMs": 3241.8238,
  "firstFrameMs": 3263.256,
  "sinceProcessMs": 3306.0227,
  "idleFrames": {
    "frames": 119,
    "min": 16.1249,
    "median": 17.2237,
    "p95": 17.3224,
    "p99": 17.6197,
    "max": 17.667,
    "over16": 107,
    "over25": 0
  },
  "move": {
    "total": {
      "count": 120,
      "min": 22.1757,
      "median": 31.9116,
      "p95": 89.3382,
      "p99": 141.5168,
      "mean": 38.54055333333334,
      "max": 142.9292
    },
    "moveOnly": {
      "count": 120,
      "min": 17.5305,
      "median": 22.0185,
      "p95": 67.8511,
      "p99": 109.199,
      "mean": 28.225164999999997,
      "max": 112.5216
    },
    "measure": {
      "count": 120,
      "min": 0.0041,
      "median": 0.0058,
      "p95": 0.017,
      "p99": 0.0196,
      "mean": 0.007623333333333333,
      "max": 0.0196
    },
    "arrange": {
      "count": 120,
      "min": 0.0024,
      "median": 0.0036,
      "p95": 0.0123,
      "p99": 0.014,
      "mean": 0.006479999999999999,
      "max": 0.0141
    },
    "viewBuildDuringMove": {
      "count": 120,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "viewBuildDuringMeasure": {
      "count": 120,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "viewBuildDuringArrange": {
      "count": 120,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "constructions": {},
    "cacheHits": 0,
    "cacheMisses": 0,
    "cacheFallbacks": 0,
    "warmupDiscarded": 10,
    "frames": {
      "frames": 259,
      "min": 0,
      "median": 0,
      "p95": 159.9566,
      "p99": 192.3498,
      "max": 226.0546,
      "over16": 129,
      "over25": 129
    }
  },
  "split": {
    "layout": {
      "count": 240,
      "min": 0.0593,
      "median": 3.3985,
      "p95": 4.3583,
      "p99": 7.4952,
      "mean": 3.223299999999999,
      "max": 14.8538
    },
    "frames": {
      "frames": 719,
      "min": 0,
      "median": 0,
      "p95": 16.5303,
      "p99": 16.6961,
      "max": 18.7114,
      "over16": 7,
      "over25": 0
    }
  },
  "floatOpen": {
    "count": 5,
    "min": 19.9478,
    "median": 23.7592,
    "p95": 165.3623,
    "p99": 165.3623,
    "mean": 51.07192,
    "max": 165.3623
  },
  "layoutLoad": {
    "total": {
      "count": 30,
      "min": 83.0165,
      "median": 135.1351,
      "p95": 185.2467,
      "p99": 194.3012,
      "mean": 125.69857999999999,
      "max": 194.3012
    },
    "fileLoad": {
      "count": 30,
      "min": 0.1504,
      "median": 0.1696,
      "p95": 0.3303,
      "p99": 0.4926,
      "mean": 0.19073333333333334,
      "max": 0.4926
    },
    "restoreModel": {
      "count": 30,
      "min": 0.0365,
      "median": 0.0462,
      "p95": 0.0596,
      "p99": 0.066,
      "mean": 0.047846666666666676,
      "max": 0.066
    },
    "closeOldWindows": {
      "count": 30,
      "min": 7.4521,
      "median": 17.1785,
      "p95": 25.0449,
      "p99": 25.293,
      "mean": 17.026543333333333,
      "max": 25.293
    },
    "initLayout": {
      "count": 30,
      "min": 0.0587,
      "median": 0.0663,
      "p95": 0.0875,
      "p99": 0.0979,
      "mean": 0.07028000000000002,
      "max": 0.0979
    },
    "assignLayout": {
      "count": 30,
      "min": 7.1687,
      "median": 8.0634,
      "p95": 11.6755,
      "p99": 62.3639,
      "mean": 10.252190000000002,
      "max": 62.3639
    },
    "restoreWindows": {
      "count": 30,
      "min": 10.9724,
      "median": 12.7828,
      "p95": 68.5753,
      "p99": 77.389,
      "mean": 19.853303333333333,
      "max": 77.389
    },
    "reconcileStep": {
      "count": 30,
      "min": 0.0353,
      "median": 0.0413,
      "p95": 0.0623,
      "p99": 0.0836,
      "mean": 0.04497333333333333,
      "max": 0.0836
    },
    "measure": {
      "count": 30,
      "min": 0.0047,
      "median": 0.0051,
      "p95": 0.0071,
      "p99": 0.0073,
      "mean": 0.0053366666666666675,
      "max": 0.0073
    },
    "arrange": {
      "count": 30,
      "min": 0.0018,
      "median": 0.002,
      "p95": 0.003,
      "p99": 0.0039,
      "mean": 0.00222,
      "max": 0.0039
    },
    "viewBuildDuringApply": {
      "count": 30,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "viewBuildDuringLayoutPass": {
      "count": 30,
      "min": 0.5527000000000015,
      "median": 0.680299999999999,
      "p95": 0.9070999999999998,
      "p99": 4.804199999999998,
      "mean": 0.8177400000000001,
      "max": 4.804199999999998
    },
    "constructions": {
      "hierarchy": 30,
      "graph": 30,
      "inspector": 30
    },
    "reconcile": {
      "calls": 30,
      "toolsScanned": 120,
      "toolsRemoved": 0,
      "panelsAdded": 0
    },
    "save": {
      "count": 30,
      "min": 0.2817,
      "median": 0.3264,
      "p95": 0.8849,
      "p99": 1.0915,
      "mean": 0.4064699999999999,
      "max": 1.0915
    },
    "bytes": 1025,
    "warmupDiscarded": 3
  },
  "viewCacheStats": {
    "enabled": false,
    "hits": 0,
    "misses": 0,
    "fallbacks": 0,
    "cachedViews": 0
  },
  "roundTripOk": true,
  "panelCount": 4,
  "panelsExpected": 4,
  "logFloating": true,
  "layoutFile": {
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
  },
  "layoutFileError": null
}
```
[açılış] Main→Opened 3066 ms | Main→ilk kare 3087 ms | süreç→ilk kare 3148 ms | açılışta düzen yükleme 53,3 ms

## Otomatik ölçüm (--bench)
- Açılış: Main→Opened 3066 ms, Main→ilk kare 3087 ms, süreç başı→ilk kare 3148 ms
- Boşta kareler: 119 kare | min 16,1 ms | p50 17,2 ms | p95 17,3 ms | p99 17,5 ms | en kötü 17,6 ms | >16.7 ms: 101 | >25 ms: 0
- Sekme taşıma işi (tümü): medyan 26,56 ms | p95 104,69 ms | p99 123,35 ms | min 21,57 ms | en kötü 151,83 ms (n=120)
- Sekme taşıma ayrıntısı: Move medyan 19,46 ms | p95 83,49 ms | p99 98,23 ms | min 17,18 ms | en kötü 119,69 ms (n=120) | Measure medyan 0,01 ms | p95 0,02 ms | p99 0,02 ms | min 0,00 ms | en kötü 0,02 ms (n=120) | Arrange medyan 0,00 ms | p95 0,01 ms | p99 0,01 ms | min 0,00 ms | en kötü 0,02 ms (n=120)
- Görünüm kurma süresi (faz içinde): Move medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=120) | Measure medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=120) | Arrange medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=120)
- Sekme taşıma sırasında yeniden oluşturulan görünümler: yok
- Sekme taşıma kareleri: 259 kare | min 0,0 ms | p50 0,0 ms | p95 134,8 ms | p99 167,5 ms | en kötü 180,4 ms | >16.7 ms: 129 | >25 ms: 129
- Bölme çizgisi işi (yerleşim): medyan 2,83 ms | p95 4,39 ms | p99 7,70 ms | min 0,08 ms | en kötü 10,75 ms (n=240)
- Bölme çizgisi kareleri: 719 kare | min 0,0 ms | p50 0,0 ms | p95 16,6 ms | p99 16,8 ms | en kötü 32,2 ms | >16.7 ms: 16 | >25 ms: 1
- Yüzen pencere açma (Float + yerleşim): medyan 28,85 ms | p95 171,44 ms | p99 171,44 ms | min 19,98 ms | en kötü 171,44 ms (n=5)
- Düzen kaydet: medyan 0,31 ms | p95 0,53 ms | p99 0,72 ms | min 0,27 ms | en kötü 0,72 ms (n=30) | dosya 1025 bayt
- Düzen yükle ayrıntısı: toplam medyan 69,95 ms | p95 110,81 ms | p99 117,32 ms | min 52,64 ms | en kötü 117,32 ms (n=30) | dosya medyan 0,16 ms | p95 0,21 ms | p99 0,35 ms | min 0,15 ms | en kötü 0,35 ms (n=30) | model medyan 0,04 ms | p95 0,06 ms | p99 0,06 ms | min 0,04 ms | en kötü 0,06 ms (n=30) | eski pencereler medyan 17,17 ms | p95 19,95 ms | p99 22,72 ms | min 2,64 ms | en kötü 22,72 ms (n=30) | InitLayout medyan 0,07 ms | p95 0,08 ms | p99 0,09 ms | min 0,06 ms | en kötü 0,09 ms (n=30) | Layout ata medyan 7,80 ms | p95 9,36 ms | p99 45,84 ms | min 6,76 ms | en kötü 45,84 ms (n=30) | yüzen pencereler medyan 12,59 ms | p95 40,93 ms | p99 45,18 ms | min 10,85 ms | en kötü 45,18 ms (n=30) | Reconcile medyan 0,04 ms | p95 0,06 ms | p99 0,07 ms | min 0,04 ms | en kötü 0,07 ms (n=30) | Measure medyan 0,00 ms | p95 0,01 ms | p99 0,01 ms | min 0,00 ms | en kötü 0,01 ms (n=30) | Arrange medyan 0,00 ms | p95 0,00 ms | p99 0,01 ms | min 0,00 ms | en kötü 0,01 ms (n=30)
- Düzen yüklemede görünüm kurma süresi: uygulama medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=30) | yerleşim geçişi medyan 0,00 ms | p95 0,00 ms | p99 0,00 ms | min 0,00 ms | en kötü 0,00 ms (n=30)
- Düzen yükleme sırasında yeniden oluşturulan görünümler: yok
- Uzlaştırma (ölçülen 30 yük toplamı): 30 çağrı, 120 araç tarandı, 0 kaldırıldı, 0 panel eklendi
- Görünüm önbelleği: açık | taşıma sırasında isabet 0 | kaçırma 0 | geri dönüş 0 | saklanan 4
- Kaydet→yükle sonrası tüm paneller yerinde: evet (panel 4/4, Günlük yüzen pencerede: True)
```json
{
  "bench": "editor-dock",
  "viewCache": true,
  "fresh": true,
  "openedMs": 3066.2703,
  "firstFrameMs": 3087.0908,
  "sinceProcessMs": 3147.6439,
  "idleFrames": {
    "frames": 119,
    "min": 16.1298,
    "median": 17.2252,
    "p95": 17.2889,
    "p99": 17.5078,
    "max": 17.6245,
    "over16": 101,
    "over25": 0
  },
  "move": {
    "total": {
      "count": 120,
      "min": 21.568,
      "median": 26.5645,
      "p95": 104.6856,
      "p99": 123.3543,
      "mean": 35.90546249999999,
      "max": 151.8337
    },
    "moveOnly": {
      "count": 120,
      "min": 17.1809,
      "median": 19.4599,
      "p95": 83.4912,
      "p99": 98.2341,
      "mean": 26.129747500000008,
      "max": 119.6869
    },
    "measure": {
      "count": 120,
      "min": 0.004,
      "median": 0.0051,
      "p95": 0.0166,
      "p99": 0.0195,
      "mean": 0.0071416666666666625,
      "max": 0.0224
    },
    "arrange": {
      "count": 120,
      "min": 0.0025,
      "median": 0.0035,
      "p95": 0.0113,
      "p99": 0.0131,
      "mean": 0.006333333333333334,
      "max": 0.0152
    },
    "viewBuildDuringMove": {
      "count": 120,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "viewBuildDuringMeasure": {
      "count": 120,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "viewBuildDuringArrange": {
      "count": 120,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "constructions": {},
    "cacheHits": 0,
    "cacheMisses": 0,
    "cacheFallbacks": 0,
    "warmupDiscarded": 10,
    "frames": {
      "frames": 259,
      "min": 0,
      "median": 0,
      "p95": 134.8495,
      "p99": 167.4547,
      "max": 180.3976,
      "over16": 129,
      "over25": 129
    }
  },
  "split": {
    "layout": {
      "count": 240,
      "min": 0.0801,
      "median": 2.8281,
      "p95": 4.3862,
      "p99": 7.7034,
      "mean": 3.036797500000001,
      "max": 10.7526
    },
    "frames": {
      "frames": 719,
      "min": 0,
      "median": 0,
      "p95": 16.5723,
      "p99": 16.773,
      "max": 32.2426,
      "over16": 16,
      "over25": 1
    }
  },
  "floatOpen": {
    "count": 5,
    "min": 19.981,
    "median": 28.848,
    "p95": 171.4417,
    "p99": 171.4417,
    "mean": 62.62782,
    "max": 171.4417
  },
  "layoutLoad": {
    "total": {
      "count": 30,
      "min": 52.6417,
      "median": 69.954,
      "p95": 110.813,
      "p99": 117.3179,
      "mean": 81.94161999999999,
      "max": 117.3179
    },
    "fileLoad": {
      "count": 30,
      "min": 0.1505,
      "median": 0.1616,
      "p95": 0.2098,
      "p99": 0.3497,
      "mean": 0.1744266666666667,
      "max": 0.3497
    },
    "restoreModel": {
      "count": 30,
      "min": 0.0352,
      "median": 0.0442,
      "p95": 0.0611,
      "p99": 0.0649,
      "mean": 0.04536666666666665,
      "max": 0.0649
    },
    "closeOldWindows": {
      "count": 30,
      "min": 2.6431,
      "median": 17.1661,
      "p95": 19.9484,
      "p99": 22.7178,
      "mean": 16.37526666666667,
      "max": 22.7178
    },
    "initLayout": {
      "count": 30,
      "min": 0.059,
      "median": 0.0693,
      "p95": 0.0789,
      "p99": 0.0911,
      "mean": 0.07029666666666667,
      "max": 0.0911
    },
    "assignLayout": {
      "count": 30,
      "min": 6.7632,
      "median": 7.8003,
      "p95": 9.3572,
      "p99": 45.843,
      "mean": 9.074953333333333,
      "max": 45.843
    },
    "restoreWindows": {
      "count": 30,
      "min": 10.8452,
      "median": 12.5912,
      "p95": 40.9304,
      "p99": 45.1848,
      "mean": 15.939169999999997,
      "max": 45.1848
    },
    "reconcileStep": {
      "count": 30,
      "min": 0.0375,
      "median": 0.0423,
      "p95": 0.0643,
      "p99": 0.0731,
      "mean": 0.04534666666666666,
      "max": 0.0731
    },
    "measure": {
      "count": 30,
      "min": 0.0042,
      "median": 0.0047,
      "p95": 0.013,
      "p99": 0.0146,
      "mean": 0.005576666666666668,
      "max": 0.0146
    },
    "arrange": {
      "count": 30,
      "min": 0.0018,
      "median": 0.002,
      "p95": 0.0032,
      "p99": 0.005,
      "mean": 0.002206666666666667,
      "max": 0.005
    },
    "viewBuildDuringApply": {
      "count": 30,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "viewBuildDuringLayoutPass": {
      "count": 30,
      "min": 0,
      "median": 0,
      "p95": 0,
      "p99": 0,
      "mean": 0,
      "max": 0
    },
    "constructions": {},
    "reconcile": {
      "calls": 30,
      "toolsScanned": 120,
      "toolsRemoved": 0,
      "panelsAdded": 0
    },
    "save": {
      "count": 30,
      "min": 0.2748,
      "median": 0.3073,
      "p95": 0.5273,
      "p99": 0.7198,
      "mean": 0.34550000000000003,
      "max": 0.7198
    },
    "bytes": 1025,
    "warmupDiscarded": 3
  },
  "viewCacheStats": {
    "enabled": true,
    "hits": 119,
    "misses": 4,
    "fallbacks": 0,
    "cachedViews": 4
  },
  "roundTripOk": true,
  "panelCount": 4,
  "panelsExpected": 4,
  "logFloating": true,
  "layoutFile": {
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
  },
  "layoutFileError": null
}
```

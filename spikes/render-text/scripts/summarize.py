#!/usr/bin/env python3
"""results/*.json → Markdown özet tablosu."""
import json, glob, statistics as st, sys
def load(pat): return [json.load(open(f)) for f in sorted(glob.glob(pat))]
for b in ["wgpu", "sdl"]:
    u = load(f"results/{b}-unthrottled-*.json"); v = load(f"results/{b}-vsync.json")
    s = load(f"results/{b}-startup-*.json") + u
    if not u: continue
    m = lambda k, xs=u: st.median(x[k] for x in xs)
    print(f"### {u[0]['backend']} — {u[0]['adapter']} — yüzey {u[0]['surface']}")
    print(f"- Sınırsız ({len(u)} koşu × {u[0]['frames']}+ kare): kare aralığı ort {m('frame_interval_mean_ms'):.3f} ms, p99 {m('frame_interval_p99_ms'):.3f} ms, {m('fps_mean'):.0f} FPS; CPU iş ort {m('frame_work_mean_ms'):.3f} / p99 {m('frame_work_p99_ms'):.3f} ms")
    if v: print(f"- Dikey eşitlemeli: ort {v[0]['frame_interval_mean_ms']:.3f} ms, p99 {v[0]['frame_interval_p99_ms']:.3f} ms, {v[0]['fps_mean']:.0f} FPS")
    print(f"- Açılış ({len(s)} koşu): exec→ilk kare medyan {st.median(x['startup_from_exec_ms'] for x in s):.0f} ms (en çok {max(x['startup_from_exec_ms'] for x in s):.0f}); sahne {m('scene_init_ms', s):.0f} ms, pencere+GPU {m('gpu_window_init_ms', s):.0f} ms")
    print(f"- Dizgi: soğuk {m('layout_cold_us', s):.0f} µs, sıcak medyan {m('layout_warm_median_us', s):.0f} µs / p99 {m('layout_warm_p99_us', s):.0f} µs; glif basımı {m('glyph_raster_us', s)/1000:.1f} ms; {u[0]['lines']} satır, {u[0]['glyphs']} glif")
    print()

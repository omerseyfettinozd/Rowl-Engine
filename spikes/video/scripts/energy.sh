#!/usr/bin/env bash
# K15 Honor enerji TAHMİNİ: USB bağlıyken pil sayacı güvenilmez; bunun yerine
# sistem geneli time_in_state x power_profile cpu.core_power.clusterN (mA)
# x pil gerilimi ile CPU enerjisi kestirilir.
# Kullanım: scripts/energy.sh
# Ön koşul: ikili + klipler telefonda kurulu olmalı (önce scripts/android.sh run).
# Bu betik derlemez/push etmez. Telefona dokunan her adb çağrısı tek flock
# bloğundadır (kilit: /tmp/claude-1000/honor.lock, android.sh'deki gibi).
set -euo pipefail
cd "$(dirname "$0")/.."

SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
WORK=/tmp/claude-1000/s/171341928315/scratchpad/energy
RAW="$WORK/raw"
APK_LOCAL="$WORK/framework-res.apk"
PROFILE_TXT="$WORK/power_profile.xmltree.txt"
PROFILE_XML="$WORK/power_profile.xml"
PROFILE_JSON="$WORK/power_profile.json"
RESULT="results/honor-energy.json"
REMOTE_DIR=/data/local/tmp/video
mkdir -p /tmp/claude-1000 "$RAW" results

# --- Güç profili ayrıştırıcı (yerel dosya; adb çağrısı değildir) ---
cat > "$WORK/parse_profile.py" <<'PY'
import json
import re
import sys
import xml.etree.ElementTree as ET

KEY_RE = r'(?:cpu\.clusters\.cores|cpu\.core_speeds\.cluster[0-9]+|cpu\.core_power\.cluster[0-9]+|cpu\.cluster_power\.cluster[0-9]+|cpu\.active|cpu\.idle|cpu\.awake)'


def extract_value(line):
    if 'name=' in line:
        return None
    m = re.search(r'value="?(-?[0-9]+(?:\.[0-9]+)?(?:[eE][-+]?[0-9]+)?)', line)
    if m:
        return float(m.group(1))
    m = re.search(r'Raw:\s*"(-?[0-9]+(?:\.[0-9]+)?)"', line)
    if m:
        return float(m.group(1))
    m = re.search(r'"(-?[0-9]+(?:\.[0-9]+)?)"\s*$', line)
    if m:
        return float(m.group(1))
    return None


def parse_xmltree(text):
    # aapt2 "dump xmltree" çıktısı: dizi adı name= özniteliğinde, değerler
    # item/value elemanlarının altında. Hem item hem value biçimi işlenir.
    values = {}
    current = None
    expecting = False
    for raw_line in text.splitlines():
        line = raw_line.strip()
        m = re.search(r'name="(' + KEY_RE + r')"', line)
        if m:
            current = m.group(1)
            values.setdefault(current, [])
            continue
        if re.search(r'E:\s*(?:item|value)\b', line):
            expecting = True
            v = extract_value(line)
            if v is not None and current is not None:
                values[current].append(v)
                expecting = False
            continue
        if expecting and current is not None:
            v = extract_value(line)
            if v is not None:
                values[current].append(v)
                expecting = False
    return values


def parse_plain_xml(text):
    # Düz power_profile.xml: <item name="...">değer</item> ve
    # <array name="..."><value>değer</value>...</array>
    try:
        root = ET.fromstring(text)
    except ET.ParseError as e:
        raise ValueError('düz XML ayrıştırılamadı: %s' % e)
    values = {}
    for elem in root.iter():
        tag = elem.tag.rsplit('}', 1)[-1] if isinstance(elem.tag, str) else ''
        name = elem.get('name')
        if not name:
            continue
        if tag == 'item':
            raw = (elem.text or '').strip()
            try:
                values[name] = [float(raw)]
            except ValueError:
                continue
        elif tag == 'array':
            vals = []
            for child in elem:
                child_tag = child.tag.rsplit('}', 1)[-1] if isinstance(child.tag, str) else ''
                if child_tag != 'value':
                    continue
                raw = (child.text or '').strip()
                try:
                    vals.append(float(raw))
                except ValueError:
                    continue
            values[name] = vals
    return values


def parse_kv(text):
    # dumpsys/cmd denemesi için: anahtar=değer / anahtar: değer satırları.
    values = {}
    for line in text.splitlines():
        m = re.search(r'(' + KEY_RE + r')\s*[:=]\s*(.*)$', line)
        if m:
            nums = [float(x) for x in re.findall(r'-?[0-9]+(?:\.[0-9]+)?', m.group(2))]
            if nums:
                values[m.group(1)] = nums
    return values


def validate(values, source, extra):
    flat = [float(x) for v in values.values() for x in v]
    if flat and all(x == 0.1 for x in flat):
        raise ValueError('şablon profil: tüm değerler 0.1 (AOSP boş şablonu reddedildi)')
    eksik_anahtarlar = []
    idxs = sorted({int(m.group(1)) for k in values
                   for m in [re.fullmatch(r'cpu\.core_speeds\.cluster([0-9]+)', k)] if m})
    if not idxs:
        raise ValueError('cpu.core_speeds.clusterN bulunamadı')
    clusters = []
    for i in idxs:
        speeds = [int(round(x)) for x in values.get('cpu.core_speeds.cluster%d' % i, [])]
        powers = [float(x) for x in values.get('cpu.core_power.cluster%d' % i, [])]
        if not speeds:
            raise ValueError('cluster%d core_speeds boş' % i)
        if len(powers) != len(speeds):
            raise ValueError('cluster%d core_power uzunluğu %d, core_speeds uzunluğu %d ile eşleşmiyor'
                             % (i, len(powers), len(speeds)))
        cp = values.get('cpu.cluster_power.cluster%d' % i)
        if not cp:
            eksik_anahtarlar.append('cpu.cluster_power.cluster%d' % i)
        clusters.append({
            'cluster': i,
            'core_speeds_khz': speeds,
            'core_power_mA': powers,
            'cluster_power_mA': (cp[0] if cp else 0),
        })
    act = values.get('cpu.active')
    if not act:
        eksik_anahtarlar.append('cpu.active')
    idle = values.get('cpu.idle')
    awake = values.get('cpu.awake')
    cores = values.get('cpu.clusters.cores')
    out = {'source': source, 'clusters': clusters,
           'cpu_active_mA': (act[0] if act else 0),
           'cpu_idle_mA': (idle[0] if idle else 0),
           'cpu_awake_mA': (awake[0] if awake else 0),
           'cpu_clusters_cores': ([int(round(x)) for x in cores] if cores else []),
           'eksik_anahtarlar': eksik_anahtarlar}
    out.update(extra)
    return out


def main():
    mode = sys.argv[1]
    try:
        if mode == 'try-text':
            text = open(sys.argv[2], encoding='utf-8', errors='replace').read()
            out = validate(parse_kv(text), sys.argv[4], {})
            out_path = sys.argv[3]
        elif mode == 'xmltree':
            text = open(sys.argv[2], encoding='utf-8', errors='replace').read()
            out = validate(parse_xmltree(text), sys.argv[4],
                           {'aapt2': sys.argv[5], 'apk': sys.argv[6],
                            'xmltree_file': sys.argv[2]})
            out_path = sys.argv[3]
        elif mode == 'xml':
            text = open(sys.argv[2], encoding='utf-8', errors='replace').read()
            out = validate(parse_plain_xml(text), sys.argv[4],
                           {'remote_path': sys.argv[5],
                            'xml_file': sys.argv[2]})
            out_path = sys.argv[3]
        else:
            raise ValueError('bilinmeyen kip: ' + mode)
    except (ValueError, IndexError, ET.ParseError) as e:
        print('HATA güç profili çözümlenemedi: %s' % e, file=sys.stderr)
        sys.exit(2)
    with open(out_path, 'w', encoding='utf-8') as fh:
        json.dump(out, fh, indent=2, ensure_ascii=False)
        fh.write('\n')


if __name__ == '__main__':
    main()
PY

# Tek anlık görüntü: tüm CPU time_in_state + /proc/stat + pil gerilimi.
snapshot() {
  local out="$1"
  adb -s "$SERIAL" shell '
for d in /sys/devices/system/cpu/cpu[0-9]*; do
  echo "==CPU $d"
  cat "$d/cpufreq/stats/time_in_state" 2>/dev/null || echo MISSING_TIME_IN_STATE
done
echo "==PROC_STAT"
cat /proc/stat
echo "==VOLTAGE"
cat /sys/class/power_supply/battery/voltage_now 2>/dev/null || dumpsys battery | awk '"'"'$1=="voltage:"{print $2*1000; f=1} END{if(!f) print "MISSING_VOLTAGE"}'"'"'
echo "==END"
' | tr -d '\r' > "$out"
}

(
  flock -x 9
  SERIAL=$(adb devices | awk 'NR>1 && $2=="device"{print $1; exit}')
  [ -n "$SERIAL" ] || { echo "HATA: 'device' durumunda telefon yok (adb devices)"; exit 1; }
  MODEL=$(adb -s "$SERIAL" shell getprop ro.product.model | tr -d '\r')
  DEV=$(printf '%s' "$MODEL" | tr ' /' '__')
  printf 'serial\t%s\nmodel\t%s\ndevice\t%s\n' "$SERIAL" "$MODEL" "$DEV" > "$RAW/device.txt"
  echo "== $SERIAL $MODEL"
  adb -s "$SERIAL" shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1 || true

  adb -s "$SERIAL" shell "test -x $REMOTE_DIR/video-bench" || { echo "HATA: $REMOTE_DIR/video-bench yok/çalıştırılamıyor; önce scripts/android.sh run koşun"; exit 1; }
  for clip in sahne-1080p-av1.mp4 sahne-1080p-h264.mp4 sahne-1080p-svt-crf30.ivf; do
    adb -s "$SERIAL" shell "test -f $REMOTE_DIR/clips/$clip" || { echo "HATA: telefonda klip yok: clips/$clip (önce scripts/android.sh run)"; exit 1; }
  done

  adb -s "$SERIAL" shell 'for d in /sys/devices/system/cpu/cpu[0-9]*; do printf "%s %s\n" "$d" "$(cat "$d/cpufreq/related_cpus" 2>/dev/null)"; done' | tr -d '\r' > "$RAW/related.txt"

  # Güç profili: önce dumpsys/cmd denenir; yoksa düz XML; o da yoksa framework-res.apk yolu.
  : > "$RAW/dumpsys-power.txt"
  : > "$RAW/cmd-power.txt"
  adb -s "$SERIAL" shell dumpsys power > "$RAW/dumpsys-power.txt" 2>/dev/null || true
  adb -s "$SERIAL" shell cmd power dump > "$RAW/cmd-power.txt" 2>/dev/null || true
  if python3 "$WORK/parse_profile.py" try-text "$RAW/dumpsys-power.txt" "$PROFILE_JSON" "adb dumpsys power"; then
    echo "güç profili: adb dumpsys power"
  elif python3 "$WORK/parse_profile.py" try-text "$RAW/cmd-power.txt" "$PROFILE_JSON" "adb cmd power dump"; then
    echo "güç profili: adb cmd power dump"
  else
    # Düz XML: aapt2'den önce ilk bulunan yol çekilir (bu blok flock içindedir).
    PROFILE_XML_REMOTE=""
    for candidate in /product_h/etc/xml/power_profile.xml /product/etc/xml/power_profile.xml /vendor/etc/power_profile.xml /odm/etc/power_profile.xml /system/etc/power_profile.xml; do
      if adb -s "$SERIAL" shell test -f "$candidate"; then
        PROFILE_XML_REMOTE="$candidate"
        break
      fi
    done
    if [ -n "$PROFILE_XML_REMOTE" ] && adb -s "$SERIAL" pull "$PROFILE_XML_REMOTE" "$PROFILE_XML" && python3 "$WORK/parse_profile.py" xml "$PROFILE_XML" "$PROFILE_JSON" "adb pull $PROFILE_XML_REMOTE" "$PROFILE_XML_REMOTE"; then
      echo "güç profili: $PROFILE_XML_REMOTE (düz XML)"
    else
      AAPT2=$(ls -1 "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -n 1 || true)
      [ -n "$AAPT2" ] || { echo "HATA: aapt2 bulunamadı ($SDK/build-tools/*/aapt2)"; exit 1; }
      echo "güç profili: dumpsys/cmd ve düz XML yetersiz; framework-res.apk + aapt2 ($AAPT2)"
      adb -s "$SERIAL" pull /system/framework/framework-res.apk "$APK_LOCAL" || { echo "HATA: /system/framework/framework-res.apk çekilemedi"; exit 1; }
      "$AAPT2" dump xmltree "$APK_LOCAL" --file res/xml/power_profile.xml > "$PROFILE_TXT" || { echo "HATA: aapt2 dump xmltree başarısız"; exit 1; }
      python3 "$WORK/parse_profile.py" xmltree "$PROFILE_TXT" "$PROFILE_JSON" "framework-res.apk via aapt2 dump xmltree" "$AAPT2" "$APK_LOCAL" || { echo "HATA: power_profile bulunamadı/çözümlenemedi; ayrıntı yukarıda (xmltree: $PROFILE_TXT)"; exit 1; }
    fi
  fi

  # (a) Boşta 20 sn.
  echo "== boşta 20 sn"
  snapshot "$RAW/idle-before.txt"
  t0=$(date +%s%N); sleep 20; t1=$(date +%s%N)
  printf '%s %s\n' "$t0" "$t1" > "$RAW/idle-times.txt"
  snapshot "$RAW/idle-after.txt"

  # (b) Ölçülü koşular: ısınma ayrı koşuda (ölçülmez); ölçülen koşuda
  # --warmup-frames 0 kullanılır ki ısınma enerjisi kare başına mJ'yi şişirmesin.
  for tag in mediacodec-av1 rav1d mediacodec-h264; do
    case "$tag" in
      mediacodec-av1) clip=sahne-1080p-av1.mp4 ;;
      rav1d) clip=sahne-1080p-svt-crf30.ivf ;;
      mediacodec-h264) clip=sahne-1080p-h264.mp4 ;;
    esac
    echo "== $tag $clip (ısınma, ölçülmez)"
    adb -s "$SERIAL" shell "cd $REMOTE_DIR && ./video-bench --clips clips --device '$DEV' --out warmup.json --decoders $tag --only $tag $clip --threads auto --warmup-frames 0 --max-frames 30" > "$RAW/$tag-warmup-stdout.json"
    echo "== $tag $clip ölçülüyor"
    snapshot "$RAW/$tag-before.txt"
    t0=$(date +%s%N)
    adb -s "$SERIAL" shell "cd $REMOTE_DIR && ./video-bench --clips clips --device '$DEV' --out result-energy.json --decoders $tag --only $tag $clip --threads auto --warmup-frames 0" > "$RAW/$tag-stdout.json"
    t1=$(date +%s%N)
    printf '%s %s\n' "$t0" "$t1" > "$RAW/$tag-times.txt"
    snapshot "$RAW/$tag-after.txt"
    adb -s "$SERIAL" pull "$REMOTE_DIR/result-energy.json" "$RAW/$tag-result.json"
  done
) 9>/tmp/claude-1000/honor.lock

# --- Yerel hesap (telefon kilidi bırakıldı) ---
python3 - "$PROFILE_JSON" "$RAW" "$RESULT" <<'PY'
import json
import re
import sys
import time
from pathlib import Path

profile_path = sys.argv[1]
raw_dir = Path(sys.argv[2])
out_path = Path(sys.argv[3])
profile = json.loads(Path(profile_path).read_text(encoding='utf-8'))

warnings = []


def warn(msg):
    if msg not in warnings:
        warnings.append(msg)


device = {}
for line in (raw_dir / 'device.txt').read_text(encoding='utf-8').splitlines():
    parts = line.split('\t', 1)
    if len(parts) == 2:
        device[parts[0]] = parts[1]


def parse_related():
    cpu_sets = {}
    for line in (raw_dir / 'related.txt').read_text(encoding='utf-8', errors='replace').splitlines():
        parts = line.split()
        if len(parts) < 2:
            continue
        m = re.search(r'cpu([0-9]+)$', parts[0])
        if not m:
            continue
        cpu = int(m.group(1))
        cpus = set()
        for tok in parts[1:]:
            for piece in tok.split(','):
                if '-' in piece:
                    lo, hi = piece.split('-', 1)
                    if lo.isdigit() and hi.isdigit():
                        cpus.update(range(int(lo), int(hi) + 1))
                elif piece.isdigit():
                    cpus.add(int(piece))
        if not cpus:
            warn('cpu%d related_cpus boş; tek çekirdek kümesi sayıldı' % cpu)
            cpus = {cpu}
        cpu_sets[cpu] = frozenset(cpus)
    groups = {}
    for cpu, members in sorted(cpu_sets.items()):
        groups.setdefault(members, []).append(cpu)
    return sorted([sorted(v) for v in groups.values()], key=lambda g: g[0] if g else 0)


def parse_snapshot(name):
    text = (raw_dir / name).read_text(encoding='utf-8', errors='replace')
    cpus = {}
    proc = {}
    voltage = None
    section = None
    cur = None
    missing = []
    for raw_line in text.splitlines():
        line = raw_line.strip()
        if line.startswith('==CPU'):
            m = re.search(r'cpu([0-9]+)', line)
            cur = int(m.group(1)) if m else None
            section = 'cpu'
            if cur is not None:
                cpus[cur] = {}
            continue
        if line == '==PROC_STAT':
            section = 'proc'
            cur = None
            continue
        if line == '==VOLTAGE':
            section = 'volt'
            continue
        if line == '==END':
            section = None
            continue
        if section == 'cpu' and cur is not None:
            if line == 'MISSING_TIME_IN_STATE':
                missing.append(cur)
                continue
            p = line.split()
            if len(p) == 2 and p[0].isdigit() and p[1].isdigit():
                cpus[cur][int(p[0])] = int(p[1])
        elif section == 'proc':
            p = line.split()
            if p and (p[0] == 'cpu' or re.fullmatch(r'cpu[0-9]+', p[0])):
                try:
                    proc[p[0]] = [int(x) for x in p[1:]]
                except ValueError:
                    pass
        elif section == 'volt':
            if re.fullmatch(r'[0-9]+', line):
                voltage = int(line)
    if missing:
        warn('%s: time_in_state okunamadı, cpu %s' % (name, missing))
    return {'cpus': cpus, 'proc': proc, 'voltage_uv': voltage}


def normalize_uv(value, where):
    if value is None:
        raise ValueError(where + ' voltage_now okunamadı')
    if 1000 <= value <= 10000:
        warn(where + ' voltage_now mV göründü (%d), µV sayıldı' % value)
        return value * 1000
    if value >= 100000:
        return value
    raise ValueError(where + ' voltage_now geçersiz: %d' % value)


def duration_s(tag):
    parts = (raw_dir / (tag + '-times.txt')).read_text(encoding='utf-8').split()
    return (int(parts[1]) - int(parts[0])) / 1e9


def compute(tag, before, after, assignment):
    if set(before['cpus']) != set(after['cpus']):
        warn('%s: before/after cpu kümeleri farklı (before=%s after=%s)'
             % (tag, sorted(before['cpus']), sorted(after['cpus'])))
    charge_mAs = 0.0
    tis_s = 0.0
    for cpu in sorted(after['cpus']):
        cluster = assignment.get(cpu)
        if cluster is None:
            raise ValueError('cpu%d küme ataması yok' % cpu)
        speeds = cluster['core_speeds_khz']
        pmap = {int(s): float(p) for s, p in zip(speeds, cluster['core_power_mA'])}
        if cpu not in before['cpus']:
            warn('%s cpu%d before anlık görüntüsünde yok; farklar sıfırdan sayıldı' % (tag, cpu))
        bmap = before['cpus'].get(cpu, {})
        amap = after['cpus'][cpu]
        if not amap:
            raise ValueError('cpu%d time_in_state boş (%s sonrası)' % (cpu, tag))
        for freq, ticks_after in amap.items():
            delta = ticks_after - bmap.get(freq, 0)
            if delta < 0:
                warn('%s cpu%d %dkHz delta negatif (%d), 0 sayıldı' % (tag, cpu, freq, delta))
                delta = 0
            if freq in pmap:
                power_mA = pmap[freq]
            else:
                idx = min(range(len(speeds)), key=lambda i: abs(speeds[i] - freq))
                power_mA = float(cluster['core_power_mA'][idx])
                warn('%s cpu%d %dkHz profilde yok; en yakın %dkHz gücü (%.3f mA) kullanıldı'
                     % (tag, cpu, freq, speeds[idx], power_mA))
            charge_mAs += delta * 0.01 * power_mA
            tis_s += delta * 0.01
    v_before = normalize_uv(before['voltage_uv'], tag + ' öncesi')
    v_after = normalize_uv(after['voltage_uv'], tag + ' sonrası')
    v_avg = (v_before + v_after) / 2 / 1e6
    busy_s = None
    total_s = None
    p_before = before['proc'].get('cpu', [])
    p_after = after['proc'].get('cpu', [])
    if p_before and p_after:
        n = min(len(p_before), len(p_after))
        total_s = sum(p_after[i] - p_before[i] for i in range(n)) / 100.0
        busy_s = sum(p_after[i] - p_before[i] for i in (0, 1, 2, 5, 6, 7) if i < n) / 100.0
    return {
        'charge_mAs': charge_mAs,
        'cpu_mJ': charge_mAs * v_avg,
        'voltage_avg_v': v_avg,
        'voltage_before_uv': v_before,
        'voltage_after_uv': v_after,
        'time_in_state_s_total': tis_s,
        'proc_stat_busy_s': busy_s,
        'proc_stat_total_s': total_s,
    }


groups = parse_related()
idle_before = parse_snapshot('idle-before.txt')
idle_after = parse_snapshot('idle-after.txt')
profile_clusters = profile['clusters']
by_cluster = {cl['cluster']: cl for cl in profile_clusters}

observed_freqs = []
for group in groups:
    freqs = set()
    for cpu in group:
        freqs.update(idle_before['cpus'].get(cpu, {}).keys())
    observed_freqs.append(freqs)

pairs = []
for gi, group in enumerate(groups):
    for cl in profile_clusters:
        score = len(observed_freqs[gi] & set(cl['core_speeds_khz']))
        pairs.append((-score, gi, cl['cluster']))
pairs.sort()
group_cluster = {}
used_clusters = set()
for _neg, gi, ci in pairs:
    if gi in group_cluster or ci in used_clusters:
        continue
    group_cluster[gi] = ci
    used_clusters.add(ci)

assignment = {}
assigned_cpus = {cl['cluster']: [] for cl in profile_clusters}
for gi, group in enumerate(groups):
    ci = group_cluster.get(gi)
    if ci is None:
        remaining = [cl['cluster'] for cl in profile_clusters if cl['cluster'] not in used_clusters]
        if not remaining:
            raise ValueError('gruplara yetecek profil kümesi yok')
        ci = remaining[0]
        used_clusters.add(ci)
        warn('grup %s için frekans eşleşmesi yok; kalan profil kümesi %d atandı' % (group, ci))
    elif len(observed_freqs[gi] & set(by_cluster[ci]['core_speeds_khz'])) == 0:
        warn('grup %s frekansları profille eşleşmedi; küme %d atandı' % (group, ci))
    for cpu in group:
        assignment[cpu] = by_cluster[ci]
        assigned_cpus[ci].append(cpu)

had_error = False
runs = []

idle_entry = {
    'decoder': 'idle',
    'only': None,
    'clip': None,
    'frames': 0,
    'duration_s': None,
    'bench_wall_s': None,
    'cpu_mJ': None,
    'mJ_per_frame': None,
    'mJ_per_frame_gross': None,
    'excess_cpu_mJ': None,
    'idle_baseline_mJ': None,
    'realtime_20s_30fps_cpu_mJ': None,
    'realtime_20s_30fps_excess_mJ': None,
    'mJ_per_s': None,
}
idle_rate = None
try:
    idle_dur = duration_s('idle')
    idle_entry['duration_s'] = idle_dur
    idle_comp = compute('idle', idle_before, idle_after, assignment)
    idle_entry.update(idle_comp)
    if idle_dur > 0:
        idle_rate = idle_comp['cpu_mJ'] / idle_dur
        idle_entry['mJ_per_s'] = idle_rate
except Exception as e:
    idle_entry['error'] = str(e)
    had_error = True
runs.append(idle_entry)

specs = [
    ('mediacodec-av1', 'sahne-1080p-av1.mp4', {'mediacodec-av1-dav1d'}, 'mediacodec-av1-dav1d'),
    ('rav1d', 'sahne-1080p-svt-crf30.ivf', {'rav1d', 'rav1d-asm'}, 'rav1d'),
    ('mediacodec-h264', 'sahne-1080p-h264.mp4', {'mediacodec-h264-default'}, 'mediacodec-h264-default'),
]
for tag, clip, decoder_ids, fallback_decoder in specs:
    entry = {
        'decoder': fallback_decoder,
        'only': tag,
        'clip': clip,
        'frames': None,
        'duration_s': None,
        'bench_wall_s': None,
        'cpu_mJ': None,
        'mJ_per_frame': None,
        'mJ_per_frame_gross': None,
        'excess_cpu_mJ': None,
        'idle_baseline_mJ': None,
        'realtime_20s_30fps_cpu_mJ': None,
        'realtime_20s_30fps_excess_mJ': None,
    }
    errs = []
    dur = None
    comp = None
    row = None
    try:
        dur = duration_s(tag)
    except Exception as e:
        errs.append('süre okunamadı: %s' % e)
    try:
        before = parse_snapshot(tag + '-before.txt')
        after = parse_snapshot(tag + '-after.txt')
        comp = compute(tag, before, after, assignment)
    except Exception as e:
        errs.append(str(e))
    try:
        data = json.loads((raw_dir / (tag + '-result.json')).read_text(encoding='utf-8'))
        for candidate in data.get('rows', []):
            if candidate.get('clip') == clip and candidate.get('decoder') in decoder_ids:
                row = candidate
                break
        if row is None:
            errs.append('video-bench sonucunda %s/%s satırı yok' % (tag, clip))
        elif 'error' in row:
            errs.append('video-bench satır hatası: %s' % row['error'])
    except Exception as e:
        errs.append('sonuç JSON okunamadı: %s' % e)

    entry['duration_s'] = dur
    if comp is not None:
        entry.update(comp)
    if row is not None and 'error' not in row:
        entry['decoder'] = row.get('decoder')
        entry['frames'] = row.get('frames')
        entry['bench_wall_s'] = row.get('wall_s')

    frames = entry.get('frames')
    if comp is not None and isinstance(frames, int) and frames > 0 and dur:
        entry['mJ_per_frame_gross'] = comp['cpu_mJ'] / frames
        if idle_rate is not None:
            baseline = idle_rate * dur
            excess = comp['cpu_mJ'] - baseline
            per_frame = excess / frames
            entry['idle_baseline_mJ'] = baseline
            entry['excess_cpu_mJ'] = excess
            entry['mJ_per_frame'] = per_frame
            entry['realtime_20s_30fps_excess_mJ'] = per_frame * 600
            entry['realtime_20s_30fps_cpu_mJ'] = per_frame * 600 + idle_rate * 20
        else:
            errs.append('boşta oranı yok; kare farkı hesaplanamadı')
    if errs:
        entry['error'] = '; '.join(errs)
        had_error = True
    runs.append(entry)

power_profile_out = {
    'source': profile.get('source'),
    'aapt2': profile.get('aapt2'),
    'apk': profile.get('apk'),
    'xmltree_file': profile.get('xmltree_file'),
    'cpu_active_mA': profile.get('cpu_active_mA'),
    'clusters': [],
}
for cl in profile_clusters:
    item = dict(cl)
    item['cpus'] = sorted(assigned_cpus.get(cl['cluster'], []))
    power_profile_out['clusters'].append(item)

out = {
    'device': device.get('model'),
    'serial': device.get('serial'),
    'generated_utc_unix': int(time.time()),
    'kapsam': ('Sistem geneli CPU enerjisi kestirimi (time_in_state farkı x '
               'power_profile cpu.core_power.clusterN x ortalama pil gerilimi). '
               'USB bağlıyken pil coulomb sayacı kullanılmadı. GPU/DSP, ekran, modem '
               've varsa donanım hızlandırmalı codec enerjisi kapsam dışıdır. '
               'MediaCodec (c2.android.av1-dav1d.decoder) ayrı sistem sürecinde '
               'çalışır; onun CPU işi de sistem geneli time_in_state içinde olduğu '
               'için ölçülür. cpu.cluster_power.clusterN ve cpu.active profilden '
               'okundu, çift sayımı önlemek için toplama katılmadı.'),
    'method': {
        'time_in_state_tick_s': 0.01,
        'charge_formula': 'sum_cpu,freq(delta_tick * 0.01 s * cpu.core_power.clusterN[freq] mA) = mA.s',
        'energy_formula': 'cpu_mJ = mA.s * ortalama voltaj (V)',
        'idle_s': 20,
        'realtime_fps': 30,
        'realtime_frames_20s': 600,
        'mJ_per_frame': 'excess_cpu_mJ / frames; excess = cpu_mJ - idle_mJ_per_s * duration_s',
        'realtime_20s_30fps_cpu_mJ': 'mJ_per_frame * 600 + idle_mJ_per_s * 20',
        'realtime_20s_30fps_excess_mJ': 'yalnız kare işi farkı (mJ_per_frame * 600)',
    },
    'power_profile': power_profile_out,
    'runs': runs,
    'warnings': warnings,
}

out_path.parent.mkdir(parents=True, exist_ok=True)
out_path.write_text(json.dumps(out, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')


def fmt(value):
    return '-' if value is None else '%.3f' % value


print('== enerji özeti (%s, seri %s)' % (device.get('model'), device.get('serial')))
for run in runs:
    if run['decoder'] == 'idle':
        print('idle: %ss cpu=%s mJ (%s mJ/s)' % (fmt(run.get('duration_s')), fmt(run.get('cpu_mJ')), fmt(run.get('mJ_per_s'))))
    else:
        frames_text = run.get('frames') if run.get('frames') is not None else '-'
        print('%s %s: %s kare, %ss, cpu=%s mJ, %s mJ/kare (fazla), gerçek zaman 20s tahmini=%s mJ (yalnız kare işi %s mJ)'
              % (run.get('decoder'), run.get('clip'), frames_text, fmt(run.get('duration_s')),
                 fmt(run.get('cpu_mJ')), fmt(run.get('mJ_per_frame')),
                 fmt(run.get('realtime_20s_30fps_cpu_mJ')),
                 fmt(run.get('realtime_20s_30fps_excess_mJ'))))
    if 'error' in run:
        print('  HATA: %s' % run['error'], file=sys.stderr)
print('sonuç: %s' % out_path)
if had_error:
    print('HATA: bir veya fazla koşu hatalı; ayrıntı JSON error alanlarında', file=sys.stderr)
    sys.exit(1)
PY

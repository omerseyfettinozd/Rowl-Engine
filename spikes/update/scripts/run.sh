#!/usr/bin/env bash
# K39 spike: Velopack self-update + two slots (stable/beta side by side), Linux only.
# Usage: bash spikes/update/scripts/run.sh
# Outputs: results/linux.json plus raw logs under results/raw/.
# The real $HOME is used only for dotnet/vpk tooling; the app under test always
# runs with HOME pointed at the sandbox below.
set -euo pipefail

SPIKE_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$SPIKE_DIR/app"
SANDBOX="$SPIKE_DIR/sandbox"
WORK="$SANDBOX/work"
FEED_ROOT="$SPIKE_DIR/feed"
RESULTS_DIR="$SPIKE_DIR/results"
RAW_DIR="$RESULTS_DIR/raw"
RESULTS_JSON="$RESULTS_DIR/linux.json"

mkdir -p "$WORK" "$RESULTS_DIR" "$RAW_DIR" "$FEED_ROOT/stable" "$FEED_ROOT/beta"
# Feed dirs and slot installs are rebuilt from scratch so packages from an
# earlier run cannot leak into releases.<channel>.json. (Velopack's own cache
# under /var/tmp/velopack/<packId> is NOT cleaned; see NOTLAR.)
rm -rf "$FEED_ROOT/stable" "$FEED_ROOT/beta" "$SANDBOX/stable" "$SANDBOX/beta"
mkdir -p "$FEED_ROOT/stable" "$FEED_ROOT/beta"

log() { printf '[update-spike] %s\n' "$*"; }
die() { printf '[update-spike] HATA: %s\n' "$*" >&2; exit 1; }

command -v python3 >/dev/null 2>&1 || die "python3 bulunamadı (JSON okuma ve özet için gerekli)"
command -v dotnet >/dev/null 2>&1 || die "dotnet bulunamadı"

# --- (a) vpk 1.2.161 as a dotnet tool ---------------------------------------
export PATH="$PATH:$HOME/.dotnet/tools"
if ! command -v vpk >/dev/null 2>&1; then
  log "vpk bulunamadı; dotnet tool olarak kuruluyor (1.2.161)"
  dotnet tool install -g vpk --version 1.2.161
fi
command -v vpk >/dev/null 2>&1 || die "vpk hâlâ PATH'te yok (~/.dotnet/tools)"
log "vpk: $(vpk --help 2>&1 | head -n 2 | tr '\n' ' ' || true)"

# Velopack requires an icon for the Linux AppImage; a 1x1 PNG placeholder is
# generated here because the spike ships no icon asset.
# UNCERTAIN: if vpk rejects a 1x1 icon, drop a real PNG (>=256px) and point
# --icon at it.
ICON="$WORK/icon.png"
printf '%s' 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=' \
  | base64 -d > "$ICON"

publish_version() {
  local version="$1" out="$2"
  log "dotnet publish v$version (linux-x64, self-contained, ReadyToRun)"
  mkdir -p "$out"
  dotnet publish "$APP_DIR/UpdateSpike.csproj" -c Release -r linux-x64 \
    --self-contained true -p:Version="$version" -p:PublishReadyToRun=true \
    -o "$out" > "$RAW_DIR/publish-$version.log" 2>&1 \
    || { tail -n 60 "$RAW_DIR/publish-$version.log" >&2; die "dotnet publish v$version başarısız (yukarıdaki log)"; }
  # The single content difference between v1.0.0 and v1.1.0 besides the version
  # string: 1 MiB of fresh random bytes under the same file name.
  head -c 1048576 /dev/urandom > "$out/spike-payload.bin"
}

pack_channel() {
  local pack_id="$1" channel="$2" version="$3" publish_dir="$4" feed_dir="$5"
  log "vpk pack $pack_id v$version (kanal: $channel)"
  vpk pack --packId "$pack_id" --packVersion "$version" --channel "$channel" \
    --runtime linux-x64 --packDir "$publish_dir" --mainExe UpdateSpike \
    --packTitle "$pack_id" --icon "$ICON" --outputDir "$feed_dir" \
    > "$RAW_DIR/pack-$channel-$version.log" 2>&1 \
    || { tail -n 60 "$RAW_DIR/pack-$channel-$version.log" >&2; die "vpk pack $pack_id v$version başarısız (yukarıdaki log)"; }
}

# --- (b) build & pack both channels ------------------------------------------
publish_version "1.0.0" "$WORK/publish-1.0.0"
publish_version "1.1.0" "$WORK/publish-1.1.0"

declare -A PACK_ID=( [stable]="RowlEditor" [beta]="RowlEditor.Beta" )
for CH in stable beta; do
  PID="${PACK_ID[$CH]}"
  FEED="$FEED_ROOT/$CH"
  pack_channel "$PID" "$CH" "1.0.0" "$WORK/publish-1.0.0" "$FEED"
  # UNCERTAIN: exact AppImage file name inside outputDir; glob discovery.
  APPIMAGE_SRC="$(find "$FEED" -maxdepth 1 -name '*.AppImage' | head -n 1 || true)"
  [ -n "$APPIMAGE_SRC" ] || die "$CH için AppImage bulunamadı: $FEED"
  cp "$APPIMAGE_SRC" "$WORK/$CH-1.0.0.AppImage"
  chmod +x "$WORK/$CH-1.0.0.AppImage"
  # Second pack into the same outputDir: vpk appends to releases.<channel>.json
  # and generates the 1.0.0 -> 1.1.0 delta because the 1.0.0 full package is
  # still present there.
  pack_channel "$PID" "$CH" "1.1.0" "$WORK/publish-1.1.0" "$FEED"
done

# --- (c) "install" v1.0.0 in both slots ---------------------------------------
# On Linux Velopack has no installer: installing means copying the AppImage
# somewhere writable and running it. HOME is the sandbox; the two slots also
# get separate XDG_CONFIG_HOME roots so their settings cannot collide.
# UNCERTAIN: the installed copies are renamed; identity is expected to come
# from metadata embedded by vpk, not from the file name.
APPIMAGE_EXTRA=()
if [ ! -e /dev/fuse ]; then
  # UNCERTAIN: under --appimage-extract-and-run Velopack may fail to resolve
  # the real AppImage path and the update step may break; see NOTLAR.
  APPIMAGE_EXTRA=(--appimage-extract-and-run)
  log "UYARI: /dev/fuse yok; --appimage-extract-and-run kullanılıyor"
fi

mkdir -p "$SANDBOX/stable" "$SANDBOX/beta" "$SANDBOX/tmp"
cp "$WORK/stable-1.0.0.AppImage" "$SANDBOX/stable/RowlEditor.AppImage"
cp "$WORK/beta-1.0.0.AppImage" "$SANDBOX/beta/RowlEditor.Beta.AppImage"
chmod +x "$SANDBOX/stable/RowlEditor.AppImage" "$SANDBOX/beta/RowlEditor.Beta.AppImage"
STABLE_APP="$SANDBOX/stable/RowlEditor.AppImage"
BETA_APP="$SANDBOX/beta/RowlEditor.Beta.AppImage"

run_slot() {
  # $1 channel, $2 appimage, rest: app args. Per-slot isolated environment.
  local ch="$1"; shift
  local app="$1"; shift
  env HOME="$SANDBOX" \
      XDG_CONFIG_HOME="$SANDBOX/xdg-$ch" \
      XDG_CACHE_HOME="$SANDBOX/cache-$ch" \
      TMPDIR="$SANDBOX/tmp" \
      ROWL_UPDATE_CHANNEL="$ch" \
      ROWL_UPDATE_FEED="${ROWL_UPDATE_FEED:-$FEED_ROOT/$ch}" \
      "$app" "${APPIMAGE_EXTRA[@]}" "$@"
}

run_capture() {
  # $1 log file, $2 channel, $3 appimage, rest: app args.
  # stdout -> $1, stderr -> $1.err, last JSON line -> $1.json.
  # Returns the app exit code without aborting the script.
  local logf="$1" ch="$2" app="$3"; shift 3
  set +e
  run_slot "$ch" "$app" "$@" > "$logf" 2> "$logf.err"
  local rc=$?
  set -e
  grep -E '^\{' "$logf" | tail -n 1 > "$logf.json" || true
  return "$rc"
}

jval() {
  # $1 json file, $2 key -> prints the value or an empty string
  python3 - "$1" "$2" <<'PY'
import json, sys
try:
    data = json.load(open(sys.argv[1], encoding="utf-8"))
except Exception:
    print("")
    raise SystemExit(0)
value = data.get(sys.argv[2])
print("" if value is None else value)
PY
}

version_now() {
  # $1 channel, $2 appimage, $3 tag -> prints the installed version text
  run_capture "$RAW_DIR/version-$3.log" "$1" "$2" --version || true
  jval "$RAW_DIR/version-$3.log.json" version
}

V_STABLE_100="$(version_now stable "$STABLE_APP" stable-initial)"
[ "$V_STABLE_100" = "1.0.0" ] || die "kararlı başlangıç sürümü 1.0.0 değil: '$V_STABLE_100' (results/raw/version-stable-initial.log[.err])"
V_BETA_100="$(version_now beta "$BETA_APP" beta-initial)"
[ "$V_BETA_100" = "1.0.0" ] || die "beta başlangıç sürümü 1.0.0 değil: '$V_BETA_100' (results/raw/version-beta-initial.log[.err])"
log "iki yuva v1.0.0 ile kuruldu ve doğrulandı"

update_slot() {
  # $1 channel, $2 appimage, $3 target version, $4 tag.
  # Sets globals U_CHECK_MS, U_DOWNLOAD_MS, U_END_TO_END_MS.
  local ch="$1" app="$2" target="$3" tag="$4"
  local start_ms end_ms v deadline
  start_ms="$(date +%s%N)"
  run_capture "$RAW_DIR/update-$tag.log" "$ch" "$app" --update || true
  # --update exits after handing off to the updater; poll until the installed
  # version actually flips (bounded at 180 s).
  deadline=$(( $(date +%s) + 180 ))
  v=""
  while [ "$v" != "$target" ]; do
    v="$(version_now "$ch" "$app" "$tag-poll")"
    if [ "$v" != "$target" ]; then
      [ "$(date +%s)" -lt "$deadline" ] || die "$ch $target sürümüne geçemedi (son görülen: '$v'; log: results/raw/update-$tag.log[.err])"
      sleep 2
    fi
  done
  end_ms="$(date +%s%N)"
  U_END_TO_END_MS=$(( (end_ms - start_ms) / 1000000 ))
  U_CHECK_MS="$(jval "$RAW_DIR/update-$tag.log.json" checkMs)"
  U_DOWNLOAD_MS="$(jval "$RAW_DIR/update-$tag.log.json" downloadMs)"
  log "$ch güncellendi: $v (uçtan uca ${U_END_TO_END_MS} ms)"
}

# --- (d) update stable only; beta must stay at 1.0.0 --------------------------
update_slot stable "$STABLE_APP" "1.1.0" stable-110
STABLE_CHECK_MS="$U_CHECK_MS"; STABLE_DOWNLOAD_MS="$U_DOWNLOAD_MS"; STABLE_E2E_MS="$U_END_TO_END_MS"
V_BETA_AFTER_STABLE="$(version_now beta "$BETA_APP" beta-after-stable)"
[ "$V_BETA_AFTER_STABLE" = "1.0.0" ] || die "izolasyon bozuk: beta, kararlı güncellenince $V_BETA_AFTER_STABLE oldu"
log "izolasyon doğrulandı: kararlı 1.1.0, beta hâlâ 1.0.0"

# --- (e) update beta ------------------------------------------------------------
update_slot beta "$BETA_APP" "1.1.0" beta-110
BETA_CHECK_MS="$U_CHECK_MS"; BETA_DOWNLOAD_MS="$U_DOWNLOAD_MS"; BETA_E2E_MS="$U_END_TO_END_MS"
V_STABLE_AFTER_BETA="$(version_now stable "$STABLE_APP" stable-after-beta)"
[ "$V_STABLE_AFTER_BETA" = "1.1.0" ] || die "izolasyon bozuk: kararlı, beta güncellenince $V_STABLE_AFTER_BETA oldu"
log "izolasyon doğrulandı: iki yuva da 1.1.0"

# --- (f) corrupt package must be rejected ---------------------------------------
CORRUPT_FEED="$WORK/feed-corrupt-stable"
rm -rf "$CORRUPT_FEED"
cp -r "$FEED_ROOT/stable" "$CORRUPT_FEED"
# A real 1.2.0 release on top of the copied feed (same publish dir as 1.1.0;
# only the vpk version metadata differs), then flip the last byte of both new
# packages so their recorded checksums no longer match.
pack_channel "RowlEditor" "stable" "1.2.0" "$WORK/publish-1.1.0" "$CORRUPT_FEED"

flip_last_byte() {
  python3 - "$1" <<'PY'
import sys
path = sys.argv[1]
with open(path, "r+b") as f:
    f.seek(-1, 2)
    last = f.read(1)
    f.seek(-1, 2)
    f.write(bytes([last[0] ^ 0xFF]))
PY
}
flip_last_byte "$CORRUPT_FEED/RowlEditor-1.2.0-stable-full.nupkg"
if [ -f "$CORRUPT_FEED/RowlEditor-1.2.0-stable-delta.nupkg" ]; then
  flip_last_byte "$CORRUPT_FEED/RowlEditor-1.2.0-stable-delta.nupkg"
fi

CORRUPT_RC=0
export ROWL_UPDATE_FEED="$CORRUPT_FEED"
run_capture "$RAW_DIR/update-corrupt.log" stable "$STABLE_APP" --update || CORRUPT_RC=$?
unset ROWL_UPDATE_FEED
CORRUPT_STATUS="$(jval "$RAW_DIR/update-corrupt.log.json" status)"
CORRUPT_ERROR_TYPE="$(jval "$RAW_DIR/update-corrupt.log.json" errorType)"
CORRUPT_ERROR="$(jval "$RAW_DIR/update-corrupt.log.json" error)"
V_STABLE_AFTER_CORRUPT="$(version_now stable "$STABLE_APP" stable-after-corrupt)"
if [ "$CORRUPT_RC" -ne 0 ] || [ "$CORRUPT_STATUS" = "error" ]; then
  CORRUPT_REJECTED="true"
else
  CORRUPT_REJECTED="false"
fi
[ "$CORRUPT_REJECTED" = "true" ] || die "bozuk paket REDDEDİLMEDİ (rc=$CORRUPT_RC, status='$CORRUPT_STATUS'); log: results/raw/update-corrupt.log"
[ "$V_STABLE_AFTER_CORRUPT" = "1.1.0" ] || die "bozuk denemesinden sonra kurulu sürüm 1.1.0 değil: '$V_STABLE_AFTER_CORRUPT'"
log "bozuk paket reddedildi ($CORRUPT_ERROR_TYPE), kurulu sürüm 1.1.0 çalışır durumda"

# Per-slot settings must exist under separate XDG_CONFIG_HOME roots.
[ -f "$SANDBOX/xdg-stable/rowl-editor/stable/settings.json" ] || die "kararlı ayar dosyası yok: sandbox/xdg-stable/rowl-editor/stable/settings.json"
[ -f "$SANDBOX/xdg-beta/rowl-editor/beta/settings.json" ] || die "beta ayar dosyası yok: sandbox/xdg-beta/rowl-editor/beta/settings.json"

# --- (g) measurements -------------------------------------------------------------
size_bytes() { stat -c%s "$1"; }
STABLE_FULL_110="$(size_bytes "$FEED_ROOT/stable/RowlEditor-1.1.0-stable-full.nupkg")"
STABLE_DELTA_110="$(size_bytes "$FEED_ROOT/stable/RowlEditor-1.1.0-stable-delta.nupkg")"
BETA_FULL_110="$(size_bytes "$FEED_ROOT/beta/RowlEditor.Beta-1.1.0-beta-full.nupkg")"
BETA_DELTA_110="$(size_bytes "$FEED_ROOT/beta/RowlEditor.Beta-1.1.0-beta-delta.nupkg")"

measure_startup() {
  # $1 channel, $2 appimage, $3 samples file. 1 warmup run discarded, 5 measured.
  local ch="$1" app="$2" out="$3"
  local i s e
  : > "$out"
  version_now "$ch" "$app" "$ch-startup-warmup" > /dev/null || true
  for i in 1 2 3 4 5; do
    s="$(date +%s%N)"
    run_capture "$RAW_DIR/startup-$ch-$i.log" "$ch" "$app" --version || true
    e="$(date +%s%N)"
    echo $(( (e - s) / 1000000 )) >> "$out"
  done
}
measure_startup stable "$STABLE_APP" "$RAW_DIR/startup-stable.samples"
measure_startup beta "$BETA_APP" "$RAW_DIR/startup-beta.samples"

export RESULTS_JSON STABLE_FULL_110 STABLE_DELTA_110 BETA_FULL_110 BETA_DELTA_110 \
  STABLE_CHECK_MS STABLE_DOWNLOAD_MS STABLE_E2E_MS \
  BETA_CHECK_MS BETA_DOWNLOAD_MS BETA_E2E_MS \
  V_BETA_AFTER_STABLE V_STABLE_AFTER_BETA V_STABLE_AFTER_CORRUPT \
  CORRUPT_REJECTED CORRUPT_STATUS CORRUPT_ERROR_TYPE CORRUPT_ERROR \
  RAW_DIR SANDBOX

python3 - <<'PY'
import datetime, json, math, os, statistics

def env_num(name):
    raw = os.environ.get(name, "")
    try:
        return float(raw)
    except (TypeError, ValueError):
        return None

def env_int(name):
    v = env_num(name)
    return None if v is None else int(v)

def stats(path):
    xs = [float(x) for x in open(path, encoding="utf-8").read().split() if x.strip()]
    ordered = sorted(xs)
    def pct(p):
        k = max(1, int(math.ceil(p / 100.0 * len(ordered)))) - 1
        return ordered[k]
    return {
        "samples_ms": xs,
        "median_ms": statistics.median(xs),
        "p99_ms": pct(99),
        "min_ms": min(xs),
        "max_ms": max(xs),
    }

raw = os.environ["RAW_DIR"]
result = {
    "tool": "update-spike",
    "spike": "K39",
    "platform": "linux-x86_64",
    "generatedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
    "warmupRunsDiscarded": 1,
    "startupMeasuredRuns": 5,
    "packagesBytes": {
        "stable": {"full_1.1.0": env_int("STABLE_FULL_110"), "delta_1.1.0": env_int("STABLE_DELTA_110")},
        "beta": {"full_1.1.0": env_int("BETA_FULL_110"), "delta_1.1.0": env_int("BETA_DELTA_110")},
    },
    "updateMs": {
        "stable": {"check": env_num("STABLE_CHECK_MS"), "download": env_num("STABLE_DOWNLOAD_MS"), "endToEndUntilVersionFlip": env_int("STABLE_E2E_MS")},
        "beta": {"check": env_num("BETA_CHECK_MS"), "download": env_num("BETA_DOWNLOAD_MS"), "endToEndUntilVersionFlip": env_int("BETA_E2E_MS")},
    },
    "startupAfterUpdate": {
        "stable": stats(os.path.join(raw, "startup-stable.samples")),
        "beta": stats(os.path.join(raw, "startup-beta.samples")),
    },
    "slots": {
        "stableVersionAfterAll": os.environ.get("V_STABLE_AFTER_BETA", ""),
        "betaVersionAfterStableUpdate": os.environ.get("V_BETA_AFTER_STABLE", ""),
        "isolationVerified": os.environ.get("V_BETA_AFTER_STABLE") == "1.0.0" and os.environ.get("V_STABLE_AFTER_BETA") == "1.1.0",
        "configDirs": {
            "stable": os.path.join(os.environ.get("SANDBOX", ""), "xdg-stable", "rowl-editor", "stable"),
            "beta": os.path.join(os.environ.get("SANDBOX", ""), "xdg-beta", "rowl-editor", "beta"),
        },
    },
    "corruptTest": {
        "rejected": os.environ.get("CORRUPT_REJECTED") == "true",
        "status": os.environ.get("CORRUPT_STATUS", ""),
        "errorType": os.environ.get("CORRUPT_ERROR_TYPE", ""),
        "error": os.environ.get("CORRUPT_ERROR", ""),
        "installedVersionAfter": os.environ.get("V_STABLE_AFTER_CORRUPT", ""),
    },
}
with open(os.environ["RESULTS_JSON"], "w", encoding="utf-8") as f:
    json.dump(result, f, indent=2, ensure_ascii=False)
    f.write("\n")
print(json.dumps(result, indent=2, ensure_ascii=False))
PY

log "sonuç yazıldı: $RESULTS_JSON"

#!/usr/bin/env bash
# Local gate, no CI needed. Runs every step, reports all failures, exits 1 if any failed.
# A missing tool is a failure, never a skip.
cd "$(dirname "$0")" || exit 1
failed=()
step() {
  local name=$1 log start=$SECONDS
  shift
  log=$(mktemp)
  if "$@" >"$log" 2>&1; then
    printf 'ok    %-26s %3ds\n' "$name" $((SECONDS - start))
  else
    printf 'FAIL  %-26s %3ds\n' "$name" $((SECONDS - start))
    cat "$log"
    failed+=("$name")
  fi
  rm -f "$log"
}
# Converts every old sample and lets the bot play it to every end in the real engine.
play_samples() {
  local dir name
  dir=$(mktemp -d) || return 1
  for name in first_light second_signal kayip_tablo; do
    cargo run --locked -q -p rowl-convert -- "../samples/$name" "$dir/$name" &&
      cargo run --locked -q -p rowl-storybot -- "$dir/$name" || { rm -rf "$dir"; return 1; }
  done
  rm -rf "$dir"
  # What new projects begin with, and the sample game that one can begin with as well. Their words are not filled in, which the engine does not mind.
  for name in templates/*/ samples/frequency; do
    case $name in
      templates/door-known/ | templates/repair/ | templates/look/ | templates/map/ | templates/big/ | templates/dice/ | templates/mend/ | templates/trace/ | \
        templates/harbour-mod/ | templates/harbour-code/) ;;
      *)
        dir=$(mktemp -d) || return 1
        cp -r "$name/." "$dir" && name_variables "$dir" && cargo run --locked -q -p rowl-storybot -- "$dir" || { echo "$name"; rm -rf "$dir"; return 1; }
        rm -rf "$dir"
        ;;
    esac
  done
  # This one is laid over another, as the editor does it.
  dir=$(mktemp -d) || return 1
  cp -r templates/door/. "$dir" && cp -r templates/door-known/. "$dir" && mkdir -p "$dir/assets" && cp -r templates/choice/assets/. "$dir/assets" && name_variables "$dir" &&
    cargo run --locked -q -p rowl-storybot -- "$dir" || { rm -rf "$dir"; return 1; }
  rm -rf "$dir"
  # What the mods of lessons change is checked in the game that they change.
  for name in harbour-mod harbour-code; do
    dir=$(mktemp -d) || return 1
    cp -r templates/harbour/. "$dir" && cp -r "templates/$name/." "$dir" && name_variables "$dir" &&
      cargo run --locked -q -p rowl-storybot -- "$dir" || { echo "templates/$name"; rm -rf "$dir"; return 1; }
    rm -rf "$dir"
  done
  check_unfinished repair "bot.never_open bot.unreachable story.bad_condition story.dead_link story.no_way_on " &&
    check_unfinished look "bot.unreachable bot.unreachable " &&
    check_unfinished map "bot.unreachable " &&
    check_unfinished big "bot.unreachable " &&
    check_unfinished dice "bot.unreachable " &&
    check_unfinished trace "bot.unreachable " &&
    check_unfinished mend "story.script_failed story.script_failed "
}
# Variables need a name that is one; the editor fills the words in.
name_variables() {
  local name
  # A script is called what the words say; here it keeps the name that its file has.
  LC_ALL=C find "$1" -name '*.json' -exec sed -i -E 's#"@(Template\.[A-Za-z]+\.[A-Za-z]+\.File)"#"asset:scripts/\1.luau"#g' {} + || return 1
  [ -f "$1/variables.json" ] || return 0
  for name in $(LC_ALL=C grep -oE '"name": "@Template\.[A-Za-z]+\.[A-Za-z]+"' "$1/variables.json" | LC_ALL=C grep -oE '[A-Za-z]+\.[A-Za-z]+"' | tr -d '"'); do
    LC_ALL=C find "$1" \( -name '*.json' -o -name '*.luau' \) -exec sed -i "s/@Template\.${name/./\\.}\b/${name/./_}/g" {} + || return 1
  done
}
# The projects of some lessons are broken or unfinished on purpose, and whoever takes them puts that right: these mistakes are in them, and no others.
check_unfinished() {
  local name=$1 wanted=$2 report found dir
  dir=$(mktemp -d) || return 1
  cp -r "templates/$name/." "$dir" && name_variables "$dir"
  report=$(cargo run --locked -q -p rowl-storybot -- "$dir")
  rm -rf "$dir"
  found=$(LC_ALL=C grep -oE '^- `[a-z_.]+`' <<<"$report" | tr -d ' `-' | LC_ALL=C sort | tr '\n' ' ')
  [ "$found" = "$wanted" ] || {
    echo "$report"
    echo "templates/$name: other mistakes than the lesson is about: $found"
    return 1
  }
}
# The plugin of the sample mod is what its source says.
check_plugin() {
  local file
  file=$(mktemp --suffix .wasm) || return 1
  samples/signal/plugin/build.sh "$file" && cmp "$file" samples/signal/mod/assets/plugins/morse.wasm
  local result=$?
  rm -f "$file"
  return $result
}
# The editor with the engine it runs on; its packages are those of the lock files.
test_editor() {
  (cd editor && DOTNET_CLI_TELEMETRY_OPTOUT=1 TESTINGPLATFORM_TELEMETRY_OPTOUT=1 \
    dotnet test --solution Rowl.Editor.slnx -p:RestoreLockedMode=true)
}
portable=(-p rowl-platform -p rowl-util -p rowl-telemetry -p rowl-schema -p rowl-scene -p rowl-module -p rowl-story -p rowl-save -p rowl-vfs -p rowl-runtime)
step lock   cargo metadata --locked --format-version 1
step fmt    cargo fmt --all --check
step layers cargo xtask check-layers
step api    cargo xtask check-api
step bindings cargo xtask bindings --check
step clippy cargo clippy --locked --workspace --all-targets -- -D warnings
step encoder cargo test --locked -p rowl-basis --features encoder
step test   cargo test --locked --workspace
step samples play_samples
step plugin check_plugin
step editor test_editor
for t in wasm32-unknown-unknown x86_64-pc-windows-msvc aarch64-linux-android aarch64-apple-darwin; do
  # Crates that build C code need an SDK of the target; they are checked on real devices instead.
  step "${t%%-unknown*}" cargo clippy --locked --target "$t" "${portable[@]}" -- -D warnings
done
# The whole engine for browsers, with its C++ parts.
check_web() {
  (source apps/rowl-player-web/env.sh &&
    cargo clippy --locked --target wasm32-unknown-unknown -p rowl-player-web -- -D warnings)
}
step web    check_web
step deny   cargo deny --locked check
if ((${#failed[@]})); then
  echo "check: FAILED (${failed[*]})"
  exit 1
fi
echo "check: ok"

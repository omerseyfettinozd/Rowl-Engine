#!/usr/bin/env bash
# Her ECS için: yalnız o kütüphaneyi kullanan en küçük program; temiz --release derleme süresi ve ikili boyutu.
# Kullanım: scripts/buildtime.sh > results/buildtime.md   (çıktı: Markdown tablo)
set -euo pipefail
export LC_ALL=C
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
declare -A DEP=(
  [bevy_ecs]='bevy_ecs = { version = "=0.20.1", default-features = false, features = ["std"] }'
  [hecs]='hecs = "=0.11.2"'
  [flecs_ecs]='flecs_ecs = "=0.2.2"'
)
declare -A SRC=(
  [bevy_ecs]='use bevy_ecs::prelude::*; #[derive(Component)] struct P(f32); fn main(){ let mut w=World::new(); w.spawn(P(1.0)); let mut q=w.query::<&P>(); println!("{}", q.iter(&w).count()); }'
  [hecs]='struct P(f32); fn main(){ let mut w=hecs::World::new(); w.spawn((P(1.0),)); println!("{}", w.query::<&P>().iter().count()); }'
  [flecs_ecs]='use flecs_ecs::prelude::*; #[derive(Component)] struct P(f32); fn main(){ let w=World::new(); w.entity().set(P(1.0)); println!("{}", w.count(P::id())); }'
)
echo "| ECS | temiz derleme (sn, 3 koşu ortanca) | ikili boyutu (KB, strip) | bağımlılık sayısı |"
echo "|---|---|---|---|"
for k in bevy_ecs hecs flecs_ecs; do
  d="$T/$k"; mkdir -p "$d/src"
  printf '[package]\nname = "b-%s"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n%s\n\n[profile.release]\nstrip = true\n' "${k//_/-}" "${DEP[$k]}" > "$d/Cargo.toml"
  echo "${SRC[$k]}" > "$d/src/main.rs"
  (cd "$d" && cargo fetch -q)
  times=()
  for i in 1 2 3; do
    rm -rf "$d/target"
    s=$(date +%s.%N); (cd "$d" && cargo build --release -q 2>/dev/null); e=$(date +%s.%N)
    times+=("$(python3 -c "print($e - $s)")")
  done
  med=$(printf '%s\n' "${times[@]}" | sort -n | sed -n 2p)
  size=$(( $(stat -c %s "$d/target/release/b-${k//_/-}") / 1024 ))
  deps=$(cd "$d" && cargo tree -e normal --prefix none -q | sort -u | wc -l)
  printf '| %s | %.1f | %s | %s |\n' "$k" "$med" "$size" "$deps"
done
echo
echo "Makine: $(lscpu | sed -n 's/^Model name: *//p' | head -1), $(nproc) çekirdek; $(rustc --version)"

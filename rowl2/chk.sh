#!/bin/bash
# Quick check of some crates while working: ./chk.sh rowl-story rowl-save
# (format, clippy, tests; only what went wrong is printed). The full gate is check.sh.
a=(); for c in "$@"; do a+=(-p "$c"); done
cargo fmt "${a[@]}"
cargo clippy "${a[@]}" --all-targets -- -D warnings 2>&1 | grep -A14 -E '^(error|warning)' | head -80
cargo test "${a[@]}" 2>&1 | grep -E -A12 'panicked|^error|FAILED|test result: .* [1-9][0-9]* passed' | grep -v '^$\|running 0\| 0 passed\|Doc-tests' | cut -c1-500 | head -120

#!/usr/bin/env bash
# Resmî Basis Universal açıcısının kaynağını (Apache-2.0) sabit commit'ten gen/ altına indirir.
set -euo pipefail
cd "$(dirname "$0")/.."; mkdir -p gen; [ -d gen/basis_universal ] || git clone -q --filter=blob:none --sparse https://github.com/BinomialLLC/basis_universal gen/basis_universal
cd gen/basis_universal; git sparse-checkout set transcoder zstd; git checkout -q c9891ef68870d5e9e46b4ba73a9d7be960e2a019 # v2_50_final_snapshot

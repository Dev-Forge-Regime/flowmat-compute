#!/usr/bin/env bash
# Builds the flow kernel's WebAssembly module, the one FlowMat's editor ships. The module also carries the condition
# language's exports (check, evaluate), since it links that crate in. Paths are remapped, so the same source and
# toolchain give the same bytes on any machine and in any checkout directory.
#
#   wasm/build.sh                 writes dist/flowmat_flow_kernel.wasm at the repository root
#   wasm/build.sh --check FILE    copies nothing and fails when FILE is not what this source builds
#
# FlowMat's compute.yml runs the --check form against its committed module
# (flowmat_frontend/src/shared/wasm/flowmat_flow_kernel.wasm).
set -euo pipefail

CRATE=$(cd "$(dirname "$0")/.." && pwd)
COMPUTE=$(cd "$CRATE/.." && pwd)
OUT="$COMPUTE/dist/flowmat_flow_kernel.wasm"
CARGO_DIR=${CARGO_HOME:-$HOME/.cargo}
# The repository root is one Cargo workspace, so both crates' paths are hashed relative to it; the remaps keep absolute
# paths out of the module's panic locations. /compute is the name the module was first built under in FlowMat, so the
# bytes stay the same as before the move.
export RUSTFLAGS="--remap-path-prefix=$CARGO_DIR=/cargo --remap-path-prefix=$COMPUTE=/compute"

cd "$CRATE"
cargo build --locked --release --lib --target wasm32-unknown-unknown
BUILT="$COMPUTE/target/wasm32-unknown-unknown/release/flowmat_flow_kernel.wasm"

if [ "${1:-}" = "--check" ]; then
  COMMITTED=${2:?usage: wasm/build.sh --check FILE}
  if ! cmp -s "$BUILT" "$COMMITTED"; then
    echo "$COMMITTED is not what this source builds." >&2
    exit 1
  fi
  echo "$COMMITTED matches the source ($(wc -c < "$BUILT") bytes, $(gzip -9c "$BUILT" | wc -c) gzipped)"
else
  mkdir -p "$(dirname "$OUT")"
  cp "$BUILT" "$OUT"
  echo "Wrote $OUT ($(wc -c < "$OUT") bytes, $(gzip -9c "$OUT" | wc -c) gzipped, sha256 $(sha256sum "$OUT" | cut -d' ' -f1))"
fi

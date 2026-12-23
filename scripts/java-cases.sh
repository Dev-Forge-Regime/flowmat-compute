#!/usr/bin/env bash
# Writes random inputs with this side's answers for FlowMat's Java to answer too: flows.jsonl, times.jsonl,
# decimals.jsonl and conditions.jsonl, one JSON object a line. The same seed and count give the same files.
#
#   scripts/java-cases.sh OUT_DIR [SEED] [COUNT]
#   JAVA_CASES_FAR=1 scripts/java-cases.sh ...    also numbers such as 1e999999999 (flow-kernel/README.md lists how
#                                                 the two sides differ there)
#
# Then, in FlowMat: ./gradlew test --tests '*KernelRandomCases*Test' -Dkernel.cases=OUT_DIR
set -euo pipefail
OUT=${1:?usage: scripts/java-cases.sh OUT_DIR [SEED] [COUNT]}
mkdir -p "$OUT"
export JAVA_CASES_DIR=$(cd "$OUT" && pwd) JAVA_CASES_SEED=${2:-1} JAVA_CASES_COUNT=${3:-5000}
cd "$(dirname "$0")/.."
cargo test --locked --release --quiet --workspace \
  --test flow_properties --test decimal_properties --test properties -- --ignored write_java_cases >&2
wc -l "$JAVA_CASES_DIR"/*.jsonl

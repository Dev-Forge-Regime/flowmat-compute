#!/usr/bin/env bash
# Times the condition language and the flow check on this version's fixtures and prints one row for BENCHMARKS.md
# (FlowMat docs/operations/performance-baseline.md §8). Run it three times on the same machine and record the range.
#
#   scripts/bench.sh
#
# Rows compare only with rows from the same machine. Needs the Rust toolchain of rust-toolchain.toml and Node.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT

(cd "$ROOT/condition-expression" && cargo run --locked --release -q --example bench > "$OUT/condition.json")
(cd "$ROOT/flow-kernel" && cargo run --locked --release -q --example bench > "$OUT/flow.json")

CPU=$(sed -n 's/^model name[[:space:]]*: //p' /proc/cpuinfo 2>/dev/null | head -1)
MACHINE="${CPU:-unknown CPU}, $(nproc) cores, $(uname -sr)"
RUSTC=$(cd "$ROOT/flow-kernel" && rustc -V | cut -d' ' -f2)
COMPUTE=$(git -C "$ROOT" rev-parse --short HEAD)
DIRTY=$(git -C "$ROOT" status --porcelain -- condition-expression flow-kernel | grep -q . && echo '+changes' || true)
FIXTURES=$(sed -n 's/^commit: //p' "$ROOT/FIXTURES_SOURCE" | cut -c1-7)

node - "$OUT/condition.json" "$OUT/flow.json" "$(date -u +%F)" "$COMPUTE$DIRTY" "$FIXTURES" "$MACHINE" "$RUSTC" <<'NODE'
const { readFileSync } = require('node:fs')
const [conditionFile, flowFile, date, compute, fixtures, machine, rustc] = process.argv.slice(2)
const [condition, flow] = [conditionFile, flowFile].map((file) => JSON.parse(readFileSync(file, 'utf8')))
const micros = (nanos) => (nanos / 1000).toFixed(1)
console.log(`${condition.sources} sources, ${condition.evaluations} evaluations; ${flow.graphs} graphs, ${flow.checks} checks`)
console.log('| 날짜 | compute | 고정 입력 | 조건식 컴파일 ns/원문 | 조건식 평가 ns/번 | 흐름 검사 중앙값 µs | 흐름 검사 p95 µs | 기계 | rustc | 메모 |')
console.log(`| ${date} | \`${compute}\` | \`${fixtures}\` | ${condition.compileNanosPerSource.toFixed(0)} | ${condition.evaluateNanosPerEvaluation.toFixed(1)} | ${micros(flow.medianNanos)} | ${micros(flow.p95Nanos)} | ${machine} | ${rustc} | |`)
NODE

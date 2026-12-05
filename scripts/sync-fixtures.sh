#!/usr/bin/env bash
# Copies the shared fixtures from a FlowMat checkout (where Java writes them) and records which commit they came from.
#
#   scripts/sync-fixtures.sh /path/to/FlowMat
#
# Run it when FlowMat's fixtures change, then cargo test both crates. Do not edit the fixtures here by hand.
set -euo pipefail
FLOWMAT=$(cd "${1:?usage: scripts/sync-fixtures.sh /path/to/FlowMat}" && pwd)
ROOT=$(cd "$(dirname "$0")/.." && pwd)
for crate in condition-expression flow-kernel; do
  rm -rf "$ROOT/$crate/fixtures"
  cp -R "$FLOWMAT/compute/$crate/fixtures" "$ROOT/$crate/fixtures"
done
COMMIT=$(git -C "$FLOWMAT" rev-parse HEAD)
sed -i.bak -E "s/^commit: .*/commit: $COMMIT/" "$ROOT/FIXTURES_SOURCE" && rm -f "$ROOT/FIXTURES_SOURCE.bak"
echo "Fixtures copied from Dev-Forge-Regime/FlowMat $COMMIT"

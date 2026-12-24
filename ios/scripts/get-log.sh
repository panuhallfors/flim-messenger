#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# On the Mac: copies the log of Flim in the booted simulator to
# ios/build/flim.log, the oldest day first. It works whether or not Flim is
# linked (decision 019).
set -euo pipefail

command -v xcrun > /dev/null || { echo "Missing: xcrun. Run this on the Mac." >&2; exit 1; }

ios="$(cd "$(dirname "$0")/.." && pwd)"
if ! container="$(xcrun simctl get_app_container booted me.flim group.me.flim)"; then
  echo "No log: boot a simulator that has Flim installed." >&2
  exit 1
fi

shopt -s nullglob
days=("$container"/Flim/logs/day-*.log)
if [ ${#days[@]} -eq 0 ]; then
  echo "No log yet: start Flim in the simulator first." >&2
  exit 1
fi

mkdir -p "$ios/build"
cat "${days[@]}" > "$ios/build/flim.log"
echo "Wrote $ios/build/flim.log"

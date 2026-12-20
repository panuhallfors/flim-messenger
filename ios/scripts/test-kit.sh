#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# In the container: builds and tests FlimKit against the real core, with the
# build output outside the checkout (the Mac uses the same one).
# Usage: test-kit.sh [swift test arguments]
set -euo pipefail

ios="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$ios/../core/target}"
"$ios/scripts/make-bindings.sh"
cd "$ios/FlimKit"
export FLIM_CORE_LIB_DIR="$target/debug"
exec swift test --scratch-path "${SWIFT_SCRATCH_PATH:-$HOME/.cache/swift-build}" "$@"

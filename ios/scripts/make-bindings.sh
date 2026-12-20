#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Makes the Swift interface to the core (FlimKit's generated sources, not kept
# in git). Run it after the core's interface changes. On the Mac
# `build-core.sh` calls it; in the container run it as it is.
set -euo pipefail

ios="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ios/../core"
target="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --locked -p flim-core
case "$(uname)" in
  Darwin) library="$target/debug/libflim_core.dylib" ;;
  *) library="$target/debug/libflim_core.so" ;;
esac

out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
cargo run --locked -q -p uniffi-bindgen -- generate \
  --library "$library" --language swift --no-format --out-dir "$out"

sources="$ios/FlimKit/Sources"
mkdir -p "$sources/flim_coreFFI/include" "$sources/FlimCoreBindings"
cp "$out/flim_coreFFI.h" "$sources/flim_coreFFI/include/flim_coreFFI.h"
cp "$out/flim_core.swift" "$sources/FlimCoreBindings/flim_core.swift"
# SwiftPM makes the module map for a C target; a target needs one source file.
printf '// Copyright 2026 Panu Hällfors\n// SPDX-License-Identifier: AGPL-3.0-only\n' > "$sources/flim_coreFFI/empty.c"

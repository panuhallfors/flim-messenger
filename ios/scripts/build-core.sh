#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# On the Mac: builds the core for the iPhone and the simulator, and the Swift
# interface to it. Run before `xcodegen generate`, and after the core changes.
set -euo pipefail

for tool in rustup protoc cmake xcodebuild; do
  command -v "$tool" > /dev/null || {
    echo "Missing: $tool. See ios/README.md (brew install xcodegen protobuf cmake)." >&2
    exit 1
  }
done

ios="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ios/../core"
target="${CARGO_TARGET_DIR:-$PWD/target}"
export IPHONEOS_DEPLOYMENT_TARGET=26.0

for triple in aarch64-apple-ios aarch64-apple-ios-sim; do
  rustup target add "$triple"
  cargo rustc --locked --release -p flim-core --target "$triple" --crate-type staticlib
done

# The Swift interface is made into the FlimKit package, where the app takes it from.
"$ios/scripts/make-bindings.sh"

# The package has the C header and its module, so the library carries none.
rm -rf "$ios/build/FlimCore.xcframework"
xcodebuild -create-xcframework \
  -library "$target/aarch64-apple-ios/release/libflim_core.a" \
  -library "$target/aarch64-apple-ios-sim/release/libflim_core.a" \
  -output "$ios/build/FlimCore.xcframework"

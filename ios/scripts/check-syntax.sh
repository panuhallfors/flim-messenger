#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# In the container: parses every Swift file of the app and the extension.
# SwiftUI and UIKit cannot be compiled here, so this only finds syntax errors.
# The compiler on the Mac finds the rest.
set -euo pipefail

ios="$(cd "$(dirname "$0")/.." && pwd)"
failed=0
while IFS= read -r file; do
  if ! swiftc -parse "$file" 2> /tmp/flim-parse.txt; then
    echo "--- $file"
    cat /tmp/flim-parse.txt
    failed=1
  fi
done < <(find "$ios/Flim" "$ios/NotificationService" "$ios/Shared" "$ios/FlimSnapshotTests" -name '*.swift' | sort)
[ "$failed" = 0 ] && echo "Syntax ok."
exit "$failed"

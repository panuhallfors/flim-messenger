#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# On the Mac: builds, signs and checks a release (decisions 004 and 030).
#
#   scripts/release.sh adhoc       an ad hoc build for the registered testers
#   scripts/release.sh appstore    an App Store build, checked and then left alone
#
# Nothing here uploads to Apple. The App Store build is made and checked for
# every release so that the route does not break unnoticed, and then the
# script stops. `licensing/check.sh` shows whether the lock is open; uploading
# needs the lock open and a person choosing to do it with Xcode or Transporter.
# The ad hoc files go to the private address in `release.local.env`, which is
# not in the repository (decision 004).
set -euo pipefail

route="${1:-}"
[ "$route" = adhoc ] || [ "$route" = appstore ] || { echo "Usage: $0 adhoc|appstore" >&2; exit 2; }

ios="$(cd "$(dirname "$0")/.." && pwd)"
repo="$(cd "$ios/.." && pwd)"
out="${FLIM_RELEASE_DIR:-$HOME/Library/Caches/flim-release}/$route"
rm -rf "$out"
mkdir -p "$out"

# One source and version for both routes: the tag must match.
version="$(sed -n 's/^ *MARKETING_VERSION: "\(.*\)"/\1/p' "$ios/project.yml")"
if ! git -C "$repo" describe --exact-match --tags HEAD 2>/dev/null | grep -qx "v$version"; then
  echo "HEAD is not tagged v$version. A release matches a tag in the public repository." >&2
  exit 1
fi
[ -z "$(git -C "$repo" status --porcelain)" ] || { echo "The working tree is not clean." >&2; exit 1; }

"$ios/scripts/build-core.sh"
(cd "$ios" && xcodegen generate)

method=ad-hoc
[ "$route" = appstore ] && method=app-store-connect
cat > "$out/ExportOptions.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>$method</string>
  <key>signingStyle</key><string>automatic</string>
  <key>destination</key><string>export</string>
</dict></plist>
PLIST

xcodebuild archive -project "$ios/Flim.xcodeproj" -scheme Flim -configuration Release \
  -destination 'generic/platform=iOS' -archivePath "$out/Flim.xcarchive" -allowProvisioningUpdates
xcodebuild -exportArchive -archivePath "$out/Flim.xcarchive" -exportPath "$out/export" \
  -exportOptionsPlist "$out/ExportOptions.plist" -allowProvisioningUpdates

ipa="$(ls "$out"/export/*.ipa)"
echo "Built and signed: $ipa"

if [ "$route" = appstore ]; then
  if "$repo/licensing/check.sh"; then
    echo "The lock is open. Uploading is still a choice for a person to make; this script does not do it."
  else
    echo "The lock is closed: nothing may be uploaded to Apple. The build was only made and checked."
  fi
  exit 0
fi

# Ad hoc: the install page and the build go to the private address, never to this repository or website/.
env_file="$ios/release.local.env"
[ -f "$env_file" ] || { echo "No $env_file: the ad hoc build was made but not uploaded." >&2; exit 0; }
echo "The ad hoc build is made and signed. Uploading it to the private address and updating the version file (decisions 003 and 004) is done by hand until step 4 on the Mac settles how."

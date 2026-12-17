#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Runs the helper on a throwaway server, so that the proof app on a phone can
# reach it (decision 008). Plain http, no TLS, no logging: for a test with a
# test account only. Delete the server afterwards. Needs ssh and rsync here,
# and a Debian or Ubuntu server. The account there needs cc, curl and cmake
# already installed; this script does not install them.
#
#   ./run-temporary.sh USER@SERVER
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 USER@SERVER"; exit 2; }
server="$1"
here="$(cd "$(dirname "$0")" && pwd)"
certs="$here/../../core/vendor/libsignal-service-rs/certs"

# Paths without a leading slash are the remote account's home.
ssh "$server" 'bash -s' <<'REMOTE'
set -euo pipefail
missing=
for tool in cc curl cmake; do
  command -v "$tool" >/dev/null || missing="$missing $tool"
done
if [ -n "$missing" ]; then
  echo "This server is missing:$missing" >&2
  exit 1
fi
mkdir -p flim/servers flim/core/vendor/libsignal-service-rs
REMOTE

# The helper embeds Signal's root certificates from this relative path.
rsync -a --delete --exclude target "$here/" "$server:flim/servers/link-helper/"
rsync -a --delete "$certs/" "$server:flim/core/vendor/libsignal-service-rs/certs/"

ssh "$server" 'bash -s' <<'REMOTE'
set -euo pipefail
[ -x "$HOME/.cargo/bin/cargo" ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
cd "$HOME/flim/servers/link-helper"
"$HOME/.cargo/bin/cargo" build --release --locked
pkill -x link-helper || true
LISTEN=0.0.0.0:8787 nohup target/release/link-helper > /dev/null 2>&1 &
sleep 1
pgrep -x link-helper > /dev/null && echo "link-helper is running"
REMOTE

echo "Type this address into the app: http://${server#*@}:8787"
echo "If the phone cannot reach it, open port 8787 in the server's firewall."

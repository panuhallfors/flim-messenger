#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Runs the helper on a throwaway server, so that the proof app on a phone can
# reach it (decision 008). Plain http, no TLS, no logging: for a test with a
# test account only. Delete the server afterwards. Needs ssh and rsync here,
# and a Debian or Ubuntu server.
#
#   ./run-temporary.sh root@SERVER
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 root@SERVER"; exit 2; }
server="$1"
here="$(cd "$(dirname "$0")" && pwd)"
certs="$here/../../core/vendor/libsignal-service-rs/certs"

# The helper embeds Signal's root certificates from this relative path.
ssh "$server" 'mkdir -p /root/flim/servers /root/flim/core/vendor/libsignal-service-rs'
rsync -a --delete --exclude target "$here/" "$server:/root/flim/servers/link-helper/"
rsync -a --delete "$certs/" "$server:/root/flim/core/vendor/libsignal-service-rs/certs/"

ssh "$server" 'bash -s' <<'REMOTE'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
command -v cc >/dev/null || { apt-get update -qq; apt-get install -y -qq build-essential curl; }
[ -x "$HOME/.cargo/bin/cargo" ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
cd /root/flim/servers/link-helper
"$HOME/.cargo/bin/cargo" build --release --locked
pkill -x link-helper || true
LISTEN=0.0.0.0:8787 nohup target/release/link-helper > /dev/null 2>&1 &
sleep 1
pgrep -x link-helper > /dev/null && echo "link-helper is running"
REMOTE

echo "Type this address into the app: http://${server#*@}:8787"
echo "If the phone cannot reach it, open port 8787 in the server's firewall."

#!/usr/bin/env bash
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Does Signal answer a linking connection from this address (decision 008)?
# Needs only curl there. Sends no account or key.
#
#   ./check-signal.sh                  from this machine
#   ./check-signal.sh root@SERVER      from a server, over ssh
set -euo pipefail

certs="$(cd "$(dirname "$0")" && pwd)/../../core/vendor/libsignal-service-rs/certs"

# Reads Signal's root certificates on stdin.
check='
  ca=$(mktemp); reply=$(mktemp); trap "rm -f $ca $reply" EXIT
  cat > "$ca"
  status=$(curl --http1.1 --no-progress-meter --max-time 10 --cacert "$ca" -o "$reply" -w "%{http_code}" \
    -A "Flim/0.1.0 (link check)" \
    -H "Connection: Upgrade" -H "Upgrade: websocket" \
    -H "Sec-WebSocket-Version: 13" -H "Sec-WebSocket-Key: $(head -c 16 /dev/urandom | base64)" \
    https://chat.signal.org/v1/websocket/provisioning/ 2>/dev/null || true)
  bytes=$(wc -c < "$reply" | tr -d " ")
  if [ "$status" = 101 ] && [ "$bytes" -gt 0 ]; then
    echo "OK: Signal opened the connection and sent $bytes bytes"
  else
    echo "FAILED: HTTP status $status, $bytes bytes"; exit 1
  fi
'

if [ $# -gt 0 ]; then
  cat "$certs"/*.pem | ssh "$1" "bash -c $(printf '%q' "$check")"
else
  cat "$certs"/*.pem | bash -c "$check"
fi

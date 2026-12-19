#!/bin/sh
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Decision 007: the check passes on this repository's infrastructure and fails
# on manifests made to break it.

set -eu
here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

"$here/no-history.sh" "$here/.." || { echo "the real infrastructure was refused"; exit 1; }

n=0
refuse() {
  n=$((n + 1))
  mkdir "$scratch/$n"
  printf '%s\n' "$1" > "$scratch/$n/broken.tf"
  if "$here/no-history.sh" "$scratch/$n" > /dev/null; then
    echo "not refused: $1"
    exit 1
  fi
}

refuse 'resource "x" "y" { access_log = true }'
refuse 'metadata { annotations = { "service.beta/access-log" = "on" } }'
refuse 'env = { OTEL_EXPORTER = "x" }'
refuse 'labels = { per_request = "x" }'
refuse 'labels = { token = random_id.x.hex }'
refuse 'resource "upcloud_logging_sink" "x" {}'
refuse 'log_level = "debug"'

echo "ok: $n broken manifests refused"

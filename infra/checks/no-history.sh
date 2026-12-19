#!/bin/sh
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Decision 007: nothing in the deployment may record who pinged whom, who
# linked a device, or when. This fails if a manifest turns on access logs,
# request tracing, or a label that is made per request. Run it on a folder; it
# is run on infra/ in CI and on a broken fixture by `checks/test.sh`.
#
# It reads configuration only, never a Secret that holds values.

set -eu

folder="${1:?usage: no-history.sh <folder>}"
found=0

# Each line: a pattern that turns history on, and why.
check() {
  pattern="$1"
  reason="$2"
  matches=$(grep -rniE --include='*.tf' --include='*.yaml' --include='*.yml' --include='*.json' --include='*.hcl' \
    --exclude='*.example.yaml' -e "$pattern" "$folder" || true)
  if [ -n "$matches" ]; then
    echo "FAIL: $reason"
    echo "$matches"
    found=1
  fi
}

check 'access[_-]?log' 'an access log is turned on'
check 'log[_-]?format|log[_-]?level[[:space:]]*[:=][[:space:]]*"?(debug|trace)' 'request details are logged'
check 'request[_-]?(id|tracing|trace)|tracing|opentelemetry|otel|jaeger|zipkin' 'requests are traced'
check 'x-forwarded-for[^"]*(label|annotation)|source[_-]?ip[[:space:]]*[:=]|client[_-]?ip[[:space:]]*[:=]' 'a client address is recorded or labelled'
check 'labels?[[:space:]]*[:=][^#]*(token|session|address|ip|per[_-]?request)' 'a label is made per token, session, address or request'
check 'upcloud_logging|logging[_-]?(sink|destination)|log[_-]?forward|fluent|loki|promtail' 'logs are shipped somewhere'

exit "$found"

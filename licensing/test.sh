#!/bin/sh
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Decision 030: the lock is closed now, and it opens only when every permission
# is given with who, when and where it is kept.

set -eu
here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

if "$here/check.sh" > /dev/null; then echo "the lock is open, and should be closed"; exit 1; fi

# One given, the rest not: still closed.
node -e '
const l = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
l.permissions[0] = { ...l.permissions[0], given: true, by: "x", on: "2027-01-01", kept_at: "y" };
require("fs").writeFileSync(process.argv[2], JSON.stringify(l));
' "$here/permissions.json" "$scratch/one.json"
if "$here/check.sh" "$scratch/one.json" > /dev/null; then echo "open with one permission"; exit 1; fi

# All given: open. Given without who or when: closed.
node -e '
const l = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
l.permissions = l.permissions.map((p) => ({ ...p, given: true, by: "x", on: "2027-01-01", kept_at: "y" }));
require("fs").writeFileSync(process.argv[2], JSON.stringify(l));
l.permissions[1].by = null;
require("fs").writeFileSync(process.argv[3], JSON.stringify(l));
' "$here/permissions.json" "$scratch/all.json" "$scratch/nobody.json"
"$here/check.sh" "$scratch/all.json" > /dev/null || { echo "closed with everything given"; exit 1; }
if "$here/check.sh" "$scratch/nobody.json" > /dev/null; then echo "open without who gave it"; exit 1; fi

echo "ok: the lock is closed, and opens only when everything is given"

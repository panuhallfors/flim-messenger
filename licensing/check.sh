#!/bin/sh
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# The lock of decision 030: succeeds only if every permission in
# permissions.json has been given and says who gave it and when. Prints what is
# missing. Run it with a path to use another list (the test does).

set -eu
list="${1:-$(dirname "$0")/permissions.json}"

node -e '
const list = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")).permissions;
const missing = list.filter((p) => !(p.given === true && p.by && p.on && p.kept_at));
for (const p of missing) console.log("missing: " + p.id + " (" + p.whose + ")");
process.exit(missing.length === 0 && list.length > 0 ? 0 : 1);
' "$list"

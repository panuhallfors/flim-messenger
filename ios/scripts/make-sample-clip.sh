#!/bin/sh
# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Makes the short sample recording that setup checks a transcription method
# with (decision 024). Run on the Mac, where `say` and `afconvert` exist.
# The clip says an invented sentence: it holds no real voice message.
set -eu
cd "$(dirname "$0")/.."
mkdir -p Flim/Resources
say -v Samantha -o /tmp/flim-sample.aiff "Hi, it's me. Dinner is at seven on Friday. Could you bring some bread, and tell Anna that she is welcome too?"
afconvert -f mp4f -d aac -b 32000 /tmp/flim-sample.aiff Flim/Resources/sample.m4a
rm /tmp/flim-sample.aiff
echo "Wrote Flim/Resources/sample.m4a"

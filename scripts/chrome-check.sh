#!/usr/bin/env bash
# The golden documents against Chrome's own rendering of the same trees as
# HTML, styled by the pinned Tailwind: within the tolerance
# html_rasters_match_the_goldens states. Then the element at each point of a
# grid over them, against Chrome's own answer.
#
# Needs Node, and Chrome or Chromium (CHROME overrides where it is).
set -euo pipefail
cd "$(dirname "$0")/.."

export CHROME=${CHROME:-$(command -v google-chrome || command -v chromium || command -v chromium-browser || true)}
[ -n "$CHROME" ] || { echo "no Chrome or Chromium (or set CHROME)" >&2; exit 1; }
[ -d scripts/tailwind/node_modules ] || (cd scripts/tailwind && npm ci --silent)

cargo test -q -p otf-typeset --test golden html_documents
rasters=$PWD/target/tmp/html-rasters
rm -rf "$rasters" && mkdir -p "$rasters"
node scripts/chrome/render.mjs target/tmp/html-goldens "$rasters"
OTF_HTML_RASTERS=$rasters cargo test -q -p otf-typeset --test golden html_rasters_match_the_goldens -- --nocapture

# And which element is where, by Chrome's elementFromPoint.
cargo test -q -p otf-typeset --test hits hit_documents
hits=$PWD/target/tmp/chrome-hits
rm -rf "$hits" && mkdir -p "$hits"
node scripts/chrome/render.mjs --hits target/tmp/hit-documents "$hits"
OTF_CHROME_HITS=$hits cargo test -q -p otf-typeset --test hits chrome_finds_the_same_elements -- --nocapture

#!/usr/bin/env bash
# The T3b check (docs/PLAN.md): every golden document written as SVG must
# validate against the SVG 1.1 DTD, and Chrome's rendering of it must match
# the PNG golden within tolerance (svg_rasters_match_the_goldens).
#
# Needs xmllint and the W3C DTD (Debian/Ubuntu: libxml2-utils, sgml-data),
# and Chrome or Chromium. SVG11_DTD and CHROME override where they are.
set -euo pipefail
cd "$(dirname "$0")/.."

dtd=${SVG11_DTD:-/usr/share/xml/svg/svg11.dtd}
chrome=${CHROME:-$(command -v google-chrome || command -v chromium || command -v chromium-browser || true)}
[ -f "$dtd" ] || { echo "no SVG 1.1 DTD at $dtd (install sgml-data, or set SVG11_DTD)" >&2; exit 1; }
command -v xmllint >/dev/null || { echo "no xmllint (install libxml2-utils)" >&2; exit 1; }
[ -n "$chrome" ] || { echo "no Chrome or Chromium (or set CHROME)" >&2; exit 1; }

cargo test -q -p otf-typeset --test golden svg_goldens

svgs=target/tmp/svg-goldens
rasters=$PWD/target/tmp/svg-rasters
rm -rf "$rasters" && mkdir -p "$rasters"
profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
for svg in "$svgs"/*.svg; do
    name=$(basename "$svg" .svg)
    # The DTD itself draws a warning from xmllint; only errors fail.
    xmllint --noout --nonet --dtdvalid "$dtd" "$svg" 2>/dev/null \
        || { xmllint --noout --nonet --dtdvalid "$dtd" "$svg"; exit 1; }
    size=$(grep -o -m1 '<svg [^>]*' "$svg" | sed -E 's/.* width="([0-9.]+)" height="([0-9.]+)".*/\1,\2/')
    "$chrome" --headless=new --disable-gpu --no-sandbox --hide-scrollbars \
        --user-data-dir="$profile" --force-device-scale-factor=1 \
        --window-size="$size" --screenshot="$rasters/$name.png" \
        "file://$PWD/$svg" >/dev/null 2>&1
    echo "$name: valid SVG 1.1, rendered at ${size/,/ × }"
done

OTF_SVG_RASTERS=$rasters cargo test -q -p otf-typeset --test golden svg_rasters_match_the_goldens

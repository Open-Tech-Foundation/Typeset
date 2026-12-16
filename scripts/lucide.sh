#!/usr/bin/env bash
# Regenerates otf-typeset's Lucide fixture from the release pinned in
# scripts/lucide/package.json. Needs Node and npm.
set -euo pipefail
cd "$(dirname "$0")/lucide"
npm ci --silent --no-audit --no-fund
node generate.mjs

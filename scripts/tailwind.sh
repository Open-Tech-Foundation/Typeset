#!/usr/bin/env bash
# Regenerates the Tailwind fixture and generated.rs from the Tailwind release
# pinned in scripts/tailwind/package.json. Needs Node and npm.
set -euo pipefail
cd "$(dirname "$0")/tailwind"
npm ci --silent --no-audit --no-fund
node generate.mjs

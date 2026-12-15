#!/usr/bin/env bash
# feat/text-fit-check: exports Fonts at the pinned commit (its
# feat/font-fingerprint branch) into target/fonts-pin, where the workspace's
# [patch.crates-io] points. Run it before building this branch.
#
# Cargo cannot take a git dependency on Fonts: it is a SHA-256 repository,
# and Cargo's git support (libgit2, or `git fetch` into its SHA-1 cache)
# reads only SHA-1 ones. Exporting the exact commit gives the same files.
#
#   scripts/fonts-pin.sh [path-to-Fonts]
#
# Without a path it uses ../Fonts if that holds the commit, else fetches the
# commit from GitHub (which needs the branch pushed there).
set -euo pipefail

rev="07cb8ee6ff0288771daca0bdaa479f8cda0c6ecf99ec7bc9251b0cee32c28663"
url="https://github.com/Open-Tech-Foundation/Fonts.git"
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/target/fonts-pin"
fonts="${1:-$root/../Fonts}"

if [ -f "$out/REV" ] && [ "$(cat "$out/REV")" = "$rev" ]; then
    exit 0
fi
if ! git -C "$fonts" cat-file -e "$rev^{commit}" 2>/dev/null; then
    fonts="$root/target/fonts-git"
    rm -rf "$fonts"
    git init -q --object-format=sha256 "$fonts"
    git -C "$fonts" fetch -q --depth 1 "$url" "$rev"
fi
rm -rf "$out"
mkdir -p "$out"
git -C "$fonts" archive --format=tar "$rev" | tar -x -C "$out"
echo "$rev" > "$out/REV"
echo "Fonts $rev → $out"

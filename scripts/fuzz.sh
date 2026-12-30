#!/usr/bin/env bash
# Run every fuzz target briefly: a regression gate, not a discovery campaign.
# `-max_total_time` bounds each run; any crash fails it. fuzz/seeds/<target>
# seeds each target.
#
# Each target counts how far its inputs get, and fails if under 20% of them
# are rendered: a clean run whose inputs stop at the reader says nothing
# about layout. For `render` as many must have an element at some point of
# their pages, too. Needs cargo-fuzz and a nightly toolchain.
#
#   scripts/fuzz.sh [seconds-per-target]   (default 30)
#
# `-entropic=0`: libFuzzer's default way of picking inputs costs time with the
# square of the code an input reaches. Inputs that render reach a lot, and it
# took 9 of every 10 seconds.
#
# `--target` is the nightly toolchain's host, passed explicitly: cargo-fuzz
# otherwise defaults to the triple it was itself built for, and a prebuilt
# cargo-fuzz (as CI installs) is static musl, for which no std is installed.
set -euo pipefail

seconds="${1:-30}"
target="$(rustc +nightly -vV | sed -n 's/^host: //p')"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/fuzz"

mkdir -p target/share
rm -f target/share/*

# run <target> <worker>: one process, its output kept until it ends.
run() {
    OTF_FUZZ_SHARE="$root/fuzz/target/share/$1.$2" cargo +nightly fuzz run --target "$target" "$1" \
        "corpus/$1" "seeds/$1" \
        -- -max_total_time="$seconds" -rss_limit_mb=2048 -entropic=0 -dict="$1.dict" \
        >"target/share/$1.$2.log" 2>&1
}

for fuzz_target in json render; do
    mkdir -p "corpus/$fuzz_target" "seeds/$fuzz_target"
    cargo +nightly fuzz build --target "$target" "$fuzz_target"
done

# Rendering an input takes a hundred times as long as reading one: four
# processes render, sharing what they find through the corpus.
declare -A workers
for worker in json.1 render.1 render.2 render.3 render.4; do
    run "${worker%.*}" "${worker#*.}" &
    workers[$worker]=$!
done
status=0
for worker in "${!workers[@]}"; do
    if ! wait "${workers[$worker]}"; then
        echo "✗ $worker failed:" >&2
        tail -n 60 "target/share/$worker.log" >&2
        status=1
    fi
done
for fuzz_target in json render; do
    find target/share -name "$fuzz_target.[0-9]" -exec cat {} + |
        awk -v target="$fuzz_target" '
            { all += $1; read += $2; laid += $3; rendered += $4; hit += $5 }
            END {
                if (!all) { print target ": no inputs counted"; exit 1 }
                printf "%s: of %d inputs, %.0f%% read, %.0f%% laid out, %.0f%% rendered",
                    target, all, 100 * read / all, 100 * laid / all, 100 * rendered / all
                if (target == "render") printf ", %.0f%% hit tested", 100 * hit / all
                print ""
                exit rendered < all / 5 || (target == "render" && hit < all / 5)
            }' || {
        echo "✗ $fuzz_target: under 20% of its inputs are rendered, or hit tested" >&2
        status=1
    }
done
exit "$status"

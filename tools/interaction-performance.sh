#!/bin/sh
set -eu
out=builds/.studio-work/interaction-performance
mkdir -p "$out"
rustc --edition=2021 -O --crate-type rlib --crate-name infinity_browser_core sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter"
for check in interaction-performance motion-benchmark-only desktop-repaint-contract desktop-drag-only button-interaction-only face-enrollment-only configuration-wizard-only; do
    "$out/painter" --"$check"
done
rustc --edition=2021 --test kernel/ui/input_batch.rs -o "$out/frames"
"$out/frames"
rustc --edition=2021 -O -Awarnings tools/editor-assistant-test.rs -o "$out/editor"
"$out/editor"

#!/bin/sh
set -eu
out=build/desktop-repaint-tests
mkdir -p "$out"
rustc --edition=2021 --test kernel/ui/input_batch.rs -o "$out/input-batch"
"$out/input-batch"
rustc --edition=2021 --test kernel/ui/thinking.rs -o "$out/thinking"
"$out/thinking"
rustc --edition=2021 --crate-name infinity_browser_core --crate-type rlib -C opt-level=z sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -C opt-level=z -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter"
"$out/painter" --desktop-repaint-contract

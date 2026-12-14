#!/bin/sh
set -eu
out=builds/.studio-work/source-stream-check
mkdir -p "$out"
rustc --edition=2021 -O -Awarnings tools/editor-assistant-test.rs -o "$out/editor"
"$out/editor"
rustc --edition=2021 -O --crate-type rlib --crate-name infinity_browser_core sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter"
"$out/painter" --source-stream-damage
"$out/painter" --desktop-repaint-contract

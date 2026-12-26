#!/bin/sh
set -eu
. tools/require-build-kit.sh
out=builds/.studio-work/desktop-polish
mkdir -p "$out"
"builds/InfinityOS Installer Studio.app/Contents/MacOS/InfinityInstallerStudio" --compile-template assets/boot/desktop-screens.infinityui assets/boot/desktop-screens.iuit
rustc --edition=2021 -O --crate-name infinity_browser_core --crate-type rlib sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter"
for check in cursor-only ai-galaxy-widget-only ai-widget-only window-controls-only window-clipping-only desktop-drag-only; do
    "$out/painter" --"$check"
done

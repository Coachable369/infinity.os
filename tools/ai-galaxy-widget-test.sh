#!/bin/sh
set -eu
. tools/require-build-kit.sh
out=builds/.studio-work/ai-galaxy-widget
studio="builds/InfinityOS Installer Studio.app/Contents/MacOS/InfinityInstallerStudio"
test -x "$studio"
mkdir -p "$out"
python3 tools/build-ai-galaxy-artwork.py --preserve-override
"$studio" --compile-template assets/boot/desktop-screens.infinityui assets/boot/desktop-screens.iuit
rustc --edition=2021 --crate-name infinity_browser_core --crate-type rlib -C opt-level=z sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter"
"$out/painter" --ai-galaxy-widget-only
"$out/painter" --ai-widget-only

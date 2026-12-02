#!/bin/sh
set -eu
. tools/require-build-kit.sh
out=builds/.studio-work/login-voice-feedback
mkdir -p "$out"
rustc --edition=2021 --crate-name infinity_browser_core --crate-type rlib -C opt-level=z sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter-test"
"$out/painter-test" --login-voice-feedback-only
mkdir -p builds/.studio-work/behavior-tests
rustc --edition=2021 -O -Awarnings --cfg studio_native_preview --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o builds/.studio-work/behavior-tests/infinity-studio-native-renderer
for source in builds/validation/login-voice-feedback/*.ppm; do
    sips -s format png "$source" --out "${source%.ppm}.png" >/dev/null
done

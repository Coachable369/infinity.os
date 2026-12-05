#!/bin/sh
# Production painter verification; build-kit owns the Studio-domain lease.
set -eu
image_test_out=builds/.studio-work/image-tests
mkdir -p "$image_test_out"
rustc --edition=2021 --crate-name infinity_browser_core --crate-type rlib -C opt-level=z sdk/infinity-browser-core/lib.rs -o "$image_test_out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$image_test_out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$image_test_out/painter"
"$image_test_out/painter" "${1:---image-generation-only}"

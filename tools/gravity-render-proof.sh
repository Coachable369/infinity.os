#!/bin/sh
set -eu
out=builds/.studio-work/gravity
mkdir -p "$out"
rustc --edition=2021 --crate-name infinity_browser_core --crate-type rlib -C opt-level=z sdk/infinity-browser-core/lib.rs -o "$out/libinfinity_browser_core.rlib"
rustc --edition=2021 -O -Awarnings --extern infinity_browser_core="$out/libinfinity_browser_core.rlib" tools/active-painter-test.rs -o "$out/painter"
"$out/painter" --gravity-galaxy
ffmpeg -loglevel error -y -f rawvideo -pixel_format rgb24 -video_size 800x292 -framerate 30 -i "$out/frames.rgb" -c:v libx264 -pix_fmt yuv420p -movflags +faststart "$out/gravity-wall.mp4"

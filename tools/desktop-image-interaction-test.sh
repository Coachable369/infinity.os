#!/bin/sh
set -eu
mkdir -p build/behavior-tests builds/.studio-work/image-tests
make build/behavior-tests/libinfinity_browser_core.rlib
cc -std=c11 -Wall -Wextra -Werror -c tools/pointer-edges-test.c -o build/behavior-tests/pointer-edges.o
rustc --edition=2021 -O tools/pointer-edges-test.rs -C link-arg=build/behavior-tests/pointer-edges.o -o build/behavior-tests/pointer-edges-test
build/behavior-tests/pointer-edges-test
rustc --edition=2021 --test kernel/runtime/ai/image_generation/options.rs -o build/behavior-tests/image-options-test
build/behavior-tests/image-options-test
rustc --edition=2021 --test kernel/runtime/ai/image_request.rs -o build/behavior-tests/image-request-test
build/behavior-tests/image-request-test
python3 tools/native-image/build.py --queue-test
cc -O3 -ffp-contract=off -c kernel/runtime/ai/qwen/cpu_math.c -o builds/.studio-work/image-tests/math.o
rustc --edition=2021 --test -Awarnings kernel/runtime/ai/qwen/workers.rs -C link-arg=builds/.studio-work/image-tests/math.o -o builds/.studio-work/image-tests/workers
builds/.studio-work/image-tests/workers image_ --test-threads=1
CARGO_TARGET_DIR=build/behavior-harness cargo build --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin ai-test
RUST_MIN_STACK=33554432 build/behavior-harness/release/ai-test --concurrent-ingress-contract
RUST_MIN_STACK=33554432 build/behavior-harness/release/ai-test --image-intent-contract
rustc --edition=2021 -O -Awarnings --cfg studio_native_preview --extern infinity_browser_core=build/behavior-tests/libinfinity_browser_core.rlib tools/active-painter-test.rs -o build/behavior-tests/infinity-studio-native-renderer
build/behavior-tests/infinity-studio-native-renderer --dock-contract

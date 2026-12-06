#!/bin/sh
# Verify actual numerical/state behavior through the repository build authority.
set -eu
[ "${INFINITY_BUILD_KIT_ACTIVE:-}" = 1 ] || { echo 'Use ./build-kit run sh tools/bonsai-prefill-test.sh' >&2; exit 2; }
export CARGO_TARGET_DIR=build/behavior-harness
cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-native-test qwen::bonsai -- --test-threads=1
cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-native-test bonsai_queue -- --test-threads=1
cargo build --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-native-test --bin bonsai-prefill-service-test
build/behavior-harness/release/bonsai-native-test --workers 6 --forward --prefill-checks
build/behavior-harness/release/bonsai-prefill-service-test

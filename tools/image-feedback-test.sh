#!/bin/sh
# Focused behavioral checks; invoke through ./build-kit run sh tools/image-feedback-test.sh.
set -eu
mkdir -p builds/.studio-work/image-tests
rustc --edition=2021 --test -Awarnings tools/image-result-delivery-test.rs -o builds/.studio-work/image-tests/result-delivery
builds/.studio-work/image-tests/result-delivery
rustc --edition=2021 -Awarnings tools/image-inline-preview-test.rs -o builds/.studio-work/image-tests/inline-preview
builds/.studio-work/image-tests/inline-preview
rustc --edition=2021 --test -Awarnings tools/image-service-test.rs -o builds/.studio-work/image-tests/service
builds/.studio-work/image-tests/service --test-threads=1
CARGO_TARGET_DIR=build/behavior-harness cargo build --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin ai-test
RUST_MIN_STACK=33554432 build/behavior-harness/release/ai-test --concurrent-ingress-contract
RUST_MIN_STACK=33554432 build/behavior-harness/release/ai-test --image-intent-contract

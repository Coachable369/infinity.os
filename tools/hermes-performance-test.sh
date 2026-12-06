#!/bin/sh
# Run through ./build-kit run sh tools/hermes-performance-test.sh.
set -eu
cd "$(dirname "$0")/.."
[ "${INFINITY_BUILD_KIT_ACTIVE:-}" = 1 ]
work=builds/validation/hermes-dec06
mkdir -p "$work"
CARGO_TARGET_DIR=build/behavior-harness cargo test --release --manifest-path tools/behavior-harness/Cargo.toml --bin hermes-native-test native_transformer -- --test-threads=1
CARGO_TARGET_DIR=build/behavior-harness cargo test --release --manifest-path tools/behavior-harness/Cargo.toml --bin hermes-native-test causal_attention -- --test-threads=1
llvm=${LLVM:-/opt/homebrew/opt/llvm/bin}
"$llvm/clang" --target=x86_64-none-elf -mno-red-zone -mno-avx -ffreestanding -fno-builtin -fno-stack-protector -ffp-contract=off -O3 -c kernel/runtime/ai/qwen/cpu_math.c -o "$work/x86-math.o"
git show 00c10bdd:kernel/runtime/ai/qwen/cpu_math.c > "$work/baseline-math.c"
"$llvm/clang" -O3 -ffp-contract=off -Dinfinity_qwen_dot=baseline_dot -Dinfinity_qwen_dot_rows=baseline_dot_rows -Dinfinity_qwen_dot_rows_cached=baseline_dot_rows_cached -Dinfinity_attention_scores=baseline_attention_scores -Dinfinity_attention_values=baseline_attention_values -Dinfinity_attention_softmax=baseline_attention_softmax -Dinfinity_swiglu=baseline_swiglu -c "$work/baseline-math.c" -o "$work/baseline-math.o"
"$llvm/clang" -O3 -ffp-contract=off tools/hermes-attention-perf.c kernel/runtime/ai/qwen/cpu_math.c "$work/baseline-math.o" -o "$work/attention-perf"
"$work/attention-perf" > "$work/attention-paired.jsonl"
cat "$work/attention-paired.jsonl"

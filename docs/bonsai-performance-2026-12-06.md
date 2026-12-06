# Bonsai native ARM performance — December 6, 2026

## Scope and acceptance

- Improve native coding inference without changing the model, quantization, prompt semantics or communication model.
- Preserve numerical reference accuracy, independent recurrent-state banks, cancellation/rewind, bounded step sizes and finite-value rejection.
- Keep the accepted direct audio pipeline, shared worker reservations and service scheduling unchanged.
- Measure both isolated native ARM inference and actual installed editor streaming; distinguish them from host benchmarks and ISO packaging.

## Changes

Bonsai's convolution and residual addition previously ran as Rust scalar floating-point operations on `aarch64-unknown-none-softfloat`. The convolution includes SiLU exponentials for 10,240 channels in each of 48 recurrent layers. These operators now use the existing pointer-only native hardware-FP boundary, retaining 128-channel convolution slices and original product/addition order. Convolution reuses the already shipped exponential primitive without changing that primitive or audio consumers.

The recurrent update fuses state decay with prediction accumulation, then fuses the state update with output accumulation. Products remain F32; four F64 lanes retain the original accumulation order. It still updates at most eight rows and writes only the uncommitted bank. BF16 alpha/beta projections read weights directly into ordered dot products instead of materializing each temporary row. Rust validates all raw-pointer extents; C restrict annotations express the existing exclusive-output borrow contract.

These are shared implementations for ARM64 and x86_64, with the existing CPU FP/interrupt adapters. No host inference, new runtime library, model replacement, worker-count increase, relaxed arithmetic, or reduced context was introduced.

## Native measurements

`./build-kit bonsai-native-probe` uses the actual freestanding ARM soft-float Rust target, production C operators, production memory-copy routines and six production matrix workers in a private HVF guest. Strict alignment checking is enabled. The pinned 7,206,168,928-byte model is mapped directly for this engine-only probe. It is not an installed desktop test. The fixed two-token prefix and eight subsequent greedy tokens are checked; phase timing uses the native architectural clock.

`--source-ref 5c7d9bf7` reproduces the old committed inference code with the identical final probe, exposing only its diagnostic phase identifier. Model bytes, worker count, compiler optimization, memory helpers and guest configuration are unchanged between the two runs.

| Matched strict-alignment native ARM run | Eight decode tokens | Tokens/second |
|---|---:|---:|
| Before: committed source 5c7d9bf7 | 3.81464 s | 2.09718 |
| Updated inference | 2.78887 s | 2.86855 |

This is **36.8% higher throughput / 26.9% less decode time**, not a tenfold overall improvement. Convolution falls from 107.33 to 4.79 ms/token (22.4x for that phase). Recurrent updates fall from 90.37 to 77.54 ms/token; alpha/beta projections together fall from 31.55 to 17.78 ms/token. Layer metadata is now borrowed rather than explicitly copied on every bounded step.

Measurements are warmed decode at a short context. Cold model loading, long-context attention, SDK prompt prefill and desktop scheduling remain separate costs. Earlier exploratory probes showed 2.107 to 3.150 tokens/second using substitute copy helpers; those figures are superseded by this matched production-memory comparison.

- Before: `builds/validation/bonsai/native-arm-1796548703516722000/evidence.json`.
- Updated: `builds/validation/bonsai/native-arm-1796548717324092000/evidence.json`.
- Combined final run manifest: `builds/manifests/20261206T091815466446Z-21361.json`.
- Fourteen operator tests, two packed/worker numerical checks and one format/admission check passed. Tests cover exact ordered sums, partial widths, unaligned BF16/conv weights, separate state banks and slice write boundaries.
- Full-model reference retained argmax 353, relative logit RMS error 0.0045053548 and maximum absolute error 0.09783971. Interrupted recurrence, resumed generation and rewind replay passed. These checks establish numerical/state behavior, not installed performance.
- ARM installed kernel compiled and linked: manifest `20261206T091525506701Z-20931`. Shared C also cross-compiled for x86_64; no x86 installed-runtime acceptance is claimed.

## Exact-order ARM vector follow-up

The ARM adapter now evaluates four floating-point lanes in parallel for ordered dots, recurrent state updates and attention value accumulation. F32 products, F64 lane order and separate multiply/add rounding remain unchanged. Explicit byte-element NEON loads/stores preserve four-byte arena alignment with strict alignment enabled; x86 retains the portable C implementation. Slice sizes and worker ownership are unchanged.

The same native probe measured **3.32280 tokens/second** (eight tokens in 2.40761 seconds): **58.4% above the original baseline**, and 15.8% above the first pass. The ten fixed token IDs still match. Sixteen operator tests, two packed/worker tests, the format check, full-model numerical reference and interruption/rewind checks passed. Reference error and argmax are unchanged.

- Native receipt: `builds/validation/bonsai/native-arm-1796549955608428000/evidence.json`.
- Verification manifest: `builds/manifests/20261206T093904935815Z-23038.json`.
- ARM installed link: `builds/manifests/20261206T094157579262Z-23649.json`.

## Installed and delivery gates

The first-pass installed run measured about 282 seconds to prefill the 564-token request and 1.453 tokens/second over 128 decode tokens. This remains too slow. Its legacy observer failed because it expected the saved document to change during generation. The actual screenshot shows streamed source in the live draft and the Bonsai coding label; the editor deliberately preserves the saved document until completion. The updated observer checks live-draft pixels and source counters instead, while retaining actual cancellation and session checks. No runtime document semantics were changed to satisfy the test.

Final vector installed throughput, delivery/cancellation, and updated installer packaging remain pending. `tools/bonsai-installed-benchmark.py` creates a separate APFS clone of the preserved full-model installed fixture, updates only its kernel, authenticates with installer media detached, then measures at least 128 decode tokens and 60 seconds of real source streaming through existing desktop controls. It preserves the original disk and records actual QEMU hardware. This does not claim fresh-install parity or an audio regression test.

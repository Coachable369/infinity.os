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

## Installed benchmark and ARM delivery

The first-pass installed run measured about 283 seconds to reach the first token for the 564-token request and 1.453 tokens/second over 128 decode tokens. This remains too slow. Its legacy observer failed because it expected the saved document to change during generation. The actual screenshot shows streamed source in the live draft and the Bonsai coding label; the editor deliberately preserves the saved document until completion. The updated observer checks live-draft pixels and source counters instead, while retaining actual cancellation and session checks. No runtime document semantics were changed to satisfy the test.

`tools/bonsai-installed-benchmark.py` creates a separate APFS clone of the preserved full-model installed fixture, updates only its kernel, authenticates with installer media detached, then measures at least 128 decode tokens and 60 seconds of real source streaming through existing desktop controls. It preserves the original disk and records actual QEMU hardware. This does not claim fresh-install parity or an audio regression test.


The final combined kernel passed the installed benchmark on December 6. Both compared installed runs use the same preserved disk fixture, request, 8 vCPUs, 32 GiB guest RAM and HVF on an Apple M2 Max with 32 GiB physical RAM. The earlier result's stale four-vCPU label was incorrect; both recorded QEMU commands specify eight. Final measurements include the separately committed desktop repaint fix, so the installed gain cannot be attributed entirely to Bonsai math.

| Installed editor measurement | First optimization pass | Final vector + desktop fixes |
|---|---:|---:|
| First token after submit | 282.93–283.15 s | 211.34–211.55 s |
| Sustained decoding | 1.453 tokens/s | 2.449 tokens/s |

This is **68.5% higher installed decode throughput** and roughly **25.3% less first-token waiting** relative to the first-pass installed run. The final sample covers 147 token intervals over 60.029 seconds; the fixed 128-token window measures 2.456 tokens/s. Source is visibly painted in the editor's live draft while the saved document remains unchanged. A real pointer click and keyboard edit cancel generation, clear its progress and preserve the user's edit without starting compilation. The guest stays authenticated; periodic pointer input means this run does not establish idle-logout inhibition.

Host observations recorded no new swapouts or compressions during the sampled generation window; 568 pages were swapped in. These host observations do not prove zero memory-pressure overhead. No audio device was emulated, and no audio regression acceptance is claimed. The original preserved disk was unchanged and the disposable guest was stopped afterward.

- Installed result: `builds/validation/bonsai-installed/final-combined/result.json`.
- Installed verification manifest: `builds/manifests/20261206T100042087368Z-27952.json`.
- Visible first draft: `builds/validation/bonsai-installed/final-combined/node-1/native-benchmark-first-editor-delivery.png`.
- Preserved final kernel: `builds/validation/desktop-repaint-dec06/settled-inputs/installed-kernel-qemu.elf`.

Disposable benchmark disk updates now validate boot records and read back each written kernel/metadata range through `--verify-write-ranges-only`; they do not rescan unrelated full-disk contents. The updater's existing full-disk verification remains the default for other callers.

The shared ARM-only incremental build succeeded with both inference commits (`42cd8810`, `fd707b5c`) and desktop fixes, at source `1b43353d`:

- ISO: `builds/InfinityOS-aarch64.iso`, **23,555,622,912 bytes**.
- Command: `./build-kit incremental --build-only --target aarch64`.
- Manifest: `builds/manifests/20261206T095151230977Z-24818.json`.
- Release tests/checksums were skipped; no x86 ISO was rebuilt. This is not a clean/full release or a fresh-install acceptance run. The benchmark updated only a private installed clone; it did not update the user's VirtualBox VM.

**Remaining performance acceptance:** the requested large usability gain is not established. A 211-second first-token delay is still excessive, and there is no tenfold end-to-end improvement. The model and 4096-token capacity are unchanged; current prompt processing still evaluates tokens sequentially. Batched prompt evaluation and further packed-matrix throughput work remain open. Generated application compilation and correctness were deliberately outside this bounded inference benchmark.

## December 6 evening: reusable planar matrix activations

The next measured bottleneck was repeatedly deinterleaving identical Q8 activations for every packed weight row. The matrix worker now prepares activation planes and exact integer bias sums once per input, then reuses those planes across four output rows. This fits inside the existing worker mailbox allocation; no worker scheduling or speech reservation changed. Non-DotProd ARM and x86 keep the existing packed path. BF16 alpha/beta projection now evaluates four products at a time while retaining the original two F64 accumulation lanes.

The arithmetic remains unchanged: coefficient codes minus one are expressed as `sum(code * activation) - sum(activation)` with exact integer operations. Per-block F32 scaling and ordered addition remain separate, with no fused multiply/add. Tail rows, byte-unaligned weights, four-byte activation alignment, signed activation extremes, cache reuse and output sentinels are covered by focused operator checks.

| Matched native ARM decoder | Eight tokens | Tokens/second |
|---|---:|---:|
| Current baseline before this pass | 2.38236 s | 3.35802 |
| Planar cache and BF16 vector candidate | 2.08127 s | 3.84380 |

This is **14.5% higher native decode throughput**, not an order-of-magnitude gain or an installed-system result. All 248,320 output logits match the baseline bit for bit. Nineteen operator tests, four packed/queue tests and the format test passed, as did the pinned full-model reference, interrupted recurrent state/resume/rewind and atomic three-token prefill checks. The shared C source also cross-compiled for x86; x86 runtime performance remains unverified.

- Baseline native receipt: `builds/validation/bonsai/native-arm-1796611093742826000/evidence.json`.
- Candidate native receipt: `builds/validation/bonsai/native-arm-1796611149132931000/evidence.json`.
- Baseline build manifest: `builds/manifests/20261207T023810295299Z-46656.json`.
- Candidate verification manifest: `builds/manifests/20261207T023845735201Z-46739.json`.
- Implementation commit: `de7d7101`.

The user's 30 GiB VirtualBox guest was saved before memory-intensive acceptance on the 32 GiB host. Its prior CPU-feature log exposes DotProd, so a missing DotProd instruction set is not supported as the cause. Saving the VM avoids concurrent benchmark pressure but does not establish what performance will be in that VirtualBox session. Installed editor measurements and final ARM packaging are recorded below only after they actually complete.

### Bounded recurrent row-pair follow-up

The recurrent operator now interleaves two independent rows, reusing key/query loads and overlapping independent sum dependencies. It still updates at most eight rows per call, preserves four F64 sum lanes per row and only writes staged state. Widths that are not divisible by four and remaining odd rows use the original scalar-row vector path. No execution deadline or interrupt boundary was enlarged.

An isolated alternating-order operator comparison preserved exact output/state for 14 width/zero-state cases and reduced operator time from 34.56 to 26.79 ms (22.5%). In the actual native model the recurrent phase falls from 43.09 to 37.91 ms/token; end-to-end decode reaches **3.91856 tokens/s**, **16.7% above this pass's 3.35802 baseline**. This small additional end-to-end gain is consistent with recurrence being only part of total generation cost. All 248,320 final logits still match the baseline bit for bit; reference accuracy, state cancellation/replay and prefill checks pass again after the change.

- Implementation: `86302081`.
- Isolated operator result: `builds/validation/bonsai-decode-dec06/recurrent/result.json`.
- Native receipt: `builds/validation/bonsai/native-arm-1796612181974775000/evidence.json`.
- Focused verification manifest: `builds/manifests/20261207T025553976546Z-48036.json`.

### Installed editor result for this pass

The combined ARM kernel (`image-bonsai-dec06`, source `86302081` plus preceding image UI changes) passed the disk-only private installed benchmark. The same 564-token calculator request, 8 virtual CPUs, 32 GiB guest configuration and HVF are used as the earlier `prefill-opt` run. The preserved fixture's Bonsai payload is unchanged. The kernel link receipt records all native inputs, including the unchanged frozen audio object.

| Installed editor metric | Earlier prefill optimization | This pass |
|---|---:|---:|
| First token after submit | 162.267–162.486 s | 146.000–146.216 s |
| Sustained decode | 2.463 tokens/s | 2.774 tokens/s |

First-token waiting is about **10% shorter**, and installed throughput is about **12.6% higher**. The current sustained sample covers 167 token intervals over 60.195 seconds; the fixed 128-token window gives 2.77366 tokens/s. These are complete installed-stack measurements, not an attribution of every timing difference solely to the math changes.

The production framebuffer visibly contains generated C source in the editor and the Bonsai coding label. Live draft pixels change while committed-document bytes remain zero by design. A native pointer/keyboard edit cancels the generation, clears progress, retains the one-byte user edit and leaves the compiler sequence unchanged. The run does not claim successful compilation or completion of the generated application. Periodic pointer activity means it does not independently verify idle-logout inhibition.

The private guest stopped cleanly and the original preserved disk stamp was unchanged. Sampled host observations show no new compressions or swapouts, but 36,271 decompressions and 439 swapins; zero memory-pressure overhead is not claimed. There is no audio-device regression test, no x86 runtime acceptance and no fresh-install claim.

- Installed result: `builds/validation/bonsai-installed/planar-dec06/result.json`.
- Installed manifest: `builds/manifests/20261207T025735677868Z-48775.json`.
- Visible first draft: `builds/validation/bonsai-installed/planar-dec06/node-1/native-benchmark-first-editor-delivery.png`.
- Combined kernel: `builds/validation/desktop-repaint-dec06/image-bonsai-dec06/installed-kernel-qemu.elf`.
- Kernel build manifest: `builds/manifests/20261207T025656787471Z-48454.json`.

**Remaining usability issue:** 146 seconds before the first token and 2.77 tokens/s are still slow. This pass establishes a modest real improvement, not the requested order-of-magnitude acceleration or a complete resolution of the latency complaint. Further changes must be evaluated against the remaining matrix, recurrent-state and prompt-processing costs without sacrificing model quality, cancellation or the frozen speech contract.

### ARM delivery and VM restoration

The combined ARM-only incremental package succeeded at source `df2aa135`, which includes Bonsai commits `de7d7101` and `86302081` and their installed evidence. The published `builds/InfinityOS-aarch64.iso` is **23,555,622,912 bytes**, written December 7 at 03:20:33 UTC. Manifest: `builds/manifests/20261207T031138203593Z-49547.json` (`passed`). The command was `./build-kit incremental --build-only --target aarch64`; release tests/checksums and x86 packaging were not run. This is incremental delivery, not a clean release or proof of a fresh installation.

After all shared benchmark/build work ended, the user's saved `infinityos-4` session was restored successfully in the GUI and VirtualBox reported `VMState="running"`. Its 30,720 MiB/12-vCPU configuration and installed disk were not changed. Restoring that session does not install the updated ISO into the user's VM.

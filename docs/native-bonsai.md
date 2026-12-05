# Native Bonsai 2 27B coding model

PrismML Ternary Bonsai 2 27B is the native coding model in P3. Hermes remains
unchanged in P4 for communication and intent handling. The active packaging
commands retain the compatibility names `qwen-pack` and `qwen-install-parity`.

## Artifact and licenses

| Field | Pinned value |
| --- | --- |
| Repository | `prism-ml/Ternary-Bonsai-2-27B-gguf` |
| Revision | `839bd57023c1558945afea70a74fa83c054f35f9` |
| File | `Ternary-Bonsai-2-27B-PQ2_0.gguf` |
| Length | 7,206,168,928 bytes |
| SHA-256 | `3907dc1658db1f78a9826bf8d5bcb8dc65db0d466388937af57f2294fae62ec1` |

[Blob metadata](https://huggingface.co/api/models/prism-ml/Ternary-Bonsai-2-27B-gguf/revision/839bd57023c1558945afea70a74fa83c054f35f9?blobs=true)
and [download](https://huggingface.co/prism-ml/Ternary-Bonsai-2-27B-gguf/resolve/839bd57023c1558945afea70a74fa83c054f35f9/Ternary-Bonsai-2-27B-PQ2_0.gguf)
use that immutable revision. Downloads and reused cache entries require exact
length and SHA-256 verification before packaging; `.part` is promoted only after
verification. Retain the old model cache until replacement release acceptance.

The installed payload includes exact source bytes from:

| Source under `docs/licenses/` | Packaged name |
| --- | --- |
| `Bonsai-Apache-2.0.txt` | `BONSAI-LICENSE.txt` |
| `Bonsai-NOTICE.txt` | `BONSAI-NOTICE.txt` |
| `Unicode-Tokenizer-LICENSE.txt` | `UNICODE-TOKENIZER-LICENSE.txt` |

Bonsai's Apache 2.0 license and notice are from the pinned revision. Their SHA-256
values are `69849221bfb90053de2134ef5e6d540287b4b98062326492f1f96f5da685524b`
and `de0e0c48fb6f691a31e74f338e3ccf93f9ecdfe2866ab769c4bf8b79a7636a30`.
The Unicode license accompanies the tokenizer's Unicode data. The model payload
no longer includes `MINISTRAL-LICENSE.txt`; its source file
`Ministral-Apache-2.0.txt` remains an active input to frozen Kokoro notices.
The [direct audio boundary](direct-audio-pipeline-freeze.md) remains unchanged:
no speech models, configuration, timing, ownership or lifecycle changes.

## Native execution and routing

The shared ARM64/x86_64 engine admits the pinned `qwen35` text graph and validates
851 tensor bindings. It implements PQ2_0 type 142, BF16/F32 tensors, explicit-sign
Hadamard transforms, full attention, gated delta recurrence and Unicode-aware
tokenization. Inference uses caller-owned weights and an exclusive arena, with
no POSIX services, host process or llama.cpp runtime in InfinityOS.

| Geometry | Native contract |
| --- | --- |
| Layers | 64: 16 full-attention and 48 GDN layers |
| Residual / MLP width | 5,120 / 17,408 |
| Vocabulary / context | 248,320 tokens / 4,096 positions; artifact metadata advertises 262,144 |
| Full attention | 24 query heads, 4 KV heads, 256-dimensional heads |
| GDN | 48 value heads, 128-dimensional state, convolution width 4 |
| State ownership | Separate KV cache and double-buffered GDN banks; partial tokens do not commit recurrent state |

`load_bonsai` registers the dedicated `AiRuntime.coding` service; Hermes remains
in `AiRuntime.qwen`. Only admitted editor `ApplicationSource` work uses Bonsai.
Continuations preserve the original tagged lease, workflow and deadline;
completion, cancellation, failure and timeout release that lease. Rewind replays
retained token IDs without mixing Bonsai and Hermes histories.

Intent interpretation, ordinary app replies, desktop chat, typed advice and SSH
advice use Hermes. The widget exposes Bonsai as a coding specialist at index 4
and SDXL-Lightning as an image specialist at index 5. Selecting either preserves
Hermes for conversation and intent handling; authorized editor source workflows
still execute through the dedicated Bonsai service. The image selection persists
as storage value 6, preserving historical storage value 5 as Hermes on upgrade.
The app assistant displays the actual leased model during generation.

The watchdog retains its 90-second no-progress limit and total limits of
20 minutes for source work and 10 minutes for ordinary app conversation. Progress
advances at token boundaries; polling cannot extend a stalled lease. Native
prefill, token gaps and complete source workflows still require target timing
acceptance, especially after parallel-kernel changes.

## December 5 optimization evidence

The shared C kernels now use four independent double-precision accumulation
lanes with unchanged float products. ARM adds a runtime-detected DotProd packed
matrix path; ARMv8 SIMD remains the fallback and x86 uses the shared C kernels.
No speech workers, audio inputs or audio scheduling contracts change.

The same warm two-token native-engine host probe improved from 1.1347 seconds
to 0.84034 seconds: approximately **35% more token throughput**, not 10x.
Ten numerical tests pass. Against the pinned Prism reference, next-token argmax
remains 353, relative RMS error is 0.00450535 and maximum logit error is 0.0978397.
The packed projection benchmark measured 9.748 ms with baseline ARM SIMD and
7.075 ms with DotProd for 1,000 projections on this host.

The calculator's coding prompt shrank from 705 to 485 tokens by compacting
terminal instructions and excluding irrelevant service documentation. Acceptance
rules remain included; service requests and existing service imports retain
their documentation. A full generated-source run before the final DotProd
optimization reached first output at 203.861 seconds and completed 1,035 output
tokens in 719.747 seconds. Its source compiled and linked for ARM, streamed into
the editor, released its lease and admitted another turn. This proves the
generation lifecycle and compilation, **not calculator correctness**; inspection
found domain errors in generated code. Installed performance and a 10x gain
remain unverified.

Bounded, locally owned generation inhibits only the matching session's idle
timeout. Cancellation, deadline, owner/session mismatch and explicit locking
remain authoritative. Focused tests exercise the timeout and cancellation states.
See [the task evidence report](ai-specialist-improvements-2026-12-05.md).

## Boot memory and installation

| Payload | Exact extent |
| --- | --- |
| P4 Hermes | 2,019,373,888 bytes, unchanged |
| P3 Bonsai | Thirteen 536,870,912-byte shards plus a final 226,847,072-byte shard |
| P2 | Absent |

Installed boot reserves 9,225,542,816 bytes for Hermes followed by Bonsai, plus
separate arenas of **1600 MiB for Hermes** and **1280 MiB for Bonsai**. The native
4096-context KV/GDN working set fits the Bonsai arena. Hermes-only media remain
supported without P3, including the older 1280 MiB Hermes-only minimum. Old
Ministral P3 bytes are incompatible and require replacement in a new generation.

Weights and arenas total **12,245,441,696 bytes (11.4045 GiB)** before page rounding
and OS reservations. The unchanged 1.5 GiB speech heap alone makes 12 GiB
insufficient. **16 GiB is the provisional installed text-only minimum; measured
installed boot and inference acceptance remain pending.** Contiguous allocation
fit is also required. The existing 22,480 MiB / 8 CPU validation VM is unchanged.

**There is no validated pre-write RAM gate.** `BootInfo` has no total-installed-DRAM
field. `SystemSnapshot.ram_total` sums selected UEFI descriptor types, can exclude
reserved DRAM, and returns zero for an invalid map; it cannot safely enforce an
exact configured-16-GiB boundary. Installer disk checks do not establish RAM fit.

| Boot path | RAM accounting |
| --- | --- |
| ARM live installer | Live OS; P0/P1 stream through firmware. Successful installer boot does not prove installed-model fit. |
| x86 live installer | Live OS plus the actual complete P0 ESP and P1 kernel cache, including P5 bytes and FAT slack. Text-model arenas are not also instantiated. |
| Installed boot | Installed OS plus 11.4045 GiB text-model allocations; no P0/P1 cache. Optional image inference needs additional memory and may remain unavailable. |

P0 is bounded at **32 GiB / 64 shards**; P1 retains the installed-kernel limit of
**1536 MiB / 3 shards**. The **33.5 GiB** combined cache ceiling is not a minimum
RAM requirement. Packaging checks these limits before creating installation
payloads; the x86 loader rejects excess shards and data after a short tail.
Dynamic ESP sizing includes optional P5; image loading and audio inputs are
unchanged. Disk capacity must fit the actual ESP and system layout, not an old
fixed-size recommendation. Existing disks are never resized automatically.

## Verification and release gates

### Fast units and separate artifact checks

`./build-kit bonsai-tests` runs the native `qwen::bonsai` numerical units,
`bonsai_queue` ownership/cancellation units and the synthetic
`pq2_lane_order_and_bf16` format test. It does not load the 7.2 GB model.
Both `test` and `ai-test` depend on it; `build.sh` uses `ai-test` in release checks.

Real-artifact BPE verification is a separate opt-in check:

```sh
./build-kit run env CARGO_TARGET_DIR=build/behavior-harness cargo test --release \
  --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-format-test \
  official_bpe_ids -- --exact
```

For the separate two-token golden/cancellation check, use the pinned GGUF and
`build/bonsai-audit/reference-two-tokens.txt` containing `9419` and `11`, one per
line. Generate independent Prism logits before comparing the native engine:

```sh
./build-kit run sh tools/bonsai-reference/build.sh
./build-kit run build/bonsai-reference/bonsai-reference \
  model-cache/Ternary-Bonsai-2-27B-PQ2_0.gguf \
  build/bonsai-audit/reference-two-tokens.txt build/bonsai-audit/reference-two-logits.f32
./build-kit run env CARGO_TARGET_DIR=build/behavior-harness cargo run --release \
  --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-native-test -- \
  --forward --workers 6 --tokens build/bonsai-audit/reference-two-tokens.txt \
  --reference build/bonsai-audit/reference-two-logits.f32 --state-checks
```

These host artifact checks are not part of the fast target and do not establish
installed source-generation or watchdog acceptance.

Completed evidence:

- Pinned download length and SHA-256 verified; original format suite: **4 passed**.
- Real pinned-model logits passed numerical comparison with Prism for **one- and
  two-token fixtures**. Cancellation/resume and rewind reproduced logits exactly.
- Parallel Q8_K inference with six host workers passed the two-token Prism
  comparison (relative RMS 0.00451, same greedy token), cancellation and replay.
  Cold token: 6.41 seconds; second token: **1.29 seconds**. These are host ARM
  measurements, not installed guest throughput. Numerical operator tests: seven
  passed; unchanged worker tests: four passed; PQ2 queue-boundary tests: two passed.
- Four coding-routing tests passed, including model-slot isolation and failed
  admission. The production 618-token source prompt generated a complete C
  program, applied it to the native editor document, compiled/linked ARM output
  and released/reused the application lease. The contended-host run took
  **1,079.65 seconds (18 minutes)**; it is not installed-OS latency evidence.
- Bonsai-only C hardware adapters compiled for ARM64 and x86_64. Nine numerical
  tests and the real two-token Prism/cancellation fixture passed. The new C
  objects have no software-float helper dependencies; their only external
  dependency is the unchanged native exponential primitive. The final ARM
  installed kernel, QEMU kernel and EFI bootloader linked successfully
  (manifest `20261205T132940024781Z-90943`). The x86 Rust library compiled from
  the isolated scoped source snapshot with unchanged embedded inputs
  (`20261205T133405729717Z-92186`); its final kernel link remains pending.
- The real Hermes application-interaction suite passed, including legal actions,
  cancellation/reuse and sensitive-operation approval boundaries.
- The scoped commit snapshot compiled independently of unrelated working-tree
  changes; all four routing tests passed against that exact source tree.
- C payload-cache behavioral fixture **passed**, including reads beyond 8 GiB,
  final-shard boundaries and atomic rejection. Evidence: cache stage of build
  manifest `20261205T122306337075Z-72052`; that combined run failed later and is
  not an overall acceptance pass.
- Packaging/parity tools compiled; a Hermes-only FAT fixture passed loader,
  model and notice parity.
- Complete Bonsai P3 staging passed pinned-artifact and concatenated-shard
  verification: 14 shards, 7,206,168,928 bytes
  (`20261205T133014360757Z-91262`). This is staging evidence, not ISO or
  installed-generation acceptance.

Pending gates: ARM64 and x86_64 native source-generation/watchdog acceptance; current release
ISOs and full bundled parity; fresh installation and ISO-detached cold boot,
including the provisional 16 GiB text-only profile and RAM admission behavior.

`./build-kit full` produces release media ARM64 first. `qwen-install-parity
--bonsai`, unchanged Hermes parity and full-bundle verification check extracted
shard lengths/hashes and exact Bonsai/Unicode notices. Both live installation
payloads and installed generations must contain the replacement. Builds, host
fixtures and existing older ISOs do not establish these pending gates.

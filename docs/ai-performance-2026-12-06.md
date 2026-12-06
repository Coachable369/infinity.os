# Native AI performance follow-up — December 6, 2026

## Acceptance checklist

- Reduce Bonsai prompt-processing latency with unchanged model, context and request semantics.
- Improve Hermes inference and SDXL image generation with matched before/after measurements.
- Preserve numerical results, cancellation, ownership, committed state and bounded worker work.
- Preserve the accepted audio interfaces, reservations, timing and assets.
- Package the combined implementation in the ARM installer only; keep release tests and checksum generation skipped as requested.
- Distinguish native engine timing, private installed-guest timing and installer packaging.

## Bonsai prompt batches

The coding service submits three nonpredictive prompt tokens together, keeping
the final prompt token on the ordinary prediction path. Feed-forward weight rows
are reused across the three inputs. Attention remains causal and recurrent state
remains ordered. The committed state bank stays immutable until all three tokens
finish; one layer of scratch state and a separate staging bank prevent a cancelled
batch from leaking partial state into its replacement. Progress reports committed
tokens, rather than counting scheduled batch inputs as completed work.

The matrix queue copies three packed activation records into its existing
mailboxes. Batch claims contain at most eight weight rows / 24 output values;
ordinary projections retain their 32-row claims. Existing worker reservations,
background handoff, speech helper leases and cancellation signaling are retained.

The ten worker tests passed under manifest
`builds/manifests/20261206T182314918165Z-34354.json`, including actual concurrent
batch cancellation, replacement, copied input ownership, partial row starts,
tail writes, malformed shapes and the existing speech/image reservation cases.

Full-model numerical parity and service checks passed under manifest
`builds/manifests/20261206T182826028822Z-34982.json`: complete logits match the
sequential reference for empty/nonzero prefixes, cancelled later-layer batches
and rewind replay. The real service fixture also checks committed progress,
cancellation and deterministic restart (35 prompt tokens / 11 batches).
After refining packed activation preparation, the same numerical/state/Service
suite passed again under `builds/manifests/20261206T183403713957Z-36285.json`.
Warm native runs alternate sequential/batched/batched/sequential order: thirty
prompt tokens took 8.680/8.613 seconds sequentially and 6.671/6.565 seconds
batched. This is **23.46% less prompt-processing time**, with identical complete
logit fingerprints. Manifest: `builds/manifests/20261206T183509668098Z-36578.json`;
evidence: `builds/validation/bonsai/native-arm-1796582115378820000/`.
Batching is enabled only on ARM CPUs with DotProd; other CPUs retain the existing
single-token path. Additional scratch is 4,132,656 bytes inside the existing
arena.

The combined installed kernel, using the same 564-token calculator prompt,
reached its first token in **162.267–162.486 seconds**, compared with
**211.337–211.552 seconds** previously: approximately **49 seconds / 23.21%
less waiting**. Sustained decoding was 2.463 tokens/second over 60 seconds,
essentially unchanged from 2.449. The first response is still too slow for
interactive use; this work improves that delay without resolving it.

Live draft pixels updated while the committed document remained untouched.
A user edit cancelled generation, cleared progress, preserved the edit and left
the compiler sequence unchanged. The authenticated, disk-only private QEMU/HVF
clone used eight CPUs and 32 GiB. This does not establish VirtualBox performance,
fresh-install acceptance or correctness of the completed generated application.

- Baseline: `builds/validation/bonsai-installed/final-combined/result.json`.
- Updated: `builds/validation/bonsai-installed/prefill-opt/result.json`.
- Installed manifest: `builds/manifests/20261206T184021320797Z-37252.json`.

## Hermes and SDXL

Hermes moves remaining RMS normalization, residual and rotary operations through
the existing native floating-point boundary and caches position-independent
rotary frequencies. Four independent causal key dots run in parallel while each
retains its original serial summation order. Its model, context and generation
contract remain unchanged.

Two alternating native ARM comparisons with exact production compiler flags,
six existing workers and identical output/token histories measured:

| Hermes native service | Previous | Updated |
| --- | ---: | ---: |
| First token, initial `hello` | 0.968 s | 0.730 s |
| Complete initial response | 1.442 s | 1.100 s |
| Decode throughput | 18.98 tokens/s | 24.33 tokens/s |
| Complete first follow-up | 0.864 s | 0.666 s |
| Complete second follow-up | 1.092 s | 0.879 s |

The first-token median is 24.6% lower and complete-response median 23.7% lower.
These are engine-only native timings, not installed desktop or VirtualBox
latency. Earlier experiments with an extra strict-alignment compiler flag are
excluded because that flag differs from production. Numerical/state tests pass
and the C adapter cross-compiles for x86; x86 runtime performance is unverified.

- Baselines: `builds/validation/hermes-dec06/native-arm-1796581898391367000/`
  and `native-arm-1796582020436909000/` in the same parent directory.
- Updated: `builds/validation/hermes-dec06/native-arm-1796581931612998000/`
  and `native-arm-1796581991505462000/` in the same parent directory.

SDXL reuses activation loads across four F16/F32 matrix rows while retaining
the original per-output accumulation order. Quantized matrices and tails retain
their existing implementation. At the same four workers, 512x512 resolution,
prompt and seed, native ARM generation fell from **93.9869 to 75.0917 seconds**
(20.10% less waiting). Every one of the 786,432 RGB bytes matches the baseline;
peak memory remains 3,806,244,864 bytes. Four steps and the full VAE are unchanged.
The native lifecycle fixture also passed cancellation, deadline, erasure and reuse.
Two hundred real-GGML numerical cases cover both floating-point formats,
noncontiguous strides, broadcast batches, odd widths, tails and one/four threads.

- Baseline: `builds/validation/image-generation/native-arm-1796581239666035000/`.
- Updated: `builds/validation/image-generation/native-arm-1796581582699542000/`.
- Baseline manifest: `builds/manifests/20261206T182038698697Z-34104.json`.
- Updated manifest: `builds/manifests/20261206T182619884352Z-34865.json`.
- Exact artifact comparison manifest: `builds/manifests/20261206T183058746922Z-35683.json`.

These are freestanding native engine measurements under QEMU/HVF. They do not
establish installed desktop image latency, fresh-install parity, VirtualBox
performance or improved subject fidelity. No resolution or quality reduction
contributes to this comparison.

## Delivery

Scoped changes are on mainline: SDXL `5413bc9a`, Hermes `302dee2b`, Bonsai
and service/worker integration `4e7e526e`.

The combined installed ARM kernel compiled and linked under manifest
`builds/manifests/20261206T183717449766Z-36840.json`. Its immutable private-QEMU
link and input receipt are in
`builds/validation/desktop-repaint-dec06/ai-prefill-inputs/`. The frozen native
speech object matches the preserved baseline exactly. The private installed
test uses an APFS clone of the retained fixture; the user's VM is not updated.

The combined ARM installer build completed successfully on December 6, 2026,
at 12:57 PM America/Chicago:

- Command: `./build-kit incremental --build-only --target aarch64`.
- ISO: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`.
- Size: 23,555,622,912 bytes (23.56 GB / 21.94 GiB).
- Manifest: `builds/manifests/20261206T184835519167Z-37523.json`.
- Build source revision: `c3e5b8c0b5191307a5956398877af154d94ded9a`.
- Result: passed; elapsed 515.409 seconds. The completed ISO replaced its prior
  version, and no partial image or checksum sidecar remains.

Only the ARM installer was built. Release tests, packaging parity gates and ISO
checksum generation were skipped by the requested build-only mode. This is an
incremental installer delivery, not a clean full release or fresh-install runtime
acceptance. Earlier focused numerical/state and performance evidence is recorded
above. The user's installed VM was not updated, and the frozen audio pipeline was
not modified by this work.

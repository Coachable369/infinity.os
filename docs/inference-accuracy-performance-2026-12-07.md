# Bonsai throughput and image accuracy — December 7

## Checklist

- Improve actual native/installed Bonsai decoding and context preparation; retain model, native execution, cancellation and numerical accuracy.
- Preserve frozen audio implementation and worker reservations.
- Separate checkpoint prompt limitations from native image integration defects using an independent original-weight reference.
- Adopt only image changes supported by actual subject/relationship pixels.
- Run focused behavioral checks and installed ARM evidence, then ARM-only incremental build-only packaging; restore the saved user VM.

## Current experiments

A two/four/eight-row matrix microbenchmark favored the existing four-row tile; no tile change adopted. Recurrent heads are independent and can run through an allocation-free bounded join on otherwise idle APs. The candidate retains the matrix reservation policy, does not borrow active speech mailboxes, and leaves the existing eight-row native IRQ/arithmetic units unchanged. The first six-head native probe reached 4.245 tokens/s versus prior 4.064. Larger groups reduced dispatch overhead but cold-sample variance prevents a simple average speed claim.

The Bonsai-only BSP assist candidate replaces idle matrix polls with bounded disjoint row claims using the same atomic row queue. AP reservations and matrix lifecycle remain unchanged. Separate BSP activations and scratch preserve admission-copy semantics. Cancellation/replacement tests caught a cache epoch issue, corrected by resetting only at actual new matrix admission. Focused worker/operator checks and native greedy-token checks then passed; the eight-row assist probe measured 4.714 tokens/s (`20261207T070551979005Z-61566.json`). The 32-row experiment was slightly slower (4.643 tokens/s); the candidate retains eight single-token rows or two three-token rows per BSP assist.

The independent original-weight Diffusers reference is development-only on the host MPS device and is not linked, packaged, or called by InfinityOS. Dependencies are isolated under `builds/.studio-work/image-reference-python`; production remains native CPU-only. Compatible reference versions are Diffusers 0.37.1 / Transformers 4.57.6. Exact four-step CFG0 reference produced a human for dog-on-horse and an anthropomorphic cat for cat-on-horse; the checkpoint itself exhibits the failure (`20261207T070138706931Z-61385.json`). No image-quality fix was accepted. Six prompt/guidance variants and a broader animal/seed check did not establish reliable subject/relationship fidelity. The initially successful dog description failed on another seed (animal-headed humanoid and distorted horses); cat seed 42 merged cat and horse while seed 43 produced a cat on a horse; fox seed 42 omitted the horse. CFG2 with a human-negative prompt still produced a human. No brittle animal-specific rewrite, changed guidance default, or seed cherry-pick was shipped. Image accuracy remains an explicit blocker requiring a more capable native-compatible checkpoint or a validated conditioning method. This task stops image correction at the repository correction-loop boundary.

## Final candidate verification

- Parallel recurrent heads keep the original ordered eight-row arithmetic and join before state is exposed; no cancellation can retire borrowed buffers mid-join.
- SIMD finite checks use exact integer float-bit classification, in 16,384-float bounded slices; NaN/infinity rejection and four-byte alignment tests passed. Model arithmetic, weights and quantization are unchanged.
- Native ARM (seven vCPUs, six APs, original reservation policy): 5.1604 tokens/s over eight measured tokens versus previous 4.0643, a 27.0% throughput gain. This is not the installed desktop result. Manifest `builds/manifests/20261207T071358184958Z-61872.json`; binary evidence `builds/validation/bonsai/native-arm-1796627650531891000/evidence.json` includes maximum individual-step timings: 1.945 ms maximum observed overall, 1.254 ms recurrent cold maximum and below 0.44 ms thereafter. These are measurements, not worst-case guarantees; the existing eight-ms pump budget is unchanged.
- Full-model batched/nonzero-prefix/malformed-input/cancellation/replay and service admission checks passed: `builds/manifests/20261207T071434316118Z-62137.json`.
- Full-model pinned independent logits, interrupted state/resume/rewind and eight-token decode passed: `builds/manifests/20261207T071514869126Z-62204.json`. Two-token relative RMS 0.004505, expected argmax 353; host throughput 5.5213 tokens/s is diagnostic only.
- x86 native math object compiled; no x86 installed-runtime or release claim.

## Installed ARM result

Manifest `builds/manifests/20261207T071814413977Z-62526.json` passed against a new private APFS clone, eight vCPUs / 32 GiB, disk-only boot with installer detached. Same 564-token calculator request and model payload as the earlier baseline:

| Measurement | Previous | Candidate |
| --- | --- | --- |
| First-token observation | 139.312–139.529 s | 105.604–105.821 s |
| Sustained decode | 2.7922 tokens/s | 3.4242 tokens/s |
| Fixed 128-token decode | 2.8130 tokens/s | 3.4875 tokens/s |

Sustained throughput improved 22.6%; first-token delay fell about 24.2%. This remains well short of the user's usability target. The probe's 5.16 tokens/s must not be presented as the desktop rate.

Evidence: `builds/validation/bonsai-installed/inference-dec07/result.json` and `benchmark-1796627964650997000/progress.jsonl`. Actual framebuffer changed in the code region at 35 draft bytes (109.22 seconds); committed document counters intentionally remain zero while the live draft is displayed. User edit canceled generation, retained the edit, and did not trigger compilation. This was a partial generation throughput test, not completed-app correctness. The baseline disk was unchanged. Frozen native audio object matches the previous combined kernel; no audio device/regression test was performed.

## ARM delivery

`./build-kit incremental --build-only --target aarch64` passed. Updated canonical installer: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`, 23,555,622,912 bytes, written December 7, 2026 at 01:32:10 CST (07:32:10 UTC). Manifest: `builds/manifests/20261207T072324245148Z-62827.json`, source `a571d9e917330704cabafd335f4d2035dee4483b`. ARM only, incremental build-only; no release tests or release checksums, and no fresh-release/full-build claim. Existing unrelated Studio/desktop work remains uncommitted and was preserved.

The installed acceptance above used a private disk-only clone, not a reinstall from this newly packaged ISO. Its disposable disk and inactive duplicate native-probe model chunks were removed after success to make packaging headroom; all reports, pixel captures, original model files, baseline disk and preserved kernel remain. `infinityos-4` was restored from its saved state and confirmed running at 01:33:03 CST (07:33:03 UTC). This resumes its existing installation; it does not install the new ISO.

Remaining: coding remains too slow for the requested usability target; image subject/relationship accuracy is unresolved after the bounded correction attempts. No image quality improvement or tenfold coding acceleration is claimed. Production inference is still native CPU-only; the host MPS reference was an isolated developer diagnostic, not a runtime dependency or a delivered GPU backend.

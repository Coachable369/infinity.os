# Native inference and widget follow-up — December 7

## Acceptance checklist

- Measure Bonsai decoding and first-source delivery in the installed desktop; retain the same model, prompt, worker reservations and cancellation semantics.
- Evaluate native GPU feasibility without introducing a host/cloud inference dependency.
- Improve native image computation only with preserved output accuracy; evaluate a distinct image-quality candidate against the reported animal/rider failure.
- Replace blind model cycling with an explicit, kit-based picker; preserve input and active-task authority.
- Preserve unrelated Studio and frozen audio changes; publish an incremental ARM-only build-only ISO.

## Implementation and experiments

A Bonsai SIMD/FP-control candidate improved the standalone native probe but regressed the installed desktop. The same 564-token calculator prompt measured 3.2767 tokens/s with the candidate versus 3.3961 with the previously accepted math object in an otherwise matched current kernel. Candidate manifest `20261207T160056963639Z-68276.json`; paired baseline `20261207T160744523366Z-68492.json`. Both verified live editor increments and user-edit cancellation. The C changes were reverted. Standalone microbenchmarks are insufficient evidence for this workload. Load-barrier and three-token vector-scale candidates also lacked a consistent gain and were rejected.

A final cohort-sized BSP assistance experiment was also rejected: installed sustained decoding fell to 3.2131 tokens/s and first token arrived at 113.54–113.76 seconds. Native throughput had remained essentially unchanged at 5.1793 tokens/s (`20261207T161647011227Z-68935.json`). Its installed evidence is `builds/validation/bonsai-installed/assist-dec07/result.json`. User-edit cancellation and picker interaction passed. The worker change was reverted; no AP reservation, audio or Bonsai inference change is being shipped in this follow-up. The existing approximately 3.4 tokens/s remains below the user's usability target.

The image candidate uses optional ARM FHM widening half multiply-add, retaining the existing F32 accumulator/reduction order and portable fallback. The speedup requires FHM to be exposed to the guest CPU; other CPUs or VM feature masks retain the prior path. The user's VirtualBox environment was not available for direct verification. Full matrix comparisons include odd widths, tails, strides, multi-worker runs, half subnormals, signed zero, finite extrema and mixed signs. The CPU feature decision is cached: the first native candidate exposed expensive virtualized repeated register queries and was corrected before delivery. The first candidate preserved every final pixel but was slower; it is not the accepted timing result. Original native baseline: `20261207T155142553236Z-67719.json`, 512px/four workers, 75.130 seconds to completed pixels (78.914 seconds including serial pixel transfer).

The corrected native image candidate completed the same 512px/four-worker request in 63.647 seconds,15.28% less than 75.130 seconds. Every final RGB byte matched the baseline. Manifest `20261207T155622615038Z-67856.json`; paired receipt `builds/validation/inference-next-dec07/image-comparison.json`. Serial output transfer is excluded from both pixel-completion timings. This establishes native engine performance, not installed desktop timing or improved subject fidelity.

## GPU boundary

Production remains native CPU inference. InfinityOS currently has an SVGA display path, not a GPU compute driver or model backend. VirtualBox 3D graphics support is not a callable native inference device. No GPU switch, host Metal service, cloud inference or runtime external dependency was added. CPU SIMD/FHM are CPU instructions, not GPU acceleration.

## Image subject accuracy

A new independent eight-step SDXL-Lightning checkpoint was evaluated with the official matching step count and trailing Euler/CFG0 configuration. Four outputs (dog/cat, seeds 42/43) still showed human riders; the slower checkpoint was rejected. Manifest `20261207T155405035244Z-67800.json`; images and exact development-only script are retained under `builds/validation/inference-next-dec07/`. This host MPS reference is not shipped or called by InfinityOS. The previous six prompt/guidance experiments were not repeated. No image subject-accuracy improvement is claimed; a more capable native-compatible checkpoint or a validated conditioning method remains necessary.

Reference: https://huggingface.co/ByteDance/SDXL-Lightning/blob/main/README.md (matching checkpoint/step requirement). GPU documentation: https://docs.oracle.com/en/virtualization/virtualbox/7.2/user/guestadditions.html.

## Widget and streaming

The model field opens six explicit native glass menu rows using the existing kit controls and real shared catalog. Mouse selection, arrows, Home/End, Enter, Escape and outside dismissal retain the prompt. Selection still passes through the existing authorization/persistence path. The metadata is shared with native UI previews instead of duplicated labels. Painter/geometry tests passed (`20261207T154111678839Z-67013.json`); installed pointer, keyboard, Escape, outside dismissal and draft-preservation checks passed in all three Bonsai runs and the final image run.

Code already requests a redraw for every accepted live-draft increment; the source preview is bounded and cancellation-safe. No artificial typing animation or pacing delay was added. Faster computation, rather than cosmetic typewriter speed, is the intended benefit. No new editor repaint optimization is claimed without measurement.

## Installed acceptance and ARM delivery

Final accepted installed kernel: `builds/validation/desktop-repaint-dec06/inference-accepted-dec07/installed-kernel-qemu.elf`, manifest `20261207T162529869039Z-69518.json`. The frozen native audio object matched the preserved baseline; audio behavior was not retested. All Bonsai changes from this follow-up have been reverted.

The final private, disk-only image flow passed (`20261207T162821147349Z-69862.json`). Current image payload was verified on the disposable clone before boot. Native authentication, model picker input/preservation, real worker completion, saved 512px PNG, inline preview, Open and Dismiss passed. Completion was 243.254 seconds versus the earlier installed 282.482-second observation; these separate installed runs are less controlled than the paired 75.130/63.647-second native comparison. Screenshot review confirmed usable controls and matching inline/full image. The sphere scene contained two spheres and spurious text: successful image delivery is not subject-accuracy acceptance. The fixture's voice strip remained Preparing; voice/audio was outside this acceptance run.

Evidence: `builds/validation/image-feedback-installed/next-dec07/result.json` and `builds/validation/inference-next-dec07/visual-review.json`. This is an existing private installed fixture with updated kernel/model, not a fresh installation or a test of the user's VirtualBox machine. No quantitative 95%/100% visual-parity claim is made. Reports/screenshots are retained; completed disposable Bonsai/image clone disks, private image staging and the rejected eight-step download were removed to recover packaging space.

Final focused painter/geometry run passed: `20261207T163505829802Z-69989.json`. Model-picker and admission screenshots are saved separately.

ARM-only incremental build-only packaging passed using `./build-kit incremental --build-only --target aarch64`.

- ISO: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`.
- Size: 23,555,622,912 bytes (21.9379 GiB).
- Written: December 7, 2026, 10:48:33 CST (16:48:33 UTC).
- Manifest: `/opt/codebase/infinity.os/builds/manifests/20261207T163727283648Z-70277.json`, result `passed`, source `9b2743a47460784d6625cd366aaeb7fa82a85b90`.
- No release tests, ISO checksums, x86 packaging or fresh-install acceptance were run. This is not a clean/full-release claim. The ISO was built from the current workspace; unrelated Studio edits remain uncommitted and were not absorbed into this change.

Remaining failures: Bonsai installed throughput and initial latency remain below the requested usability target; no separate editor-streaming speed gain was established; no native GPU inference backend exists; animal-on-horse composition failed the distinct eight-step trial. No speculative candidate was shipped for these items. The shipped improvements are native image computation and explicit model selection.

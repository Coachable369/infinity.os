# Generation usability follow-up — December 6, 2026

## Acceptance checklist

- Audit actual GPU availability and native inference support; retain all runtime computation inside InfinityOS.
- Improve measured code-generation cost and verify prompt/decoding separately from visible editor delivery.
- Compare real native image pixels for requested subjects and relationships before adopting conditioning changes; do not equate successful inference with fidelity.
- Present actual queued, preparation, generation, validation, saving and completion stages using existing kit surfaces.
- Announce useful stage transitions through the existing main AI speech service, respecting session ownership, mute, interruption and concurrent conversation.
- Verify focused behavior and installed interactions, publish an ARM-only incremental build-only ISO, and restore the saved user VM.

## Initial findings

The running VirtualBox configuration is VMSVGA, 128 MiB video RAM, 3D acceleration off, 12 vCPUs and 30,720 MiB guest RAM. InfinityOS's SVGA implementation submits display damage/scanout commands; Bonsai has CPU math adapters and no GPU compute backend. Enabling a VM display setting alone does not provide inference acceleration. Oracle documents guest 3D support for selected Windows/Linux/Solaris guests, not this custom kernel: <https://docs.oracle.com/en/virtualization/virtualbox/7.2/user/guestadditions.html>.

The native editor renders a live generated draft while committed document bytes remain unchanged until validation. Existing coding narration instead uses committed stream delivery for its source-progress checkpoint, so that checkpoint cannot fire during this path. The requested announcements will reuse existing application-level speech admission; capture, wake, recognition, synthesis engines and audio assets remain frozen.

The current SDXL-Lightning checkpoint uses the manufacturer's four-step Euler, positive-only guidance configuration. Its exact request can still substitute a human rider for an animal. Increasing guidance or merely using more steps with this checkpoint is not an evidence-backed fix: <https://huggingface.co/ByteDance/SDXL-Lightning>. Subject conditioning changes require actual output review.

## Status

Focused and installed coding acceptance passed as detailed below. Image subject fidelity remains open. ARM packaging receipt follows separately; audible speech playback was not verified in the private VM.

## Implementation and focused evidence

- Live source increments now request presentation on every accepted draft change instead of waiting for 32 bytes or a newline. The compositor still owns frame scheduling; document mutation remains behind validation and the originating revision.
- Coding status names the active model at admission and reports actual context tokens, generated tokens, staged source bytes and elapsed time. Coding narration observes the authorized live draft rather than committed document bytes.
- Image progress describes actual encoding, diffusion, pixel rendering and durable saving. A bounded application narration lease coalesces obsolete stages, yields to main AI conversation, honors speech-output preferences, and cancels only its exact owned request on replacement/revocation. Existing speech engines, voice data and capture/playback files are unchanged by this task.
- Bonsai caches the first descriptor cursor of each of 64 blocks (512 bytes), retaining support for interleaved tensors. Full geometry/value validation remains at admission. Immutable admitted scalar weights are no longer revalidated on every token.

Focused checks passed under manifest `20261207T060951535482Z-55542.json`: editor source/revision/cancellation behavior, narration ordering and exact-session ownership, noncontiguous descriptor lookup, Bonsai numerical operators, independent full-model logit tolerance, recurrent cancellation/replay, and image intent contracts. Initial harness dependency and optional-clock compile errors were corrected before this passing run.

Native ARM paired probes: `native-arm-1796623850339115000` baseline 3.91875 tokens/s; `native-arm-1796623863248295000` candidate 3.97335 tokens/s (1.39% higher in this short sample). Ten generated token IDs matched. This is a small CPU improvement, not a dramatic speed claim or installed-system acceptance.

Image fidelity: exact `A dog riding a horse` at 1024px/seed42/4 steps generated a human rider (`native-arm-1796622811565363000`). `(dog:1.5)` emphasis also produced a human (`native-arm-1796623266648599000`); no automatic weighting change was adopted. A literal description of a four-legged dog seated on a horse also produced human riders (`native-arm-1796623888382574000`). None of these failed prompt changes was adopted.

The same pinned image engine/model on host CPU also generated a human rider for the exact dog request (manifest `20261207T062332711841Z-56839.json`, 245.362 seconds). This is diagnostic evidence only; the OS has no host inference dependency. The official CLIP numeric token IDs matched. Independent original-checkpoint Torch CLIP comparison passed strict weight loading and produced relative RMS differences of 0.000235 (CLIP-L), 0.017034 (CLIP-G), and 0.005917 (pooled), manifest `20261207T063023862686Z-56999.json`. This does not prove all image mathematics correct or establish prompt fidelity. It narrows the failure away from missing subject tokenization or a large text-encoder integration mismatch. **Animal-rider fidelity remains unresolved.**

Final native descriptor-cursor probe measured 4.06428 tokens/s (`native-arm-1796624267744674000`); this is a short isolated result and not a claim of installed-system speed. Image progress card render checks passed at 1024, 1920 and 2560 widths after shortening active-stage text to fit existing kit geometry. Full spoken/background explanations remain more detailed.

## Installed acceptance and remaining limits

Final speech queue tests and ARM kernel link passed (`20261207T063108478169Z-57032.json`), including mute/unmute without replay, coalescing, exact receipt retirement and session replacement. Frozen Kokoro object identity matched the pre-task baseline. This proves application-level state behavior and unchanged audio artifact, not audible device playback.

Disk-only installed Bonsai run passed (`20261207T063349935870Z-57341.json`, `builds/validation/bonsai-installed/usability-dec07/result.json`). The same 564-token request reached its first token in 139.312–139.529 seconds versus the prior 146.000–146.216 seconds. Sustained decode was 2.79220 tokens/s across 168 tokens and 60.168 seconds, versus prior 2.77433 tokens/s; that small difference is not a material throughput improvement. The fixed 128-token window was 2.81302 tokens/s. Actual framebuffer pixels showed live draft source, active Bonsai model, generated token/source-byte counters and elapsed time. User editing cancelled inference, preserved the edit and did not trigger compilation. The baseline installed disk was unchanged; the user's VirtualBox VM was not used for this test.

The reviewed native screenshot is `builds/validation/bonsai-installed/usability-dec07/node-1/native-benchmark-sustained-editor.png`. Existing controls and card geometry are preserved; new progress copy fits the actual 1024px layout. This run does not establish complete generated-application correctness, x86 runtime parity or voice audibility.

Outstanding: substantial Bonsai decode acceleration requires further measured inference work; GPU compute is not implemented. Animal-rider image fidelity failed all three native diagnostics and the host reference; no failed prompt rewrite is shipped. Main speech output integration is implemented and its state/ownership tested, but live audible playback remains unverified in this no-audio private fixture.

## ARM delivery

ARM-only incremental build-only packaging passed: `builds/manifests/20261207T063931510471Z-57622.json`, source `74f30fc6663b70234f117909ae9af2eb453e61ca`. Canonical artifact: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`, 23,555,622,912 bytes. Release tests/checksums and x86 packaging were skipped per the existing user constraint. This is an updated incremental installer, not a fresh/full release or proof that the user's existing VM was upgraded. Focused checks and private installed coding evidence are listed above. Unrelated Studio and audio edits remain uncommitted and unchanged by this task.

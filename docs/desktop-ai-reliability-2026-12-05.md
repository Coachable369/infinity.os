# Desktop AI, dock and facial verification — December 5, 2026

## Acceptance checklist

| Item | Implemented behavior | Evidence / remaining acceptance |
|---|---|---|
| Concurrent requests | Independent image admission ticket and job ownership while an application plan runs; ordinary child requests use the communication model. Image progress/completion comes from the image service. | Behavioral broker/owner/revocation tests pass. Concurrent installed-guest inference remains open. |
| Real image generation | Explicit typed and voice-origin image intents reach the native service, bypassing conversational image descriptions. The service reports success only after saving the artifact to Documents. | Routing and full native 1024px cat/horse generation pass. Installed Documents visibility remains open. |
| Dock presentation | Shared native/Studio borderless frosted renderer, enlarged geometry and bounded 180 ms hover magnification with reduced motion. | Native framebuffer captures retained. Exact reference fidelity is not yet established. |
| Dock customization | Drag onto an icon to replace; gaps/end margins add; right-click removes. Sixteen bounded slots, stable generated-app IDs, per-user IAP4 persistence and IAP1–3 migration. | Add/replace/remove/reload/capacity/geometry tests; installed pointer interaction remains open. |
| Face verification | SFace reference cosine policy, three matching verification frames, up to six capture attempts, distinct nonterminal quality retry protocol. | Native/OpenCV embeddings agree; policy and host protocol tests pass. User-camera enrollment remains open. |
| Bonsai decode | ARM DotProd paired-row projection reuses activation loads while preserving each row's accumulation order. | Numeric-reference tests pass. Single-worker throughput increased ~15%; tenfold improvement is not achieved. |

## Evidence boundaries

The frozen direct audio pipeline, models and worker reservations are unchanged.
The user approved shutting down `infinityos-4`; it was powered off after ACPI did
not stop it. Its CPU allocation increased from 8 to 12 and RAM from 22,480 to
28,672 MiB. The three model payloads plus their independent workspaces require
23.0645 GiB before OS and other native service memory; the old VM could not
reserve them simultaneously. `re-provision.sh` now defaults to 12 CPUs and 28 GiB so image processing has a
spare CPU outside the existing native-service cohort. The existing VM disk was
not replaced or reinstalled. A new ISO does not update that disk.

No remote inference or host-OS service was added. OpenCV is used only as an
independent host-side acceptance reference, never in the guest.

### Facial verification

The old 0.6 cosine threshold was stricter than the pinned SFace reference
matcher. The shared worker now uses the reference operating point 0.363 for
both enrollment verification and subsequent login. This is not a measured
camera-specific false-accept rate. Quality checks, session binding, three
consecutive comparisons against all enrolled views, deadlines and terminal
mismatch rejection remain enforced.

Reference: https://github.com/opencv/opencv_zoo/blob/main/models/face_recognition_sface/sface.py

Public OpenCV extra fixtures are pinned to commit
`66eaaea4855a5c4bfa9365c650d0470ba542a6da`, `testdata/cv/face/`:
`david1.jpg`, `david2.jpg`, `100032540_1.jpg`. Host preparation uses
`tools/face-reference-fixture.py` with OpenCV 4.12.0.88; native execution uses
`tools/face-reference-test.rs`. Native/reference cosine agreement is
0.999906 / 0.999944 / 0.999938. The positive pair scores 0.768506; negative
pairs score -0.037149 / -0.049537. These three fixtures do not establish broad
biometric accuracy or camera acceptance.

### Bonsai performance

Same native engine, packed model, fixed input and eight warmed greedy decode
tokens, VM off:

| Projection | Workers | Decode seconds | Tokens/second |
|---|---:|---:|---:|
| Previous | 0 | 9.268094 | 0.863176 |
| Paired rows | 0 | 8.028690 | 0.996427 |
| Paired rows | 6 | 2.449016 | 3.266618 |
| Paired rows | 10 | 1.993500 | 4.013043 |

The paired-row single-worker comparison is a 15.4% throughput gain. Six workers
reach 3.78 times the old single-worker baseline; ten workers reach 4.65 times.
Neither establishes an order of magnitude; these comparisons also change
parallelism and are not isolated kernel comparisons. The ten-worker host run is
a scaling measurement, not a change to the frozen guest worker reservations. Host execution
measures math throughput; guest scheduling and interactive speed need separate
installed-system measurement. Reference argmax remains 353 and relative logit
RMS error remains 0.00450535.

### Native image generation

The unchanged production ARM image object generated the real 1024 x 1024 cat on
horse image in a freestanding HVF guest. Four diffusion steps completed at
995.314 seconds and decoded pixels became ready at 1578.698 seconds. Peak private
workspace was 7,130,521,600 bytes (6.64 GiB). Cancellation, deadline recovery,
output framing and private heap cleanup passed. There were no reported engine
failures or hardware exceptions. This is approximately 26 minutes, not a claim
of fast generation or installed-session file visibility.

- Run manifest: `builds/manifests/20261206T012548576931Z-93422.json`.
- Evidence and actual pixels: `builds/validation/image-generation/native-arm-1796520350156775000/` (`evidence.json`, `inputs.json`, `image.png`).
- Input: `A cat riding on the back of a horse in a meadow, detailed natural scene`.
- `native_image_verified: true`; `installed_acceptance: false`.

### Retained evidence

- `builds/desktop-ai-final-checks.log`, manifest `20261206T012355914771Z-93278.json`: 13 desktop polish, 20 desktop widget and one image-intent test pass; the later face harness compile found a stale reference library, corrected in the next run.
- `builds/desktop-ai-final-native-checks.log`, manifest `20261206T012415382763Z-93344.json`: current native SFace pair assertions, expanded/legacy/generated dock persistence, reduced motion and six-worker decode benchmark all pass.
- `builds/dock-final-contract.log`, manifest `20261206T015258045769Z-94290.json`: final production rest, hover and reduced-motion captures; wide-emblem hit geometry, persistence and full-versus-damage repaint assertions pass. Early/duplicate image admission callbacks are rejected by the concurrent-ingress contract.
- `builds/bonsai-final-profile.log`, manifest `20261206T015423862445Z-94439.json`: ten-worker numeric-reference and warmed decode profile pass.

- `builds/desktop-ai-focused.log`, manifest `20261206T010652706708Z-89455.json`: concurrent ingress, dock contracts, face protocol and native dock captures.
- `builds/face-reference-native.log`, manifest `20261206T010002566269Z-89116.json`: native/reference SFace alignment and embeddings.
- `builds/bonsai-decode-baseline.log`, manifest `20261206T010155642500Z-89198.json`.
- `builds/bonsai-decode-paired.log`, manifest `20261206T010320404877Z-89259.json`.
- Design reference: `assets/ui-design-kit/default/dock-frost-v2/reference.png`.
- Native captures: `builds/validation/dock-frost-v2/`.

## Packaging and outstanding work

Incremental ARM packaging passed using `./build-kit package-aarch64 --build-only`.

- Code commit: `843de28b` (with implementation commit `2ecaedeb`); pushed to `mainline`.
- ISO: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`.
- Size: 23,555,622,912 bytes (21.938 GiB).
- Manifest: `builds/manifests/20261206T015823485830Z-94608.json`.
- Log: `builds/desktop-ai-arm-final.log`.
- Both installed and live ARM kernels were rebuilt. Packaging skipped release tests and checksums; this is not a clean/full release or installed-system acceptance claim.
- Existing authored Studio changes were preserved in the workspace and packaged, but left uncommitted as requested. The frozen audio assets and unrelated code edits were not changed by this work.

Full release parity, an updated x86 ISO, installed guest interaction and image
persistence, real-camera verification, exact dock-reference fidelity, and the
requested tenfold Bonsai improvement remain open. The powered-off VM retains its
existing disk; booting it without installing the new ISO will run the old system.

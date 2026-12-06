# Desktop AI, dock and facial verification — December 5, 2026

## Acceptance checklist

| Item | Implemented behavior | Evidence / remaining acceptance |
|---|---|---|
| Concurrent requests | Independent image admission ticket and job ownership while an application plan runs; ordinary child requests use the communication model. Image progress/completion comes from the image service. | Behavioral broker/owner/revocation tests pass. Concurrent installed-guest inference remains open. |
| Real image generation | Explicit typed and voice-origin image intents reach the native service, bypassing conversational image descriptions. The service reports success only after saving the artifact to Documents. | Routing tests pass; full native cat/horse generation and installed Documents visibility are tracked below. |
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

The paired-row single-worker comparison is a 15.4% throughput gain. Six workers
reach 3.78 times the old single-worker baseline, not an order of magnitude; this
also changes parallelism and is not an isolated kernel comparison. Host execution
measures math throughput; guest scheduling and interactive speed need separate
installed-system measurement. Reference argmax remains 353 and relative logit
RMS error remains 0.00450535.

### Retained evidence

- `builds/desktop-ai-final-checks.log`, manifest `20261206T012355914771Z-93278.json`: 13 desktop polish, 20 desktop widget and one image-intent test pass; the later face harness compile found a stale reference library, corrected in the next run.
- `builds/desktop-ai-final-native-checks.log`, manifest `20261206T012415382763Z-93344.json`: current native SFace pair assertions, expanded/legacy/generated dock persistence, reduced motion and six-worker decode benchmark all pass.
- `builds/dock-final-render.log`, manifest `20261206T012459123662Z-93408.json`: current production rest, hover and reduced-motion framebuffer captures.

- `builds/desktop-ai-focused.log`, manifest `20261206T010652706708Z-89455.json`: concurrent ingress, dock contracts, face protocol and native dock captures.
- `builds/face-reference-native.log`, manifest `20261206T010002566269Z-89116.json`: native/reference SFace alignment and embeddings.
- `builds/bonsai-decode-baseline.log`, manifest `20261206T010155642500Z-89198.json`.
- `builds/bonsai-decode-paired.log`, manifest `20261206T010320404877Z-89259.json`.
- Design reference: `assets/ui-design-kit/default/dock-frost-v2/reference.png`.
- Native captures: `builds/validation/dock-frost-v2/`.

## Packaging and outstanding work

Updated ARM packaging is in progress. Until its completion receipt is recorded,
the previous canonical ISO must not be presented as containing these changes.
Full release parity, x86 installed acceptance, real-camera verification and
end-to-end concurrent generation remain open.

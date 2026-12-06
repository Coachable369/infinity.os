# Image failure recovery and dock motion — December 5, 2026

## Changes

- Preserve voice request origin through image admission. Dismissing a failed voice image request restores listening through the existing recovery path only for its current owner and completed turn. New prompts, active capture and unrelated coding jobs are protected. No speech models, worker allocation or capture tuning changed.
- Preserve the image loader status so failed reserved-memory allocation is reported accurately. Allocate the largest contiguous image workspace before its smaller model allocation; release all owned allocations on failure.
- Installed model shards were present. The measured boot reservation budget is 27.6975 GiB before firmware overhead: kernel/speech 4,706,180,360 bytes, models/workspaces 24,765,364,448 bytes, native pool 268,435,456 bytes. The prior 28 GiB VM left only 309.7 MiB. Re-provision defaults and infinityos-4 are now 30 GiB RAM, with 12 CPUs unchanged. Successful image admission in that VM remains unverified.
- Dock hover targets 160% size, neighbors 106.25%; a bounded critically damped fixed-point spring preserves velocity on retarget. Reduced motion restores baseline. Damage uses the actual enlarged dock and tooltip bounds.
- Dock-only bilinear magnification preserves alpha edges. Borderless rounded coverage bypasses redundant panel atlas work; its alpha matches the original renderer exactly at three sizes. Existing kit artwork and saved launcher shortcuts remain in use.

## Verification

- Image boot allocation/cleanup and fragmented-memory fixture: passed, manifest `builds/manifests/20261206T031406127955Z-99136.json`.
- Voice controller: 57 tests passed; AI concurrent ingress contract passed in `builds/image-recovery-contract.log`. Its aggregate manifest `20261206T030919382783Z-98825.json` failed on the dock assertion subsequently corrected below, so it is not an overall passing run.
- Final dock native renderer: passed persistence, capacity, input geometry, spring retargeting, reduced motion, full-versus-damaged framebuffer equality, tooltip cleanup, rounded alpha equivalence and premultiplied icon sampling. Manifest `builds/manifests/20261206T031956752097Z-99321.json`.
- Production dock renderer host timing at 1672x1000: median 6.950 ms, p95 7.160 ms, maximum 7.558 ms over 60 repaint samples. Earlier implementation was approximately 13 ms. These timings exclude VM presentation and do not establish guest 60 fps.
- Eight native renderer keyframes: `builds/validation/dock-spring/frame-{0,32,64,96,160,256,384,640}.png`. Reviewed rest/hover geometry, borderless frost, size contrast and edge quality. The convenience GIF is a slowed keyframe preview, not a frame-pacing recording. Installed visual fidelity remains open.

## VM incident and remaining acceptance

A read-only VirtualBox debugvm core capture triggered a VirtualBox 7.2.16 internal assertion in DBGFR3CoreWrite.cpp and aborted infinityos-4. The user was informed. No complete dump was obtained; do not repeat that debugger operation. A subsequent isolated QEMU snapshot boot stopped before kernel entry because its RAM map cannot place this VirtualBox-linked kernel; this is not evidence of an installed-system failure.

The original VDI is preserved. Permission to remove it was granted but removal was unnecessary. The VM is stopped with 30 GiB RAM / 12 CPUs. Live microphone recovery after a real failed image request, successful SDXL startup under VirtualBox and actual guest animation frame pacing still require installed-runtime acceptance. Host contracts and ISO packaging do not prove those outcomes.

## Delivery

ARM packaging completed with `./build-kit package-aarch64 --build-only` on December 5 at 21:31 CST. Artifact: `builds/InfinityOS-aarch64.iso`, 23,555,622,912 bytes (21.938 GiB). Manifest: `builds/manifests/20261206T032114815757Z-99509.json`; implementation revision `5f5fcd21`. Live and installed ARM kernels compiled successfully. Packaging used the current workspace, including pre-existing uncommitted Studio documents; those documents were preserved and excluded from the implementation commit. Release tests/checksums were skipped by build-only mode. This is incremental ARM packaging, not a clean full-release certification. x86_64 packaging and installed acceptance are not claimed.

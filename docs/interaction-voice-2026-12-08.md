# Image announcements, pointer ownership and app-update voice — 2026-12-08

## Changes

- Image narration selects the newest owned worker/widget receipt, including the retained worker completion after the local engine has retired its job. Completion says “Your image is ready and saved to Documents.” Session ownership, mute, duplicate suppression and foreground speech priority remain enforced.
- Once a raw USB tablet has established ownership, its firmware mirror no longer reads the same endpoint first. Ignoring firmware button values was insufficient: the firmware read itself could consume a press/release packet before the authoritative raw path received it. Installer and desktop share this input adapter. Relative mouse and independent-device arbitration remain unchanged.
- Replacing a conversational turn with an application update retires only the old reply. Continuous voice reuses its authorized capture stream instead of performing a session-wide stop. The new application goal and independently owned narration are preserved. Explicit mute and revoked identity still stop voice. This fixes the user-requested replacement-turn boundary only; speech engines, model assets, wake policy and other direct-audio behavior are unchanged.

## Evidence and limits

`builds/manifests/20261209T002045670251Z-36801.json` passed: 61 production voice-controller tests with deterministic audio/identity seams, four image delivery/narration tests, and pointer protocol tests. The new replacement test preserves capture count, new goal state and narration request; it then recognizes the next wake-addressed command. The tablet test models one shared endpoint and observes three distinct presses and releases without firmware consumption. Image tests retain an owned completed artifact, announce once and reject foreign/stale receipts.

`builds/manifests/20261209T002209606158Z-36896.json` passed the actual C producer/Rust pointer queue tests: rapid edges, unchanged reports, wraparound and bounded overflow resynchronization.

The first voice test exposed a capture restart during replacement. The fix was narrowed to reuse the live stream; the subsequent controller suite passed. These checks do not establish physical audio playback, VirtualBox hardware click responsiveness or installed-system acceptance. Those remain user/guest verification items; no fresh installed-system or x86 runtime pass is claimed.

## Delivery

ARM-only incremental packaging passed through `./build-kit incremental --build-only --target aarch64` with manifest `builds/manifests/20261209T002432827389Z-37118.json`, source `e44f6eb180b686dc768a906c57757c2f20f2bd88`. Canonical artifact: `builds/InfinityOS-aarch64.iso`, 30,300,063,744 bytes (28.22 GiB). Finished December 8, 2026 at 6:36 PM America/Chicago. Release tests and ISO checksums were skipped; the focused behavioral checks above ran separately. No x86 ISO was built.

VirtualBox failed to save `infinityos-4` before packaging (`NS_ERROR_ABORT`, object not ready), leaving it aborted. Its disk was retained. After packaging, `VBoxManage startvm infinityos-4 --type gui` succeeded and `showvminfo` reported `VMState="running"` at 00:37:03 UTC December 9 (6:37 PM December 8 local). This was a normal restart, not recovery of the unsaved session. The installed disk was not updated from this ISO.

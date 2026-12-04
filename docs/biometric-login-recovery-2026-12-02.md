# Voice and face login recovery

## December 3: guest-only capture handoff

The user requested an InfinityOS-only fix and an ARM-only ISO. VirtualBox,
its configuration, and the running VM remain unchanged. The desktop direct
audio pipeline, speech models and recognition implementation are unchanged.

Previously, login renewed and drained the microphone while recognizing the
already-complete two-second recording, potentially for the entire 45-second
phrase phase. Login now closes capture immediately after filling its private
recording. Recognition waits for confirmed physical shutdown; adapter lock
contention leaves it pending for at most two seconds within the existing phase
deadline. Failure to confirm shutdown fails the attempt without submitting PCM.

Stopping capture retires its original capability. A separate, nondelegating
capability authorizes recognition of the saved recording under the same login
owner and expires no later than the existing phase deadline. Transcript delivery,
cancellation, account changes and failures retire it. Login does not renew or
read the microphone during recognition. Enrollment retains its existing capture
session behavior.

The phrase and speaker checks still use the exact same captured PCM and timestamp.
Both must pass before fresh face verification for the selected account. A wrong
phrase starts a fresh recording only after retiring recognition authority, and
does not extend the original 90-second attempt. Thresholds are unchanged.

The production coordinator harness (`tools/voice-identity-host-test.rs`) exercises
the real login coordinator, capability manager, encrypted enrollment, PCM
conversion and ordered proof with deterministic device, recognition and worker
boundaries. The audio adapter harness separately exercises the production driver
and handoff under actual adapter lock contention with a deterministic HDA device.
These are behavioral checks, not speech-inference or installed-login acceptance.

Focused runs passed through the build kit on December 3:

| Scope | Result | Manifest in `builds/manifests/` |
| --- | --- | --- |
| Production login coordinator and included component tests | 21 passed | `20261203T182654490061Z-28843.json` |
| Production audio adapter and handoff | 8 passed | `20261203T182530562641Z-28620.json` |
| Existing speaker policy and combined login proof | 2 + 11 passed | `20261203T182347948043Z-28210.json` |

The coordinator tests also exercise expiry between provider polling and transcript
delivery. Delivery errors fail the attempt with the normal retry cooldown instead
of reopening capture. A foreign provider's ready result, PCM and capability remain
owned by that provider. The standard `voice-identity-test` target includes the new
production coordinator harness.

A December 3 read-only process sample again found the host capture connector
spinning and guest threads waiting on its device lock. Evidence is retained at
`builds/validation/biometric-login-dec03/virtualbox-before.sample.txt`; the
contemporaneous screenshot displays the voice mismatch retry state. Neither
proves the precise guest transition that triggered the host fault. This change
removes unnecessary capture activity during recognition; it cannot release an
already-deadlocked host lock or establish that all host capture triggers are
eliminated. End-to-end spoken login on the new ARM image remains a separate
acceptance item.

## Report and current host evidence

The reported login button remains on “Checking your sign-in phrase…” after
the expected greeting, without visible input feedback. Read-only sampling of
the running `infinityos-4` VirtualBox process on December 2 captured:

- `EMT-0` waiting in `PGMPhysRead -> PDMCritSectEnter`.
- `EMT-7` waiting in the device timer's critical section.
- `MixAIO-2` repeatedly executing the CoreAudio capture connector at
  `VBoxDD.dylib` offset `0x1abd3c`.

The installed host is VirtualBox **7.2.16 r174877**, Darwin ARM64. The sample is
`builds/validation/biometric-login-dec02/virtualbox-live.sample.txt`. The user's
VM, disk, permissions, microphone setting, and installed VirtualBox binaries
were not changed to obtain it.

These stacks match the previously isolated host audio no-progress mechanism
documented in [the October investigation](desktop-first-login-freeze-2026-10-07.md).
The sample does not expose the exact callback buffer arguments. The existing
source regression exercises the one-frame and successful-zero-byte cases that
cause this lockup, independently of the guest login code.

The source repair is already retained in
`third_party/patches/virtualbox/audio-capture-progress.patch`: accept a complete
single frame in CoreAudio and return from the connector when a successful read
makes no progress. This task does not change that protected patch. A guest
watchdog cannot release the host device lock. Rebuilding InfinityOS cannot
install a repaired VirtualBox host library.

## Acceptance checklist

- Show actual login-owned microphone input inside the saved biometric action,
  with distinct preparation, phrase, voice, and face verification feedback.
  Preserve the authored button, reduced motion, and password interaction.
- Wait for a ready recognizer before opening the login microphone; use existing
  bounded recovery APIs after a failed recognizer. Do not alter the desktop
  speech engine, models, capture, synthesis, or playback implementation.
- Keep a single bounded attempt budget with fresh greeting and speaker
  verification from the same recording before the selected account's face.
- Retry deferred automatic admission after cleanup with the existing cooldown;
  never bypass password activity, account changes, or enrollment requirements.
- Verify typed lifecycle/proof behavior and native/Studio button pixels.
- Exercise microphone-enabled installed login using the new guest image before
  claiming the reported freeze resolved. Installed-runtime acceptance remains separate
  from source regression, kernel compilation, and installer packaging.

## Focused behavioral evidence

`./build-kit run sh -ec 'make voice-identity-test && python3 tools/virtualbox-audio-fix/test.py'`
passed on December 2, recorded in
`builds/manifests/20261202T202953989128Z-17865.json`:

- Two speaker policy tests preserve enrollment consistency and combined-match
  rejection thresholds.
- Ten typed login tests cover same-account ordered factors, encrypted vault
  integrity, deferred admission, password suppression, recovery/readiness,
  foreign recognizer occupancy, deadlines, and repeated incorrect greetings.
- Original upstream capture functions reproduce the one-frame failure and
  zero-progress timeout. All eight patched cases pass with AddressSanitizer and
  UBSan, including partial transfers, errors, empty/disabled input and lock
  release. Results are in `build/virtualbox-audio-fix/result.json`.

These tests do not exercise a real microphone or verify login duration in an
installed VM. The user declined host changes; the host application remains unchanged.

The final recognition progression regression adds an eleventh typed login case:
live foreign recognition stays owned by its caller, while the existing provider
poll drains expired work before login admission. All eleven passed in
`20261202T203240414105Z-19377`; that combined run subsequently failed a Studio
compile dependency, so its overall manifest is **failed**, not an ARM build pass.

Native button verification passed through
`./build-kit studio-login-voice-feedback-tests`, manifest
`20261202T203229261541Z-19289.json`. Production frames at 1024×768 and 1920×1080
verify amplitude, quiet-state stability, distinct activity, reduced motion,
exact outside-button pixel equality and retained/full repaint equality. The
saved button and an explicit authored material/geometry override are exercised.
Reference/state contract: `assets/ui-design-kit/default/login-editor.md` and
`voice-interaction-v2-reference.png`. Actual frames:
`builds/validation/login-voice-feedback/1920-listening.png` and
`1920-stage-3.png`.

After the narrow Swift control initializer correction, all six Studio login
tests passed with manifest `20261202T203851735194Z-20442.json`. These render the
same native painter through the Studio transport, including a moved button and
reduced-motion states. They establish component behavior and preview rendering,
not installed microphone or complete-login acceptance.

The ARM installed kernel compiled and linked successfully through
`./build-kit run make build/aarch64/installed-kernel.elf`, manifest
`20261202T203504014839Z-19983.json`. The earlier Swift dependency failure is
resolved. This is compilation evidence, not an installer or installed-login
acceptance claim.

## Latency inspection

Recognition preparation now precedes microphone admission; its separately
bounded preparation wait is visible. Capture, greeting recognition, speaker
verification and face verification share the original 90-second proof lifetime.
Recapturing an incorrect greeting does not renew that lifetime. No voice or face
threshold is relaxed. The intended improvement is removal of wasted cold-engine
and poisoned-engine attempts, not a claimed end-to-end timing result.

`INFINITY_LOGIN_VOICE_TIMING` is a retained, versioned numeric diagnostic record
for an installed guest debugger. It contains phase timestamps, remaining budget,
recognizer status and sample count, never account names, transcripts, raw audio,
embeddings or comparison scores. Read an even sequence value before and after
copying the record and accept only matching sequences. Fields are:

| Index | Value |
| --- | --- |
| 0–3 | ABI version, sequence, presentation phase, sample time (ns) |
| 4–9 | Admission, ready, PCM complete, phrase accepted, speaker accepted, face accepted (ns) |
| 10–11 | Most recent voice-phase deadline (ns), combined proof time remaining (ms) |
| 12–15 | Recognizer state, signed error encoded as u64, worker present, captured sample count |

Measure these stages on the updated installed guest before tuning recognition
or claiming physical-device latency acceptance.

## Capturing a recurrence on macOS

While the login screen is frozen, run `python3 tools/capture-vbox-stall.py infinityos-4` on the host. Substitute the running VM name or UUID. The collector records two seconds of host thread stacks, the last 64 KiB of the VirtualBox device log, the VM UUID, host process ID, timestamp, and VirtualBox build under `builds/validation/virtualbox-stalls/`. It works without guest input, serial logging, or a VM restart.

On December 4 the installed 7.2.16 r174877 host again showed EMT-0 waiting for a device critical section in a physical memory read while MixAIO-2 repeatedly executed the capture loop at VBoxDD offset 0x1abd3c. This identifies the host stall signature. Testing the retained source fix and running the same login screen on QEMU are separate checks. Verifying recovery on this configuration requires a repaired VirtualBox host with microphone input enabled.

### Repaired host verification on December 4

A private ARM build of VirtualBox 7.2.22 loaded the patched VBoxDD device library. The test used a separate service, VM registry and cloned disk on the Mac that exhibited the freeze. The installed copy of VirtualBox stayed at 7.2.16.

- The installed InfinityOS login screen remained idle for 480 seconds. Typing seven characters changed 1,547 pixels in the password field. Erasing them returned the field to its original pixels.
- A second ARM guest on the same host exercised HDA capture with the pointer stationary. It received 15,876,000 frames in 360 seconds at 44.1 kHz. The longest interval between reads delivering samples was 117 ms. The probe counted 31,689,020 nonzero stereo samples and retained only aggregate measurements.
- All eight native regression cases passed with address and undefined-behavior sanitizers, including the zero-progress backend and single-frame tail cases.

Local evidence is under `builds/validation/repaired-vbox-dec04/`. The capture build manifest is `builds/manifests/20261204T215140056351Z-23457.json`. The login clone had no confirmed dual-biometric enrollment. Testing a simultaneous face and voice sign-in under the repaired host remains open.

# Login microphone feedback — 2026-12-08

The login waveform previously depended on biometric capture, while the fallback speech listener was stopped. Unenrolled accounts therefore had no amplitude source.

A separate login-only meter now obtains a bounded AudioInput lease for the selected account without recognition, authentication proof or audio persistence. It yields to biometric capture, retries device admission at a bounded rate, and revokes its lease on account changes and login exit. Native ARM64 and x86_64 share the implementation; audio drivers, speech engines, wake policy and desktop conversation remain unchanged. The user's explicit request authorizes this login-meter capture scope only.

The existing sapphire button shows “Biometrics Not Available” independently from its microphone envelope when face/voice configuration is unavailable. The native-face feature is no longer required for login metering. Existing wallpaper and success choreography remain separate.

Acceptance: `builds/manifests/20261208T204700707377Z-32097.json` passed. Behavioral coverage includes unenrolled lifecycle, account switch, exclusive capture ownership, renewal failure, expiration and repeated cleanup; production pixel coverage includes quiet/speaking, reduced motion, availability changes, retained repaint equivalence and unchanged pixels outside the authored control. The production screenshot `builds/validation/login-voice-feedback/unavailable-listening.png` was visually reviewed. These use deterministic injected amplitude and a fake capture backend, not a physical microphone or installed-VM proof.

VirtualBox inventory at delivery preparation contained no running VM; `infinityos-4` was no longer registered. No VM was stopped, replaced or re-provisioned by this change. Live VirtualBox microphone acceptance remains for user testing.

ARM delivery: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`, 30,300,063,744 bytes. Manifest `builds/manifests/20261208T204852906008Z-32397.json` passed; source `b8aedc39`; finished `2026-12-08T21:00:58.247169+00:00`. Command: `./build-kit incremental --build-only --target aarch64`. Release tests/checksums were skipped; x86 runtime and real microphone acceptance remain unverified.

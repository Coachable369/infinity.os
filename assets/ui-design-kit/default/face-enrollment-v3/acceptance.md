# Facial scanner validation — 2026-12-04

The shared production painter and Studio transport passed through
`./build-kit studio-face-scan-tests`. Manifest:
`builds/manifests/20261204T181900420860Z-90721.json`.

## Behavioral evidence

- 12 typed motion tests: signed poses, eased turns, full revolution and seam,
  repeated verification stages, retry/pause, saved state, reduced motion,
  hidden reset, bounded cadence and stalled/regressing clocks.
- Native framebuffer checks: actual enrollment-state mapping, capture/photo
  feedback, rigid geometry and occlusion, authored opacity, transparent gaps,
  moving surface scan, clipped damage, exact repeated-frame restoration and
  partial repaint restoration. Native captures cover 1280×800, 1672×941 and
  1920×1080; thumbnail feedback also exercises 3840×2160.
- Two Swift tests rebuilt and exercised the native helper: front/left/right,
  verification, completion, time bounds and reduced motion. Changes stay within
  a relocated authored mask frame and do not mutate its document.
- Sixty full-turn frames took 411 ms in the optimized host harness. This is a
  host measurement, not an installed-guest frame-time claim.

## Visual review

Reviewed the production front and angled poses, active/quiet material samples,
and verification keyframes against `reference.png`. Natural mask proportions,
signed nose direction, transparent triangles, white nodes and blue connectors
are visible. A narrow navy keyline preserves edges over the bright wallpaper.
The initial faint nodes were corrected after inspecting their actual blended
pixel values; scan light remains confined to facial geometry.

The existing canonical mesh has different triangulation from the AI-generated
illustration. Its reverse view is the inside of an open face mask, not a skull.
No numerical visual-fidelity percentage is claimed. Exact generated-reference
pixel parity is not established.

Production evidence, generated directly by the painter:

- `builds/validation/face-enrollment-v3/native-1280-front.png`
- `builds/validation/face-enrollment-v3/native-1672-right.png`
- `builds/validation/face-enrollment-v3/material-active.png`
- `builds/validation/face-enrollment-v3/verification-keyframes.png`
- `builds/validation/face-enrollment-v3/verification.gif` (60 sampled frames)
- `builds/validation/face-enrollment-v3/studio/`

## Packaging and runtime boundary

The motion and painter are shared kernel code for both architectures; the
existing canonical mesh remains embedded in both live and installed kernels.
The recursive design-kit packaging and byte-parity assertion cover this new
reference directory without adding a runtime sprite dependency.

Real-camera capture, installed enrollment and guest animation timing have not
been exercised in this change. Authentication, recognition thresholds, camera
lifecycle and the frozen audio pipeline are unchanged. An installer build does
not establish those runtime acceptance items.

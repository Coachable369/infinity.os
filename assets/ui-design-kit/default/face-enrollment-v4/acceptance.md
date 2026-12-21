# Facial workspace verification

Implemented the approved left guide / right enrollment layout in the saved
configuration document, compiled template and Studio factory defaults. Stable
bindings retain native actions, live camera, accepted photos and the existing
pose animation. Studio edits are not overwritten by the migration.

## Behavioral evidence

- `studio-face-scan-tests`: 12 motion tests, native framebuffer capture/pose,
  opacity and bounded-damage checks, camera clipping/invalid-buffer checks,
  plus two Studio native pose/time/reduced-motion checks.
  Manifest: `builds/manifests/20261221T191138917446Z-62243.json`.
- Enrollment lifecycle: 18 tests passed, including rejected views, retake,
  timeouts, stale results, cancellation, durable save and verification.
  Manifest: `builds/manifests/20261221T191301652693Z-62660.json`.
- Five Studio tests passed: editable geometry and undo, migration preservation,
  left/right separation, codec round trip, and exact facial binding/style
  comparison of the saved document with the packaged template after active
  UIKit token resolution. See `builds/validation/face-enrollment-v4/studio-parity-3.log`.

## Camera and visual review

The same 640x480 host benchmark measured 373 us/frame before and 234 us/frame
after row reuse (about 37% less raster time). This is host raster cost, not
capture latency or an installed-device performance claim. Opaque upscaled rows
reuse packed pixels. Invalid/overflowing buffers do not write. Transparent or
overlaid authored previews use ordinary compositing rather than overwriting
layers or accumulating alpha on repeated live frames.

Reviewed `builds/validation/face-enrollment-v4/native.png` against `reference.png`.
The left panel and right-hand camera, identity, pose cards and navigation now
follow the approved arrangement. A subdued shared glass workspace preserves
contrast over the bright wallpaper. Native camera evidence replaces the concept
portrait; empty preview is shown honestly. The existing canonical mesh topology,
font rasterization and currently selected UIKit materials differ from generated
artwork. Exact reference pixel parity / a 95% per-element fidelity claim remains
open. Circuit animation is suppressed on this screen to prevent restoring trace
pixels over camera evidence and controls.

Real-camera installed enrollment, both-architecture installed acceptance, and
installer publication are separate gates; these host checks do not establish them.

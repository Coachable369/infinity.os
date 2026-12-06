# Desktop repaint and pointer responsiveness

The desktop's transient layers were painted again after every scene update,
outside the reconstructed damage clip. An unchanged Preview, clipboard menu,
drag highlight or drop compass could therefore blend over its existing pixels.
Visible drag/compass state also reported damage when nothing changed. Since
software composition runs on the input thread, this unnecessary work delayed
the next pointer dispatch.

The shared renderer now composes these layers once, in their existing order,
inside the reconstructed scene region. Unchanged publications emit no damage;
unrelated clips skip the layer before traversing its contents. PNG preview
painting visits only clipped pixels. A real update intersecting blurred Preview
restores its complete sampling region before composition; idle and unrelated
updates do not expand to the preview. Menus retain the underlying application
stack, and clock/editor caret shortcuts preserve intersecting overlays.

Application caches now distinguish desktop chat revisions from app content.
Chat progress and a settled motion frame no longer discard application pixels.
Task Manager updates retain their existing owner-region invalidation instead of
using the top-bar second as a global application-content change.
Explicit AI preference changes still invalidate Settings. Menu dismissal falls
back to reconstruction whenever a changed backdrop has invalidated its saved pixels.

Deferred scene batches now retain the existing fast-motion hint until actual
painting. Nested input drains, cursor-only updates and postponed background
frames cannot lose that hint. The following ordinary scene uses normal blur.
Input events, service cadence, audio, artwork and saved appearance preferences
are unchanged.

## Verification

- `./build-kit run sh tools/desktop-repaint-test.sh`: nine input-batching checks,
  production overlay pixels with default 88% opacity/4-pixel blur and no blur,
  one-shot damage, underlying changes, movement, dismissal and cache ownership.
  Manifest: `builds/manifests/20261206T090223144711Z-18935.json`.
- Across 120 unchanged overlay publications, no additional damage or paint work
  is submitted. Across 120 independent widget revisions, the production retained
  application surface paints once while still compositing the current backdrop.
- Reference/full composition and damaged composition compare every pixel.
  Host capture: `builds/validation/desktop-repaint/translucent-overlays-default-blur.ppm`.
- The existing pre-fix installed archive and native objects are preserved under
  `builds/validation/desktop-repaint-dec06/baseline-inputs/` for a separate QEMU
  link. Manifest: `builds/manifests/20261206T090306205050Z-19070.json`.
- The updated installed ARM kernel compiled and linked successfully through
  `./build-kit run python3 tools/desktop-repaint-arm-link.py current`.
  Manifest: `builds/manifests/20261206T091525506701Z-20931.json`. Its frozen audio
  native object matches the preserved baseline. Concurrent Bonsai native changes
  are recorded separately in the input receipt; desktop observations do not run inference.

Installed pointer timing, remaining application blur behavior, and installer
delivery remain pending. Host pixel checks are not evidence of VirtualBox frame
rate or installed latency. Private observations use a cloned disk and retain its
existing loader; they do not prove a fresh installation or new firmware behavior.

# Image node progress and inline results — December 6, 2026

## Acceptance checklist

- Keep background image generation on the existing authorized node lifecycle.
- Update one node-specific conversation entry with actual stage and step counters.
- Retain the committed image artifact and display it inside the AI widget.
- Preserve concurrent conversation, drafts, saved output and owner/session boundaries.
- Use the user-selected 1024px default while retaining explicit 512px drafts.
- Verify behavior, production-rendered pixels and a private installed guest separately.
- Deliver only an updated ARM installer with the requested build-only settings.

## Root cause and implementation

The node already received real worker progress, but stored it only in its hover
history. The parent conversation retained a generic startup acknowledgement.
Completion discarded the node's typed artifact, and the widget delivery path
excluded Agent-origin jobs. The old image-result card had no inline image region.

Image nodes now update a stable keyed conversation entry. Actual loading,
description encoding, denoising steps, pixel rendering and saving states replace
that entry. Identical snapshots and repeated node inspections do not append more
messages. A new entry follows the conversation end; subsequent progress updates
preserve the user's reading position. The foreground response and composer remain
independent. Voice acknowledgements retain the existing speech handoff lifecycle.

The node retains its immutable artifact after process release. The widget receives
that owned result once and displays an aspect-fit image using the existing kit
card, controls and read-only preview recipe. Open image opens the full saved file;
Dismiss leaves the file intact. Compact cards place the image beside the actions.
PNG/BMP decoding occurs once outside painting into a bounded thumbnail cache.
Permission, account, session, object and version are checked before and after
reading. Cross-session content and stale receipts are rejected; private pixels
are erased when their identity changes. The independent file-preview window is
not used as scratch storage.

No new model, artwork, framework or audio-pipeline change is included. Subject
quality and the approved resolution change are recorded separately in
[the fidelity report](image-fidelity-2026-12-06.md).

## Evidence and open work

- Initial runtime contract passed: `builds/manifests/20261207T022208087778Z-44658.json`.
- Initial combined behavioral checks passed:
  `builds/manifests/20261207T022415586750Z-45146.json` (node phases, duplicate
  suppression, concurrency, receipt routing, PNG/BMP pixels, cache isolation,
  service lifecycle and semantic image intent).
- Final behavioral checks, including new-entry scrolling and preserving position
  during subsequent updates, passed:
  `builds/manifests/20261207T023621547041Z-46323.json`.
- The first painter check exposed an insufficient image area in the smallest
  authored transcript. The compact layout was corrected. A subsequent harness
  correction restored the same backdrop before each complete composition rather
  than painting antialiased edges twice. Strict pixel-region assertions remain.
- Final production painter passed:
  `builds/manifests/20261207T024027397321Z-47049.json`. Native complete-state images
  at 1024x768, 1920x1080 and 2560x1600 were visually reviewed. Previews and controls
  fit; changed pixels stay inside the card, and adding/removing image pixels
  changes only the image region. Header and composer remain unchanged.
  Captures: `builds/validation/image-generation/widget-{1024,1920,2560}-complete.png`.
  The preview fixture is packaged wallpaper, not a model-generated image.
- An immutable ARM installed kernel was linked successfully with the image
  changes and the separately validated Bonsai planar optimization:
  `builds/manifests/20261207T024218058240Z-47200.json`.
- The first private installed interaction stopped before generation because the
  shortcut did not focus the composer. The harness now clicks the published
  composer bounds before typing. That incomplete run is recorded in
  `builds/manifests/20261207T024456939945Z-47639.json`; it is not delivery evidence.
- The retry reached real Agent-origin image generation in the disk-only guest.
  Its production screenshot shows one updating `Node 1` entry with the actual
  sampling step and an available composer. It failed during final decoding:
  `builds/manifests/20261207T024857022301Z-47693.json`.
  Reading the failed clone's actual EFI manifest and binary P5 descriptor confirmed that the historical
  fixture retained the original VAE model (`a1ff2c...`, 3,762,680,480 bytes),
  whereas the current package and passing native probes use the FP16-safe VAE
  model (`b30756...`, 3,929,988,160 bytes). Kernel-only replacement was insufficient.
  The harness now refreshes only the private clone's image-model shards and
  notices from the existing current package and verifies their disk bytes before
  boot. This does not alter the baseline, user VM, text models or audio payload.
- The first refreshed-payload attempt passed model verification but QEMU rejected
  an overlong Unix socket path before boot
  (`builds/manifests/20261207T030256031332Z-49119.json`). The harness now rejects
  overlong run names before preparation; the retry uses a shorter path.
- The corrected private installed run passed:
  `builds/manifests/20261207T030358121837Z-49234.json`.
  It used the combined frozen image/Bonsai kernel from
  `builds/manifests/20261207T025656787471Z-48454.json`, authenticated with no ISO
  attached, verified the current image payload, generated a real Agent-origin
  512px PNG and retained its owned versioned artifact. Production screenshots
  confirm the actual thumbnail inside the widget, Open displaying the full saved
  image, and Dismiss removing the card while preserving the saved-message entry.
  Keyboard focus transitions passed. The baseline disk identity stayed unchanged.
  Evidence: `builds/validation/image-feedback-installed/current-dec06/result.json`;
  screenshots: `node-1/inline-image-{complete,opened,dismissed}.png` in that directory.
  This is a disk-only private installed-clone check, not a fresh installation or
  an update of the user's VM. The 512px delivery fixture is separate from the
  exact-prompt 1024px native quality comparison.
- ARM-only installer packaging passed with
  `./build-kit incremental --build-only --target aarch64`:
  `builds/manifests/20261207T031138203593Z-49547.json`.
  The updated canonical installer is `builds/InfinityOS-aarch64.iso`,
  23,555,622,912 bytes, written at 2026-12-07 03:20:33 UTC (December 6, 21:20:33
  America/Chicago). The build used source `df2aa1352ddf73b2f2eb85b27451b3e12b7d183c`,
  including the validated Bonsai changes coordinated with the other chat.
  Release tests, packaging/parity checks and checksum generation were skipped as
  requested; x86 was not built. This is an incremental installer build, not a
  clean full release or fresh-install acceptance. Building it does not update
  the user's installed VM.

One native quality run was interrupted while another authorized chat
saved the user's running VM, to avoid competing for host memory. This interruption
is not a model-quality result or a usable performance measurement. The subsequent
completed run and its actual subject limitations are in the fidelity report.

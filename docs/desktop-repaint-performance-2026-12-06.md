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

Installed observation exposed a second cause: the AI indicator's unchanged,
zero-input Starting/Listening state still requested thirty paints per second.
Sampling now remains on its existing clock, while a separate visual-state
decision requests paint only for actual activity or lifecycle transitions.
Loading orbits, generation, meter activity/decay and one final glow cleanup
retain their damage. Deferred legitimate damage survives silent sampling ticks.
The existing voice poll still publishes phase/status transitions independently.

## Verification

- `./build-kit run sh tools/desktop-repaint-test.sh`: nine input-batching checks,
  production overlay pixels with default 88% opacity/4-pixel blur and no blur,
  one-shot damage, underlying changes, movement, dismissal and cache ownership.
  Manifest: `builds/manifests/20261206T090223144711Z-18935.json`.
- The final focused pass also includes six animation checks, including 120
  unchanged zero-meter sampling ticks with no repaint request, activity/decay,
  loading/generation and deferred cleanup. All fifteen state tests and the
  production glass/cache pixel contracts passed.
  Manifest: `builds/manifests/20261206T094353189548Z-24129.json`.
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

## Installed observations

Manifest `builds/manifests/20261206T093201139217Z-22471.json` contains the initial
updated and baseline Preview runs. Both authenticate without ISO media and
deliver all 24 Preview pointer movements. The updated glass retains blurred
Navigator content; the baseline has already accumulated to an opaque appearance
by the first capture. Both subsequent six-second captures remain stable across
the full 800x560 Preview rectangle. The saved BMP is an old black fixture, not an
image-generation acceptance sample.

That initial comparison did not establish a performance gain: the updated
Preview still presented 182 frames in six seconds (median 28.27 ms) versus 187
(16.14 ms) before, because correct blur reconstruction exposed the cost of the
unchanged AI indicator frames. The visual-activity followup above addresses that
observed remaining work. The final installed recheck passed after a successful
ARM compile (`20261206T094434392132Z-24288`).

Final installed manifest: `builds/manifests/20261206T094717288094Z-24598.json`.
Results and captures: `builds/validation/desktop-repaint-dec06/after-settled/`.

| Preview scene measurement | Original baseline | Final updated renderer |
| --- | ---: | ---: |
| Completed idle frames in six seconds | 187 | 6 |
| Idle frame median / p95 | 16.14 / 24.01 ms | 0.499 / 1.005 ms |
| Pointer frame median / p95 | 25.63 / 29.23 ms | 0.113 / 0.497 ms |
| Observed pointer transitions | 24 of 24 | 24 of 24 |

The full 800x560 Preview rectangle has zero changed channel bytes between the
final opened and idle captures. Visual review confirms the same restored glass
substrate, with the AI header still displaying Preparing. The six remaining
idle frames service the ordinary clock updates. These are rendering durations,
not end-to-end mouse latency.

Initial bare desktop frame medians were effectively unchanged (0.49 ms idle,
0.039 ms pointer). Host submission-to-observation intervals include QMP transport
and polling and do not establish native mouse latency. Earlier setup failures
were preserved separately; the final helper selects the saved object through
typed Navigator state and its native Preview action. The old direct `preview`
command is missing from the command registry and is not used as acceptance.

Host pixel checks are not evidence of VirtualBox frame rate or installed latency.
Private observations use a cloned disk and retain its existing loader; they do
not prove a fresh installation or new firmware behavior. Generic partial blur
optimization across arbitrary overlapping application layers remains outside
this change; correctness requires reconstructing intersecting Preview glass.

## ARM installer handoff

`./build-kit incremental --build-only --target aarch64` completed successfully
at 2026-12-06 10:00:41 UTC (04:00:41 CST), using source commit `1b43353d`.

- ISO: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`
- Size: 23,555,622,912 bytes
- Manifest: `/opt/codebase/infinity.os/builds/manifests/20261206T095151230977Z-24818.json`
- ARM only; release tests, parity gates and checksum generation skipped as requested.
- Incremental packaging, not a clean full-release claim. The installed checks
  above used private QEMU clones; no user VirtualBox VM was changed or tested.

The ISO includes the validated Bonsai changes through `fd707b5c` along with the
desktop fixes. Those inference measurements are recorded separately in
`docs/bonsai-performance-2026-12-06.md`.

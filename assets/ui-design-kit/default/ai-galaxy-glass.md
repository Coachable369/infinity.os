# AI galaxy glass — visual specification

Generated December 1, 2026 with the built-in image generator. Reference:
`assets/ui-design-kit/default/weather-night-reference.png`. Master:
[`ai-galaxy-glass-source.png`](ai-galaxy-glass-source.png) in this folder.
[Generation and refinement prompts](ai-galaxy-glass-prompt.txt).

Gap: the kit has Weather glass and a shared silver-smoke lightmap, but no galaxy
glass backdrop. Add one AI-specific material; keep silver smoke active for
Overview and Settings.

- Match Weather's existing outer coverage mask and quiet edge, with no extra
  sapphire panel stroke. Use the same physical corner scale at matched widths;
  preserve corner height when the AI panel is taller than Weather.
- Reuse Weather's downward shadow, six-dot grip and current transparency slider,
  including all quarter-step values and full transparency.
- The galaxy artwork is midnight/sapphire optical glass, sparse blue-silver
  stars and muted violet dust in the lower-right half. Header and left text
  column stay quiet. Native text remains above the artwork.
- Keep the current runtime-bound AI widget geometry, heading, model selector,
  timeline, composer, send controls and typography. No audio/voice asset or
  behavior changes. Keep all existing focus, hover, drag, minimized, loading,
  cancellation and input states.
- December 26 polish: the saved AI panel, waveform plate, model selector,
  conversation, composer and send surface have zero border opacity. Retain
  their fills, geometry and runtime bindings; remove the pale enclosing frames.
  The factory galaxy surface remains unchanged when its border is disabled.
- Static artwork at every state and in reduced-motion mode. Preserve existing
  activity animation without changing timing or invalidation.
- Default and recognized legacy factory panel recipes use the Weather mask;
  user-customized material/border/image recipes continue to be honored.
- Studio must edit the actual native surface and preview draft galaxy artwork.
  Save/reload and installed generation must carry the same asset.

Acceptance: compare shared edge coverage at matched width/scale and all opacity
stops; assert unchanged Weather pixels before/after the shared helper; render
actual native AI scene3/role2 and full foreground at fixed data/scale; compare
Studio/native artwork pixels and review a side-by-side Weather/AI capture.
Verify custom frame/image recipes remain authoritative. Keep installed target
acceptance separate from host proof and document any open release gates.

Export the master at 512 × 768 using premultiplied-alpha Lanczos resampling and
the shared native V4 bitmap encoder with explicit RGBA masks. Keep the full
galaxy material opacity; the renderer applies Weather's corner coverage and
the user's widget transparency. The runtime asset is `ai-galaxy-glass.bmp` and
the editable UIKit catalog entry is `desktop.ai.galaxy` (Galaxy glass).

The master supplies the material, while the existing native widget supplies
all content, typography and interaction states. No text, symbols or fake
controls are baked into the image. Studio imports and unsaved UIKit drafts
are projected through the same native surface sampler as the installed OS.

Native review, December 1: [1280 × 800 production painter capture](../../../docs/design/spatial/ai-galaxy-native-preview.png).
This is a fixed-data host render with Chicago weather and an idle AI conversation,
using the saved desktop geometry. Both 1280 × 800 and 2560 × 1600 captures were
reviewed. Galaxy detail remains visible through the conversation surface; the
outer edge has no separate panel stroke. Existing interior controls retain their
authored styling. These captures do not represent an installed-VM acceptance run.

`./build-kit studio-ai-widget-native-tests` verifies the original Weather pixels,
shared corner coverage, every transparency stop, custom frame/image authority,
normal/minimized panels and partial redraws through the native painter. Its
successful receipt is `20261202T034211670964Z-67434`. Both exact factory palette
pairs are covered; mixed or customized pairs retain their explicit styling.

Studio package receipt: `20261202T034108869262Z-67057`.
`studio-ai-galaxy-tests` verifies an unsaved UIKit import reaches the actual
native background, preserves control bindings and restores identical pixels
on undo (`20261202T034334520897Z-68102`). The three artwork ownership/export
tests passed (`20261202T034021628109Z-66902`), as did nine live/installed payload
tests (`20261202T034212093624Z-67458`) and 24 bounded ISO-update tests
(`20261202T034341740127Z-68194`). These artifact tests use isolated fixtures;
they do not publish an installer.

The shared source is used by both architecture ports. Fresh ARM64/x86_64
installer generation and installed-runtime verification remain open release
gates. The concurrent editor verification's existing test media predates this
artwork; it must not be presented as containing the galaxy change.

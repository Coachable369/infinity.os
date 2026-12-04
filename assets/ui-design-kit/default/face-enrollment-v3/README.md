# Facial enrollment — posed blue-white scanning mask

The generated `reference.png` and `generation.md` establish the visual target
before implementation. Reuse the existing canonical 468-vertex face patch,
Precision controls, wave wallpaper, Inter typography, camera and photo cards.
The missing component is state-aware rigid rotation and surface-bound scanning
in the authored right-hand `faceMesh` region. No new control family is needed.

## Geometry and material

- Keep the authored `faceMesh` frame editable. Fit one perspective projection
  uniformly within it, with consistent scale and center across every yaw.
  Never stretch a bitmap or scale X/Y independently.
- Thin sapphire-blue triangulation, ice-white nodes and restrained blue glow.
  A narrow translucent navy under-stroke keeps the connectors and nodes legible
  over the existing bright wave wallpaper without adding a panel or face fill.
  Triangle interiors remain transparent; no opaque porcelain face remains
  underneath. Depth testing hides far-side edges behind the visible surface.
- Scan lines have a narrow white core and soft blue falloff. Clip the light to
  the projected facial surface. It must not sweep across empty panel space.
  Front scan covers forehead through chin; side scans emphasize the requested
  cheek while keeping the complete mesh readable. Verification covers the full
  surface during a complete revolution.
- Existing authored `faceSprite` is a compatibility illustration when no
  `faceMesh` binding is visible. When a procedural mask is present it replaces
  that sprite; ordinary custom image layers remain unaffected. Restore a clean
  backdrop for each frame so no static face or accumulating trails remain.

## State and motion contract

| Enrollment state | Presentation |
| --- | --- |
| Preparing / idle | Quiet neutral mask; no acquisition claim |
| Front photo | Face forward with a traveling facial scan |
| Left photo | Smooth turn about 28 degrees toward the person's left; nose points screen-right |
| Right photo | Smooth turn about 28 degrees toward the person's right; nose points screen-left |
| Capturing / checking a photo | Hold that requested pose and continue its targeted scan |
| Rejected or paused photo | Keep the requested pose; subdue or stop scan until retry |
| Review | Return smoothly to neutral with quiet illumination |
| Verification, all three comparisons | Continuous 360-degree yaw, about 4.8 seconds per revolution; full facial scan |
| Saved | Return to neutral; decorative motion never delays success or navigation |
| Failure / cancellation | Stop active scanning immediately; never imply success |

Use roughly 600 ms eased pose transitions and the shortest angular path.
Verification comparison counters must not restart the rotation. Use monotonic
time, cap a delayed animation step at 100 ms, render at most 30 Hz and damage
only the authored mask rectangle. No allocation, model work or image decoding
in paint. Leaving the page clears animation state. Reduced motion immediately
shows the requested static angle and one stationary illumination band; final
verification remains front-facing and static.

The mask is an anonymous illustration, not reconstructed user geometry or
tracked landmarks. Verification still requires the real person to face forward.
Animation cannot alter capture authority, pose thresholds, comparison counts,
storage, biometric results, login policy, camera lifecycle or audio behavior.

## Acceptance checklist

1. Actual production renderer: front/left/right, capture/checking, rejection,
   review, verification quadrants, saved, failure and reduced motion.
2. Correct signed nose direction, uniform geometry, occlusion, blue/white
   colors, visible moving surface-clipped scan and full-turn continuity.
3. Typed controller tests: stage transitions, verification-counter continuity,
   reduced motion, hidden reset, clock stalls, no change to enrollment state.
4. Pixel checks: no writes outside mask bounds, exact repeat-frame restoration,
   no leftover static sprite, no trails, stable reduced-motion frames.
5. Reference-sized native captures plus motion preview; compare silhouette,
   density, contrast, scan width and proportions individually. Generated
   topology is not a pixel oracle for the canonical geometry. Record differences
   and do not claim an unmeasured visual-fidelity percentage.
6. Shared native/Studio presentation, unchanged editable geometry and bindings,
   mesh included in live and installed kernels and installed design-kit payload.
   Build success is not real-camera or installed runtime acceptance.

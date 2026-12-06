# Borderless frost dock v2

Reference: `reference.png` (AI-generated from the user's December 5 desktop screenshot).
This explicitly supersedes the cyan dock rim and stationary-hover clauses in
`../desktop-refinement.md` for the dock only. Reuse the packaged eight icon assets,
shared frost sampler, native menus, and saved per-user launcher identities.

## Geometry and states

The default authored 540 x 72 dock becomes 648 x 86.4 at a 1000 x 1000 canvas,
centered on its original center and anchored at its original bottom. Scale icons
from 46 to at least 55.2. On wide displays, use a height floor of 11% of the
eight-item width to retain the reference silhouette. Radius is 32% of panel height. No border, outer cyan stroke,
icon tile, or rectangular hover outline. Navy translucent frost samples the real
wallpaper; faint top light remains within the silhouette. Cobalt tint #092a60,
maximum opacity 82% and at least 16px blur. Broad internal highlights use
#6ab4ff over the upper 40% and #9cb4dc over the lower 36%, quadratic falloff
with maximum alpha 56/255 and 60/255 respectively; no outline is drawn. The wide infinity mark gets 160%
icon-box width for matching optical weight; its existing kit artwork is unchanged.

## Revised hover motion — December 5 evening

The existing artwork, frost and resting geometry remain the visual reference.
The user's motion correction supersedes the subtle hover scale in the reference
board: target scale is 160%, immediate neighbors 106.25%, all other icons 100%.
Lift the target by 14 logical pixels at a 55px baseline. Use a critically damped
spring (24 radians/second) retaining position and velocity when focus changes;
never restart a zero-velocity easing curve at each crossed icon. Integrate at
bounded 8ms steps, with subpixel fixed-point state, on the existing display clock.
Reduced motion immediately restores baseline geometry. Damage includes the
actual enlarged dock, the tallest hovered icon, and its tooltip. The pointer
hit targets remain stable. Settled states stop requesting redraws.

Drop over an icon to replace it. Drop in the dock's gaps or just beside either end
to add an application. Up to 16 items including the fixed launcher and Trash.
Right-click an application for Remove from Dock. Removal affects only the saved
shortcut, never the app or its launcher entry. Compact spacing after removal;
additional items expand the dock up to the display's safe width. Save after drops
and removals, preserve older layouts, and reset session-only captures at logout.

## Acceptance

Compare actual native rest, hover and reduced-motion framebuffer captures to the
three reference strips. Check silhouette, frost density, spacing, actual icons,
no border, smooth bounded motion and no trails. Test add, replace, remove, reload,
filtered/generated app identities, capacity and drag cancellation separately.
Generated art is the design target, not evidence that native pixels match it.

## Launcher clearance and repaint retention — December 6

The launcher uses the actual dock bounds. Its width extends 100 framebuffer
pixels past each side, clamped to a 16 logical pixel screen margin. Its bottom
clears the dock by 24 logical pixels plus one quarter of dock height, allowing
hover lift without overlap. Reflow authored launcher search/grid regions through
the same transform used for hit testing; retain existing artwork and materials.
Cache only unchanged glass, with exact backdrop and material invalidation. Keep
icons and hover movement independent; never cache moving content into the glass.

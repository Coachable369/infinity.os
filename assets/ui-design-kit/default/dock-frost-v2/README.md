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

Hover enlarges the target to 125% of its new baseline and its immediate neighbors
to 110%, with six-pixel target lift, over 180 ms smoothstep. Transitions start from
the currently displayed size. Reduced motion disables scale and lift and uses a
small static light below the target. Settled states do not request redraws.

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

# Global window-control styles

This extends the existing Sapphire kit and the approved regular button collection.
Gap: the kit had one circular window-control material, but no selectable family
matching the existing regular buttons. Ten new AI-generated material sheets fill
that gap. Existing window-control geometry, glyphs and actions remain shared.

## Design contract

The ten families, in atlas order, are Optical Glass, Liquid Pill, Frosted Slate,
Solid Sapphire, Porcelain, Carbon, Aurora Silk, Clear Outline, Floating Surface
and Tinted Glass. Their existing button material IDs are 4 through 13. The
collection deliberately mixes five circles (Optical Glass, Liquid Pill,
Frosted Slate, Clear Outline and Tinted Glass) with five square families
(Solid Sapphire, Porcelain, Carbon, Aurora Silk and Floating Surface).
Circular glass materials retain their matching regular-button palette and
finish; square families retain their own corner treatment.
The three columns of every source are normal, hover and pressed. Hover changes
illumination; press recesses or darkens the material. No idle animation or motion
is introduced. Reduced-motion mode has the same static states.

Controls retain 26 logical pixel square hit regions, 8 pixel gutters and 12 pixel
right inset. Minimize, maximize/restore and close retain the compositor's live
glyphs and dispatch. Porcelain uses dark glyphs; other styles choose contrast
from the rendered surface. Close is not given an unrelated destructive color.

Studio's global Window Controls popover reuses the existing global Buttons and
Window Frame pickers: shared sapphire panel, typography, selection indicator,
scrolling list, visible focus and Done action. Every family shows the three
window actions in normal, hover and pressed states. The first group supports
live pointer interaction. Selection updates shared UIKit style record 8 with
undo/redo and save/reload. Restoring Kit default preserves the original authored
circular artwork. Older documents keep that appearance until a choice is made.

## Artwork provenance and compilation

All ten retained `*-source.png` sheets were generated separately using the
built-in image generator on December 1, 2026. The reference was
`../style-collection/buttons-v2-reference.png`. Each prompt requested three equal,
blank, front-facing plates in normal/hover/pressed order matching the
named existing family, transparent background, no glyphs/text, calm centers,
fixed geometry and no external shadows. Family-specific material directions:

| Family | Generation direction |
| --- | --- |
| Optical Glass | Smoked translucent blue, thin icy rim, diagonal reflection |
| Liquid Pill | Circular sapphire liquid glass, curved reflection, blue lower edge |
| Frosted Slate | Circular frosted slate glass, diffuse matte finish |
| Solid Sapphire | Restrained solid cobalt, compact rounded corners |
| Porcelain | Warm ivory ceramic, soft internal shading, no heavy rim |
| Carbon | Charcoal matte, quiet thin steel edge |
| Aurora Silk | Satin sapphire-to-violet gradient, soft corners |
| Clear Outline | Thin steel/sapphire outline rings, empty transparent centers |
| Floating Surface | Soft raised navy satin surface, no hard outline |
| Tinted Glass | Smoky navy glass, quiet cloudy reflection, thin steel rim |

Optical Glass, Frosted Slate, Clear Outline and Tinted Glass were regenerated
as circles after the user requested an even circle/square mix. Liquid Pill was
already circular. Clear Outline uses ring-only generation to preserve
transparent centers. `catalog.json` records the stable family order and corner
recipes. The build-kit-owned compiler extracts each central plate, resamples
premultiplied RGBA, and applies the fixed family silhouette to remove out-of-bounds
generation residue. It keeps authored internal colors/reflections and alpha.
The outline's interior remains empty in all states. It does not draw replacement
material art. `extraction.json` makes source crops reviewable.

`normalized-reference.png` contains the resulting 10-by-3 material cells;
`../window-control-styles-v1.rgba` packs those exact 96-square cells. Native and
Studio sample the same bytes with alpha-weighted area filtering. The atlas ships
in Studio, both kernels and the installed DesignKit. Saved custom/default
artwork continues using the original active `window-controls-v1.rgba` contract.

## Acceptance

Verify selection, backward-compatible save/reload, undo/redo and invalid records;
compare every family/state at 1x/2x between Studio and production rendering;
check transparency, glyph contrast, stable hit geometry and window lifecycle.
Review production controls separately against the normalized material reference
and the corresponding regular-button family. Packaging and host-renderer checks
do not establish installed-runtime acceptance. Record outstanding results in the
handoff rather than treating compilation as visual proof.

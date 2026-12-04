# Facial enrollment v3 — blue-white scanning mesh reference

Generated on 2026-12-04 with the built-in `image_gen.imagegen` tool, using the imagegen skill. No CLI/API fallback or raster post-processing was used.

## Artifact and scope

- Final reference: `reference.png` (1536 × 1024 PNG).
- Original built-in output: `/Users/jonathan.mcallister/.codex/generated_images/01a1bc08-7c42-7423-9676-e485b8e10790/exec-1973c1f4-0779-4c80-ab84-31d89fc534ce.png`.
- This board defines material, pose direction and scanning appearance. It is not a runtime sprite, landmark measurement, biometric identity or exact geometry specification.
- Runtime implementation must reuse the existing 468-vertex `face-canonical-v1.mesh`, rigid 3D rotation, real perspective and surface occlusion. Generated topology and labelled angles are illustrative, not measured.
- Existing controls, camera previews, capture/verification authority and direct audio remain unchanged. This asset-only change does not establish production rendering or animation acceptance.
- The v1 and v2 assets remain active; this reference does not deprecate or remove them.

## Inputs reviewed

Read `../face-enrollment-v1.md` and `../face-enrollment-v2/README.md` before generation. Both user-supplied images were inspected with `view_image` and supplied to the built-in generator:

1. `/var/folders/xn/shz86nl53_s0vf5dmvdp1l5r0000gn/T/codex-clipboard-c2a78a75-1c6b-4452-a56f-758572b48ded.png`: luminous blue connected mesh and bright node material reference.
2. `/var/folders/xn/shz86nl53_s0vf5dmvdp1l5r0000gn/T/codex-clipboard-59a0fcdc-802e-4a65-8fbd-20ac6720cf65.png`: face proportions and triangulation reference only; rainbow palette explicitly excluded.

The supplied reference files are not copied into the kit.

## Visual review

The board has three clear large poses, with the left-turn nose pointing screen-right and the right-turn nose pointing screen-left. Natural facial volume, blue triangulation, ice-white nodes and narrow bright scan bands read clearly against navy. There is no solid white skin, rainbow palette, neck, ears, or unrelated UI.

The lower row shows the intended front/profile/reverse/profile/front rotation sequence and progressive forehead-to-chin scanning. The 180° view suggests the concave reverse mask with visible internal wirework; it is not precise depth-buffer evidence. Connector density is higher around eyes, nose and lips and does not exactly reproduce the canonical 468-vertex topology. Production comparisons must use the actual canonical mesh, especially rear-face occlusion, profile silhouette and exact rigid-rotation consistency.

## Exact generation prompt

```text
Use case: stylized-concept
Asset type: one polished InfinityOS design reference board for a reusable blue-white 3D wireframe facial scanning component. This is visual guidance, not a sprite sheet or an application screen.
Input images: image 1 is a material/color reference for luminous connected blue lines and bright icy nodes; image 2 is a reference for natural 3D facial proportions and triangulated mesh continuity only. Do not reproduce either image, and do not use image 2's rainbow colors.
Primary request: A clean landscape reference board on uniform midnight navy #03162e. Render one anonymous, gender-neutral face MASK, forehead through chin, with real nose and cheek depth and natural human facial proportions. No skull, no scalp dome, no ears, neck, shoulders, solid skin, porcelain or white face fill. Every face is composed solely of a coherent triangular network of fine sapphire-blue connectors and small sharply luminous ice-white vertex nodes, with dark transparent triangle interiors. Approximately 468 vertices in the face patch, reasonably dense but visually legible, not a sparse angular robot. Quiet blue rim luminosity, restrained bloom; crisp lines remain distinct.
Composition: upper two thirds has THREE generously sized, evenly spaced face presentations, same physical geometry, scale, camera, and lighting. Small clean Inter-like labels below:
"Front · 0°"
"Turn left · 28°"
"Turn right · 28°"
The first face is straight-on. The second is the person's LEFT turn, so its nose points toward SCREEN-RIGHT at about 28 degrees. The third is the person's RIGHT turn, nose toward SCREEN-LEFT at about 28 degrees. Obey these directions. All are rigid 3D rotations, not flattened, squashed, skewed or mirrored flat faces. Correct surface occlusion hides the far cheek and far connectors; readable brows, nose, lips, cheekbones, jaw and chin. The complete face silhouette is inside each panel with generous margin. Top panels may have only a very subtle separator line, no invented window chrome, cards or controls.
Each large face has a narrow horizontal blue-white scan band at a different height: forehead, mid-cheek, lower face. Within the band connectors and nodes brighten icy white; outside the band the entire forehead-to-chin mesh remains visible sapphire blue. The band traverses the facial surface, not an opaque slab. Keep the illuminated plane narrow with a fine white core and restrained blue falloff.
Lower third: heading "Verification · full rotation" and FIVE smaller equally spaced keyframes labelled exactly "0°", "90°", "180°", "270°", "360°". These show this SAME physical face MASK rotating about its vertical center through one continuous full yaw revolution: frontal face at 0, strict profile nose screen-right at 90, BACK of the open face mask at 180 (the concave reverse of the same face surface, not another frontal face or an invented head/skull), opposite profile nose screen-left at 270, identical front geometry at 360. Do not invent a solid head for the rear view. Show physical depth and coherent triangular topology. The scan line advances vertically across the keyframes from upper forehead to chin, visibly covering every height over the rotation, with blue-white illumination reaching the whole displayed surface over the sequence. Do not draw circular orbit rings or extraneous diagrams.
Typography minimal, small, elegant and legible, pale ice-blue; no other prose. Preserve dominant visual attention on the face geometry. Finish as a refined technical art direction board, precise balanced spacing, no watermark, no brand mark, no unrelated UI/icon redesign.
Hard constraints: blue-white only on navy; no rainbow, green, red, warm hues, solid white skin, scan photographs, cartoon face, cosmetic makeup, metal panels, neck, ears, body, globe, or decorative particles. Do not imply measured personal biometrics: this is an anonymous decorative canonical mesh.
```


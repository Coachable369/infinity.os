"""Compile ten AI-authored window-control material sheets into the shared atlas."""
import json
import os
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw

SIDE = 96

# ------------------------=
# FUNC: coverage
# DESC: Enforces the authored family silhouette identically across interaction states.
# ------------------=
def coverage(radius, outline):
    scale = 8
    side = SIDE * scale
    mask = Image.new("L", (side, side))
    draw = ImageDraw.Draw(mask)
    draw.rounded_rectangle((0, 0, side - 1, side - 1), radius=radius * side, fill=255)
    if outline:
        inset = 3 * scale
        draw.rounded_rectangle((inset, inset, side - 1 - inset, side - 1 - inset),
                               radius=max(0, radius * side - inset), fill=0)
    return mask.resize((SIDE, SIDE), Image.Resampling.LANCZOS)

# ------------------------=
# FUNC: plate
# DESC: Extracts a centered generated plate and preserves premultiplied alpha during resampling.
# ------------------=
def plate(source, state, mask):
    width, height = source.size
    cell = source.crop((state * width // 3, 0, (state + 1) * width // 3, height))
    alpha = cell.getchannel("A")
    xs = [x for x in range(cell.width) if alpha.getpixel((x, height // 2)) > 245]
    ys = [y for y in range(height) if alpha.getpixel((cell.width // 2, y)) > 245]
    if not xs or not ys:
        raise ValueError("Generated plate does not intersect both center axes")
    bounds = (min(xs), min(ys), max(xs) + 1, max(ys) + 1)
    cell = cell.crop(bounds).convert("RGBa").resize((SIDE, SIDE), Image.Resampling.LANCZOS).convert("RGBA")
    cell.putalpha(ImageChops.multiply(cell.getchannel("A"), mask))
    return cell, bounds

# ------------------------=
# FUNC: main
# DESC: Writes reusable runtime artwork and its normalized reference sheet from retained AI sources.
# ------------------=
def main():
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1":
        raise SystemExit("Use ./build-kit run python3 tools/build-window-control-styles.py")
    root = Path(__file__).resolve().parents[1]
    kit = root / "assets/ui-design-kit/default"
    directory = kit / "window-control-styles"
    catalog = json.loads((directory / "catalog.json").read_text())
    families = catalog["families"]
    if len(families) != 10 or [f["material"] for f in families] != list(range(4, 14)):
        raise ValueError("The window-control atlas requires the ten stable button family IDs")
    atlas = bytearray()
    reference = Image.new("RGBA", (SIDE * 3, SIDE * 10))
    manifest = []
    for index, family in enumerate(families):
        source = Image.open(directory / family["source"]).convert("RGBA")
        mask = coverage(family["radius"], family["id"] == "outline")
        crops = []
        for state in range(3):
            cell, bounds = plate(source, state, mask)
            atlas.extend(cell.tobytes())
            reference.paste(cell, (state * SIDE, index * SIDE))
            crops.append(bounds)
        manifest.append({"id": family["id"], "source_bounds": crops})
    (kit / "window-control-styles-v1.rgba").write_bytes(atlas)
    reference.save(directory / "normalized-reference.png")
    (directory / "extraction.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"Packed {len(families)} families, 30 states, {len(atlas)} RGBA bytes")

if __name__ == "__main__":
    main()

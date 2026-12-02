"""Export the approved AI galaxy master without changing its composition."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("uikit_compiler", ROOT / "tools/compile-uikit.py")
COMPILER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(COMPILER)


# ------------------------=
# FUNC: compile_artwork
# DESC: Resamples the retained source in premultiplied alpha and reuses Studio's exact V4 BGRA encoder.
# ------------------=
def compile_artwork(source):
    with Image.open(source) as image:
        image = image.convert("RGBA").convert("RGBa").resize((512, 768), Image.Resampling.LANCZOS).convert("RGBA")
    return COMPILER.native_bitmap(image)


# ------------------------=
# FUNC: build_artwork
# DESC: Regenerates the default or applies only the saved galaxy replacement while preserving UIKit ownership and unrelated artwork.
# ------------------=
def build_artwork(root, preserve_override=False):
    kit = root / "assets/ui-design-kit/default"
    target = kit / "ai-galaxy-glass.bmp"
    data = None
    registry = None
    entries = []
    if preserve_override:
        document = json.loads((root / COMPILER.DOCUMENT).read_text())
        relative = target.relative_to(root).as_posix()
        overrides = [item for item in document.get("overrides", []) if item.get("target") == relative]
        if any((item.get("width"), item.get("height")) != (512, 768) for item in overrides):
            raise ValueError("Galaxy artwork must retain its 512 by 768 native dimensions")
        catalog = json.loads((root / COMPILER.CATALOG).read_text())
        prepared = COMPILER.prepare_overrides(root, {"overrides": overrides}, catalog)
        registry = json.loads((root / COMPILER.BASELINES).read_text())
        entries = [item for item in registry["files"] if item.get("target") == relative]
        COMPILER.baseline_restorations(root, {"version": registry.get("version"), "files": entries}, prepared)
        if prepared:
            data = prepared[0][2]
    if data is None:
        data = compile_artwork(kit / "ai-galaxy-glass-source.png")
    COMPILER.write_changed(target, data)
    if entries:
        entries[0]["appliedSHA256"] = COMPILER.digest(data)
        COMPILER.write_changed(root / COMPILER.BASELINES, (json.dumps(registry, indent=2, sort_keys=True) + "\n").encode())


# ------------------------=
# FUNC: main
# DESC: Publishes only the native galaxy bitmap under build-kit authority with optional saved-override preservation for standalone builds.
# ------------------=
def main():
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1":
        raise SystemExit("Use ./build-kit run python3 tools/build-ai-galaxy-artwork.py")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preserve-override", action="store_true")
    args = parser.parse_args()
    build_artwork(ROOT, args.preserve_override)


if __name__ == "__main__":
    main()

"""Verify the actual Lite ISO against the model-free Intel installation generation."""
import hashlib
from pathlib import Path
import runpy
import sys
import tempfile

from iso_fat import fat_image

ROOT = Path(__file__).resolve().parents[1]


# ------------------------=
# FUNC: main
# DESC: Verifies Lite kernel artwork, boot loaders and the complete installed filesystem payload.
# ------------------=
def main():
    iso = Path(sys.argv[1]).resolve(strict=True)
    bundle = runpy.run_path(str(ROOT / "tools/full-bundle-iso-test.py"))
    bundle["MEDIA"]["InfinityOS-Lite-x86_64.iso"] = ("x86_64", "virtualbox")
    architecture, platform = bundle["media_target"](iso)
    live = fat_image(iso)
    base = ROOT / "build/x86_64/installed-esp.img"
    with tempfile.TemporaryDirectory(dir=ROOT / "build/tmp") as directory:
        work = Path(directory)
        installed = work / "installed.img"
        bundle["reassemble_installed_esp"](live, installed)
        if installed.stat().st_size > 1024**3:
            raise RuntimeError("Lite installed filesystem exceeds the 1 GiB preload budget")
        with base.open("rb") as source, installed.open("rb") as candidate:
            if hashlib.file_digest(source, "sha256").digest() != hashlib.file_digest(candidate, "sha256").digest():
                raise RuntimeError("Lite filesystem differs from the desktop generation")
        bundle["verify_precision_artwork"](live, installed, architecture, platform)
        bundle["verify_boot_loader"](iso, live, installed, work)


if __name__ == "__main__":
    main()

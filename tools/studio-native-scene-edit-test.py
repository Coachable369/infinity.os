"""Exercise authored geometry and undo through Studio's production native painters."""

from pathlib import Path
import struct
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
KIT = ROOT / "assets/ui-design-kit/default/app-screens.bin"
RENDERER = ROOT / "builds/InfinityOS Installer Studio.app/Contents/MacOS/InfinityStudioNativeRenderer"


# ------------------------=
# FUNC: main
# DESC: Moves real control bindings, compares rendered pixels, and restores each original scene.
# ------------------=
def main():
    original = KIT.read_bytes()
    records = {original[i + 16:i + 16 + original[i]].decode(): i
               for i in range(8, len(original), 128)}
    cases = [
        ("files", 1, "files.main.location", 8, 26),
        ("files", 1, "files.main.home", 6, 26),
        ("files", 1, "files.main.contents", 10, -70),
        ("browser", 2, "browser.navigation.tabs", 8, 24),
        ("browser", 2, "browser.navigation.favorite", 6, 40),
        ("browser", 2, "browser.navigation.reload", 8, 26),
        ("holographic", 1, "holographic.carousel.focused", 8, 26),
    ]
    with tempfile.TemporaryDirectory(dir=ROOT / "build/tmp") as scratch:
        template = Path(scratch) / "scene.bin"
        output = Path(scratch) / "surface.rgba"
        for painter, screen, binding, field, delta in cases:
            changed = bytearray(original)
            offset = records[binding] + field
            value, = struct.unpack_from("<H", changed, offset)
            struct.pack_into("<H", changed, offset, value + delta)
            frames = []
            for data in (original, changed, original):
                template.write_bytes(data)
                subprocess.run([RENDERER, "--studio-native-render", "--kind", painter,
                                "--screen", str(screen), "--width", "1000", "--height", "800",
                                "--template", template, "--output", output], check=True)
                frames.append(output.read_bytes())
            assert len(frames[0]) == 1000 * 800 * 4, binding
            assert frames[0] != frames[1] and frames[0] == frames[2], binding


if __name__ == "__main__":
    main()

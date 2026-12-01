"""Exercise authored geometry and undo through Studio's production native painters."""

from pathlib import Path
import os
import struct
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
KIT = ROOT / "assets/ui-design-kit/default/app-screens.bin"
RENDERER = Path(os.environ.get("STUDIO_RENDERER", ROOT / "builds/InfinityOS Installer Studio.app/Contents/MacOS/InfinityStudioNativeRenderer"))


# ------------------------=
# FUNC: main
# DESC: Moves real control bindings, compares rendered pixels, and restores each original scene.
# ------------------=
def main():
    original = KIT.read_bytes()
    records = {original[i + 16:i + 16 + original[i]].decode(): i
               for i in range(8, 8 + 128 * struct.unpack_from("<I", original, 4)[0], 128)}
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

        # Vary one property at a time and compare the actual application painter.
        # ------------------------=
        # FUNC: render
        # DESC: Captures the native browser chrome with a supplied authored document.
        # ------------------=
        def render(data, painter, screen):
            template.write_bytes(data)
            subprocess.run([RENDERER, "--studio-native-render", "--kind", painter,
                            "--screen", str(screen), "--width", "1000", "--height", "800",
                            "--template", template, "--output", output], check=True)
            return output.read_bytes()
        # A draft icon override changes only the selected application's title icon.
        template.write_bytes(original)
        design_path = Path(scratch) / "app-design.bin"
        baseline = (KIT.parent / design_path.name).read_bytes()
        for app in range(12):
            args = [RENDERER, "--studio-native-render", "--kind", "app-title",
                    "--screen", str(app), "--width", "600", "--height", "48",
                    "--template", template, "--output", output,
                    "--asset", f"app-design.bin={design_path}"]
            frames = []
            for role in (49, 62):
                draft = bytearray(baseline)
                draft[app * 128 + 7] = role + 1
                design_path.write_bytes(draft)
                subprocess.run(args, check=True)
                frames.append(output.read_bytes())
            changed_pixels = [i for i in range(600 * 48)
                              if frames[0][4*i:4*i+4] != frames[1][4*i:4*i+4]]
            assert changed_pixels and all(16 <= i % 600 < 40 and 12 <= i // 600 < 36
                                          for i in changed_pixels), app

        editor = render(original, "editor", 0)
        terminal = render(original, "terminal", 0)
        # Compare the outer edge, title, menu and empty document/transcript at equal scale.
        for left, top, right, bottom in [(0, 0, 1000, 2), (320, 2, 870, 46),
                                         (360, 50, 870, 82), (360, 420, 870, 450)]:
            for y in range(top, bottom):
                row = slice((1000 * y + left) * 4, (1000 * y + right) * 4)
                assert terminal[row] == editor[row], (left, y, right)
        for painter, screen, binding, material in [
            ("browser", 2, "browser.navigation.file_menu", 1),
            ("files", 1, "files.main.home", 1),
            ("holographic", 1, "holographic.carousel.focused", 5),
        ]:
            field = records[binding]
            baseline = bytearray(original)
            baseline[:4] = b"ISC2"
            baseline[field + 112] = 1
            before = render(baseline, painter, screen)
            for byte, value in [(112, 10), (113, 22), (114, material), (115, 1)]:
                changed = baseline.copy()
                changed[field + byte] = value
                if byte == 115:
                    changed[field + 120] = 4
                    changed.extend(b"Work")
                assert render(changed, painter, screen) != before, (binding, byte)
            assert render(baseline, painter, screen) == before, binding


if __name__ == "__main__":
    main()

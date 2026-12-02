"""Behavioral coverage for galaxy export and reversible UIKit artwork ownership."""
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import struct
import tempfile
import unittest
from unittest import mock
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("galaxy_builder", ROOT / "tools/build-ai-galaxy-artwork.py")
BUILDER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILDER)
COMPILER = BUILDER.COMPILER


class GalaxyArtworkTests(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Allocates isolated artwork and compiler fixtures within the repository build directory.
    # ------------------=
    def setUp(self):
        scratch = ROOT / "builds/.studio-work/tmp"
        scratch.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(prefix="galaxy-artwork-", dir=scratch)
        self.root = Path(self.temporary.name)
        self.kit = self.root / "assets/ui-design-kit/default"
        self.kit.mkdir(parents=True)
        self.master = self.kit / "ai-galaxy-glass-source.png"
        image = Image.new("RGBA", (2, 2), (0, 0, 255, 255))
        image.putpixel((0, 0), (255, 0, 0, 0))
        image.save(self.master)

    # ------------------------=
    # FUNC: tearDown
    # DESC: Removes only the private test-owned artifact tree.
    # ------------------=
    def tearDown(self):
        self.temporary.cleanup()

    # ------------------------=
    # FUNC: test_premultiplied_export_retains_blue_edges_and_native_orientation
    # DESC: Proves transparent red source texels cannot bleed into blue glass and the output uses exact native V4 BGRA masks.
    # ------------------=
    def test_premultiplied_export_retains_blue_edges_and_native_orientation(self):
        source = self.master.read_bytes()
        data = BUILDER.compile_artwork(self.master)
        self.assertEqual(len(data), 122 + 512 * 768 * 4)
        self.assertEqual(struct.unpack_from("<IiiHHI", data, 14), (108, 512, -768, 1, 32, 3))
        self.assertEqual(struct.unpack_from("<5I", data, 54), (0x00ff0000, 0x0000ff00, 0x000000ff, 0xff000000, 0x73524742))
        pixels = list(struct.iter_unpack("<4B", data[122:]))
        self.assertEqual(pixels[0][3], 0)
        self.assertEqual(pixels[-1], (255, 0, 0, 255))
        self.assertTrue(any(0 < pixel[3] < 255 for pixel in pixels))
        self.assertTrue(all(pixel[:3] == (255, 0, 0) for pixel in pixels if pixel[3]))
        self.assertEqual(self.master.read_bytes(), source)
        output = self.kit / "ai-galaxy-glass.bmp"
        COMPILER.write_changed(output, data)
        before = output.stat().st_mtime_ns
        COMPILER.write_changed(output, BUILDER.compile_artwork(self.master))
        self.assertEqual(output.stat().st_mtime_ns, before)

    # ------------------------=
    # FUNC: test_standalone_build_preserves_saved_override_and_rejects_unowned_edits
    # DESC: Exercises standalone Studio generation, unchanged rebuilds, explicit reset and conflict protection using the real UIKit ownership contract.
    # ------------------=
    def test_standalone_build_preserves_saved_override_and_rejects_unowned_edits(self):
        target = self.kit / "ai-galaxy-glass.bmp"
        original = BUILDER.compile_artwork(self.master)
        target.write_bytes(original)
        baseline = self.root / "assets/ui-design-kit/overrides/baselines/original.bmp"
        baseline.parent.mkdir(parents=True)
        baseline.write_bytes(original)
        replacement = baseline.parent.parent / "custom.png"
        custom = Image.new("RGBA", (512, 768), (11, 47, 109, 127))
        custom.save(replacement)
        relative = target.relative_to(self.root).as_posix()
        override = dict(id="desktop.ai.galaxy", target=relative, source=replacement.relative_to(self.root).as_posix(),
                        offset=0, width=512, height=768, format="bmp")
        document_path = self.root / COMPILER.DOCUMENT
        document_path.write_text(json.dumps(dict(overrides=[override])))
        (self.root / COMPILER.CATALOG).write_text(json.dumps(dict(elements=[override])))
        (self.root / COMPILER.BASELINES).write_text(json.dumps(dict(version=1, files=[dict(target=relative,
            source=baseline.relative_to(self.root).as_posix(), sha256=hashlib.sha256(original).hexdigest())])))
        BUILDER.build_artwork(self.root, preserve_override=True)
        expected = COMPILER.native_bitmap(custom)
        self.assertEqual(target.read_bytes(), expected)
        modified = target.stat().st_mtime_ns
        BUILDER.build_artwork(self.root, preserve_override=True)
        self.assertEqual(target.stat().st_mtime_ns, modified)
        unowned = bytearray(expected)
        unowned[-4] ^= 1
        target.write_bytes(unowned)
        with self.assertRaises(ValueError):
            BUILDER.build_artwork(self.root, preserve_override=True)
        self.assertEqual(target.read_bytes(), unowned)
        target.write_bytes(expected)
        document_path.write_text(json.dumps(dict(overrides=[])))
        BUILDER.build_artwork(self.root, preserve_override=True)
        self.assertEqual(target.read_bytes(), original)
        self.assertEqual(baseline.read_bytes(), original)

    # ------------------------=
    # FUNC: test_custom_galaxy_override_survives_compile_and_reset_restores_default
    # DESC: Runs the real builder through the UIKit compiler and proves replacement ownership, reset, and the active smoke asset remain intact.
    # ------------------=
    def test_custom_galaxy_override_survives_compile_and_reset_restores_default(self):
        tools = self.root / "tools"
        tools.mkdir()
        for name in ("compile-uikit.py", "build-ai-galaxy-artwork.py"):
            shutil.copyfile(ROOT / "tools" / name, tools / name)
        target = self.kit / "ai-galaxy-glass.bmp"
        original = BUILDER.compile_artwork(self.master)
        target.write_bytes(original)
        smoke = self.kit / "ai-smoke.bmp"
        smoke.write_bytes(b"retained existing smoke artwork")
        baseline = self.root / "assets/ui-design-kit/overrides/baselines/original.bmp"
        baseline.parent.mkdir(parents=True)
        baseline.write_bytes(original)
        replacement = baseline.parent.parent / "custom.png"
        custom = Image.new("RGBA", (512, 768), (20, 70, 110, 128))
        custom.save(replacement)
        override = dict(id="desktop.ai.galaxy", target=target.relative_to(self.root).as_posix(),
                        source=replacement.relative_to(self.root).as_posix(), offset=0,
                        width=512, height=768, format="bmp")
        document = dict(version=1, colors=[0xff102030] * 13, overrides=[override])
        document_path = self.root / COMPILER.DOCUMENT
        document_path.write_text(json.dumps(document))
        (self.root / COMPILER.CATALOG).write_text(json.dumps(dict(version=1, elements=[override])))
        registry = dict(version=1, files=[dict(target=override["target"], source=baseline.relative_to(self.root).as_posix(),
                                              sha256=hashlib.sha256(original).hexdigest())])
        (self.root / COMPILER.BASELINES).write_text(json.dumps(registry))
        with mock.patch.object(COMPILER, "BUILDERS", {"tools/build-ai-galaxy-artwork.py": ["ai-galaxy-glass.bmp"]}), mock.patch.object(COMPILER, "rebuild_icons"):
            COMPILER.compile_document(self.root)
            self.assertEqual(target.read_bytes(), COMPILER.native_bitmap(custom))
            document["overrides"] = []
            document_path.write_text(json.dumps(document))
            COMPILER.compile_document(self.root)
            self.assertEqual(target.read_bytes(), original)
        self.assertEqual(baseline.read_bytes(), original)
        self.assertEqual(smoke.read_bytes(), b"retained existing smoke artwork")
        self.assertFalse((self.root / "tools/installer-designer").exists())


if __name__ == "__main__":
    unittest.main()

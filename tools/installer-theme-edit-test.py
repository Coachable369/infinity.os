"""Verify saved Installation Screens edits using Studio's compiler and native renderer."""
import json
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "builds/InfinityOS Installer Studio.app/Contents/MacOS"
SOURCE = ROOT / "assets/boot/installer-screens.infinityui"


# ------------------------=
# FUNC: render
# DESC: Captures the production-composited installer draft at a repeatable phase.
# ------------------=
def render(template, screen, phase, output):
    subprocess.run([TOOLS / "InfinityStudioNativeRenderer", "--studio-native-render",
                    "--kind", "installer", "--template", template, "--screen", str(screen),
                    "--width", "800", "--height", "450", "--simulate-services",
                    "--progress", "54", "--phase-ms", str(phase), "--output", output], check=True)
    return Image.frombytes("RGBA", (800, 450), output.read_bytes()).convert("RGB")


# ------------------------=
# FUNC: main
# DESC: Moves every emblem and hides every circuit through the editable document, then verifies both edits in compiled frames.
# ------------------=
def main():
    document = json.loads(SOURCE.read_bytes())
    scratch = ROOT / "build/tmp"
    scratch.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=scratch) as directory, tempfile.NamedTemporaryFile(
            dir=scratch, suffix=".infinityui", mode="w") as source:
        for page in document["screens"]:
            for layer in page["elements"]:
                if layer["codeIdentifier"] == "wovenInstallerEmblem":
                    layer["frame"]["y"] -= 100
                elif layer["codeIdentifier"] == "installerCircuitLight":
                    layer["hidden"] = True
        json.dump(document, source)
        source.flush()
        directory = Path(directory)
        draft = directory / "draft.iuit"
        output = directory / "screen.rgba"
        subprocess.run([TOOLS / "InfinityInstallerStudio", "--compile-template", source.name, draft], check=True)
        for page in document["screens"]:
            screen = page["id"]
            before = render(SOURCE.with_suffix(".iuit"), screen, 150, output)
            later = render(SOURCE.with_suffix(".iuit"), screen, 1150, output)
            edited = render(draft, screen, 150, output)
            edited_later = render(draft, screen, 1150, output)
            emblem = (375, 52, 760, 295)
            traces = (369, 312, 763, 369)
            assert ImageChops.difference(before, edited).crop(emblem).getbbox(), screen
            assert ImageChops.difference(before, later).crop(traces).getbbox(), screen
            assert not ImageChops.difference(edited, edited_later).crop(traces).getbbox(), screen
            assert ImageChops.difference(before, edited).crop((0, 0, 320, 450)).getbbox() is None, screen


if __name__ == "__main__":
    main()

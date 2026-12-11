"""Exercise the actual player and library Tk controls with an account-scoped media catalog."""
import base64
import json
from pathlib import Path
import runpy
import sys
import tempfile
import tkinter as tk
import types
from unittest.mock import patch
import zlib

repo = Path(__file__).resolve().parents[1]
system = repo / "runtime/install/System"
sys.path[:0] = [str(repo / "sdk/python"), str(system)]
from infinity_uikit_artwork import SURFACES

paths = ["/home/test/Blue Night.mp3", "/home/test/Aurora.wav"]
pixels = zlib.decompress(base64.b64decode(SURFACES))

# ------------------------=
# FUNC: media_io
# DESC: Supplies a bounded file catalog and actual UIKit pixels while exercising live application widgets.
# ------------------=
def media_io(op, data, index):
    if op == 0:
        return paths[index] if index < len(paths) else None
    if op == 2:
        return 48000
    if op == 6:
        state = (index % 2) * 4 + index // 2
        return b"P6\n80 40\n255\n" + pixels[state*9600:(state+1)*9600]

root = tk.Tk()
photo = tk.PhotoImage

# ------------------------=
# FUNC: image
# DESC: Resolves the guest cover image against its packaged location on the host.
# ------------------=
def image(*args, **kwargs):
    if kwargs.get("file") == "/System/media-cover.png":
        kwargs["file"] = str(system / "media-cover.png")
    return photo(*args, **kwargs)

try:
    with tempfile.TemporaryDirectory(dir=repo / "build/tmp") as tmp, patch.dict(
        sys.modules, {"_infinity_media": types.SimpleNamespace(io=media_io)}
    ), patch.object(tk, "PhotoImage", image):
        doc = json.loads((system / "app-screens.json").read_text())
        media = next(app for app in doc["apps"] if app["id"] == "media")
        screen = next(s for s in media["screens"] if s["id"] == "workspace")
        library = next(el for el in screen["elements"] if el["id"] == "library")
        play = next(el for el in library["children"] if el["id"] == "library.play")
        play["frame"]["x"] += 4
        play["frame"]["width"] -= 4
        scene = Path(tmp) / "scenes.json"
        scene.write_text(json.dumps(doc))
        player = runpy.run_path(str(system / "media-player.py"))["Player"](root, scene_path=scene)
        root.update()
        player.library(" NIGHT ")
        root.update()
        assert player.workspace_scene
        assert not any(isinstance(w, tk.Toplevel) for w in root.winfo_children())
        assert len(player.library_items.get_children()) == 1
        assert player.visible_paths == [paths[0]]
        assert player.play_selection.winfo_x() == play["frame"]["x"]
        root.geometry("1160x760")
        root.update()
        assert player.play_selection.winfo_x() == play["frame"]["x"]
        for widget, expected in (("menu", 36), ("search", 48)):
            assert player.workspace_scene.widgets[widget].winfo_height() == expected
        player.library_query.set("absent")
        assert len(player.library_items.get_children()) == 0 and player.play_selection.instate(["disabled"])
        opened = []
        player.open = opened.append
        player.library_query.set("aurora")
        player.play_selection.invoke()
        assert opened == [paths[1]]
        player.library()
        root.update()
        assert len(player.library_items.get_children()) == 2
        for size in ("800x600", "960x640", "1280x800"):
            root.geometry(size); root.update()
            assert player.transport.winfo_ismapped()
            assert player.slider.winfo_ismapped()
            assert player.play_selection.winfo_ismapped()
            assert not any(isinstance(w, tk.Toplevel) for w in root.winfo_children())
        from PIL import ImageGrab
        root.update()
        ImageGrab.grab(bbox=(root.winfo_rootx(), root.winfo_rooty(),
            root.winfo_rootx()+root.winfo_width(), root.winfo_rooty()+root.winfo_height())).save(
                repo / "builds/validation/media-workspace-v2.png")
finally:
    root.destroy()

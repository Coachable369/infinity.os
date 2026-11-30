"""Exercise the production Memory controls with real Tk and an isolated record."""
import json
import tempfile
import runpy
import sys
import tkinter as tk
from tkinter import font as tkfont
import types
from unittest.mock import patch
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sdk/python"))

# ------------------------=
# FUNC: request
# DESC: Supplies a single isolated AIKit record for host-side interaction checks.
# ------------------=
def request(op, *args):
    if op == 3:
        return b"42\t2\t0\t0\t0\0local\0user\0My cat is Shade"
    return b"42\t2\tMy cat is Shade\ncounts\t1\t1\t1\t15"

sys.modules["_infinity_app"] = types.SimpleNamespace(memory_request=request)
# Production UIKit raster data supplies button fixtures; only AIKit records are simulated.
import base64, zlib
from infinity_uikit_artwork import SURFACES
artwork = zlib.decompress(base64.b64decode(SURFACES))
# ------------------------=
# FUNC: surface
# DESC: Supply shared production button pixels to the isolated native-service fixture.
# ------------------=
def surface(op, data, key):
    index = (key % 2)*4 + key//2
    return b"P6\n80 40\n255\n" + artwork[index*9600:(index+1)*9600]
sys.modules["_infinity_media"] = types.SimpleNamespace(io=surface)
root = tk.Tk()
root.withdraw()
try:
    browser = runpy.run_path("runtime/install/System/infinity-memory.py")["Browser"](root, scene_path="runtime/install/System/app-screens.json")
    assert browser.scene is not None, browser.scene_error
    root.deiconify()
    root.update()
    menu_bar = root.winfo_children()[0]
    fixed_height = menu_bar.winfo_height()
    assert fixed_height >= 36
    for width,height in ((720,550),(900,650),(1250,850)):
        root.geometry(f"{width}x{height}")
        root.update()
        assert menu_bar.winfo_height() == fixed_height
        search = browser.scene_widgets["search"]
        capture = browser.scene_widgets["capture"]
        assert menu_bar.winfo_y() + fixed_height <= search.winfo_y()
        assert search.winfo_y() + search.winfo_height() <= capture.winfo_y()
        for key, widget in browser.scene_widgets.items():
            assert widget.winfo_width() > 0 and widget.winfo_height() > 0
            assert widget.winfo_x() >= 0 and widget.winfo_y() >= 0
            assert widget.winfo_x() + widget.winfo_width() <= widget.master.winfo_width(), key
            assert widget.winfo_y() + widget.winfo_height() <= widget.master.winfo_height(), key
    for key in ("search.mode", "search.filter"):
        control = browser.scene_widgets[key]
        rows = [y for y in range(control.winfo_height())
                if control.identify(20, y) == "textarea"]
        assert rows and len(rows) >= tkfont.Font(root, font=control.cget("font")).metrics("linespace"), (key, rows)
    button = menu_bar.winfo_children()[0]
    assert button.winfo_width() < 100, button.winfo_width()
    capture_row = root.winfo_children()[1]
    capture_field = next(child for child in capture_row.winfo_children() if child.winfo_class() == "TEntry")
    assert capture_field.winfo_rootx() == browser.search.winfo_rootx()
    for action in (browser.prev, browser.next, browser.delete, browser.commit):
        assert action.winfo_class() == "TButton"
        assert action.cget("style") in ("TButton", "Accent.TButton")
        assert action.winfo_height() == 40
    with patch.object(browser.menus["File"],"tk_popup") as post:
        button.event_generate("<ButtonPress-1>",x=8,y=8)
        root.update()
        post.assert_not_called()
        button.event_generate("<ButtonRelease-1>",x=8,y=8)
        root.update()
        post.assert_called_once_with(button.winfo_rootx(),button.winfo_rooty()+button.winfo_height())
    browser.show(42)
    browser.copy_fact()
    assert root.clipboard_get() == browser.original
    browser.duplicate()
    assert not browser.record and browser.editor.get("1.0","end-1c") == "My cat is Shade"
    browser.editor.insert("end-1c","!")
    browser.history(False)
    assert browser.editor.get("1.0","end-1c") == "My cat is Shade"
    browser.history(True)
    assert browser.editor.get("1.0","end-1c").endswith("!")
    for i in range(8):
        browser.query.set(str(i))
        browser.remember_search()
    browser.recent_menu.invoke(3)
    assert len(browser.recent_queries)==6 and browser.query.get()=="4"
    with tempfile.TemporaryDirectory(dir="build/tmp") as temp:
        path = Path(temp) / "scenes.json"
        document = json.loads(Path("runtime/install/System/app-screens.json").read_text())
        scene = next(app for app in document["apps"] if app["id"] == "memory")["screens"][0]
        menu = next(item for item in scene["elements"] if item["id"] == "menu")
        menu["children"][0]["frame"]["x"] += 8
        path.write_text(json.dumps(document))
        old_scene = browser.scene
        before = button.winfo_x()
        assert browser.apply_scene(str(path))
        root.update()
        assert old_scene.closed and button.winfo_x() == before + 8
        browser.menus["File"].invoke(0)
        assert browser.record == 0
        library = next(item for item in scene["elements"] if item["id"] == "library")
        inspector = next(item for item in library["children"] if item["id"] == "library.inspector")
        actions = next(item for item in inspector["children"] if item["id"] == "inspector.actions")
        save = next(item for item in actions["children"] if item["id"] == "actions.save")
        save["frame"]["x"] -= 8
        path.write_text(json.dumps(document))
        before_save = browser.commit.winfo_x()
        browser.cancel_confirmation()
        root.update()
        browser.editor.delete("1.0", "end")
        browser.editor.insert("1.0", "Draft stays here")
        assert browser.apply_scene(str(path))
        root.update()
        assert browser.commit.winfo_x() == before_save - 8
        assert browser.editor.get("1.0", "end-1c") == "Draft stays here"
        browser.copy_fact()
        assert root.clipboard_get() == "Draft stays here"
        current = browser.scene
        menu["children"][0]["id"] = "unknown"
        path.write_text(json.dumps(document))
        assert not browser.apply_scene(str(path))
        assert browser.scene is current and not current.closed
        assert button.winfo_x() == before + 8
    if "--capture" in sys.argv:
        from PIL import ImageGrab
        browser.cancel_confirmation()
        browser.query.set("")
        browser.show(42)
        root.update()
        root.lift()
        root.update()
        ImageGrab.grab(bbox=(root.winfo_rootx(),root.winfo_rooty(),
            root.winfo_rootx()+root.winfo_width(),root.winfo_rooty()+root.winfo_height())).save(
                "builds/validation/sapphire-coverage/memory-host-uikit.png")
finally:
    root.destroy()

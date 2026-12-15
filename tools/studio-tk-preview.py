"""Render installed Tk application widgets against Studio's unsaved screen document on macOS."""
import ctypes
import json
from pathlib import Path
import runpy
import sys
import tkinter as tk
import _tkinter
from types import SimpleNamespace
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SYSTEM = ROOT / "runtime/install/System"
sys.path[:0] = [str(ROOT / "sdk/python"), str(SYSTEM)]
import infinity_app_design


class XImage(ctypes.Structure):
    """Prefix of Tk's XImage including the native destructor in its function table."""
    _fields_ = ([(key, ctypes.c_int) for key in ("width", "height", "xoffset", "format")]
                + [("data", ctypes.c_void_p)]
                + [(key, ctypes.c_int) for key in ("order", "unit", "bitorder", "pad", "depth", "stride", "bits")]
                + [(key, ctypes.c_ulong) for key in ("red", "green", "blue")]
                + [(key, ctypes.c_void_p) for key in ("userdata", "create", "destroy")])


# ------------------------=
# FUNC: capture
# DESC: Copies the mapped Tk window backing store into straight RGBA and releases its native image.
# ------------------=
def capture(window, width, height):
    native = ctypes.CDLL(_tkinter.__file__)
    pointer = ctypes.c_void_p
    ulong = ctypes.c_ulong
    native.Tk_MainWindow.argtypes = [pointer]
    native.Tk_MainWindow.restype = ctypes.POINTER(pointer)
    display = native.Tk_MainWindow(window.tk.interpaddr())[0]
    native.XGetImage.argtypes = [pointer, ulong, ctypes.c_int, ctypes.c_int, ctypes.c_uint, ctypes.c_uint, ulong, ctypes.c_int]
    native.XGetImage.restype = ctypes.POINTER(XImage)
    image = native.XGetImage(display, window.winfo_id(), 0, 0, width, height, -1, 2)
    if not image:
        raise RuntimeError("Tk could not capture its backing store")
    try:
        info = image.contents
        if ((info.width, info.height, info.bits, info.order) != (width, height, 32, 0)
                or (info.red, info.green, info.blue) != (0xff0000, 0xff00, 0xff)
                or not width*4 <= info.stride <= width*4+256):
            raise RuntimeError("Unsupported Tk backing-store format")
        data = ctypes.string_at(info.data, info.stride * height)
        if info.stride != width*4:
            data = b"".join(data[i:i+width*4] for i in range(0, len(data), info.stride))
        rgba = bytearray(len(data))
        rgba[0::4], rgba[1::4], rgba[2::4] = data[2::4], data[1::4], data[0::4]
        rgba[3::4] = b"\xff" * (width*height)
        return rgba
    finally:
        ctypes.CFUNCTYPE(ctypes.c_int, ctypes.POINTER(XImage))(image.contents.destroy)(image)


# ------------------------=
# FUNC: render
# DESC: Instantiates the real application with a read-only example catalog and applies the draft bindings.
# ------------------=
def render(kind, index, scene, design, output, width, height):
    minimum_height = 142 if kind == "media" and index == 1 else 240
    if not (320 <= width <= 3840 and minimum_height <= height <= 2160):
        raise ValueError("Invalid preview size")
    catalog = ("Elara Finch - Lanterns.mp3", "Marin Coast - Tidal Road.mp3", "Mira Vale - Blue Hour.mp3",
               "Riven Hart - Afterglow.mp3", "Nora Kestrel - Glass Garden.mp3", "Vale & Wren - Still Water.wav")

    # ------------------------=
    # FUNC: media_io
    # DESC: Supplies guest artwork and library reads without acquiring a playback device.
    # ------------------=
    def media_io(op, data, item):
        if op == 0 and 0 <= item < len(catalog):
            return catalog[item]
        if op == 2:
            return 48000

    # ------------------------=
    # FUNC: fabric_read
    # DESC: Supplies a local provider snapshot to the isolated Studio preview.
    # ------------------=
    def fabric_read(action, *args):
        if action == 2:
            return b'[]'
        if action != 0:
            raise PermissionError("Cannot modify Fabric from a preview")
        capacity = [4, 268435456, 0]
        resources = [dict(known=True, usable=bool(n), capacity=n, available=n,
                          provider_reserved=0, consumer_reserved=0) for n in capacity]
        node = dict(id="01"*32, local=True, reachability="Online", trust="Trusted",
                    last_seen=10, resources=resources)
        provider = dict(enabled=True, revision=1, memory=capacity[1], cpu=4, tasks=2,
                        active=0, allocated_memory=0)
        return json.dumps(dict(observed_at=10, totals=capacity, nodes=[node], provider=provider)).encode()

    original_image = tk.PhotoImage
    original_load = infinity_app_design.load
    modules = {"_infinity_media": SimpleNamespace(io=media_io),
               "_infinity_app": SimpleNamespace(fabric_request=fabric_read, fabric_node_request=lambda *_: b"null", memory_request=lambda *_: b"summary\t0\t0\t0\t0")}

    # ------------------------=
    # FUNC: image
    # DESC: Resolves the installed cover artwork on the Studio host.
    # ------------------=
    def image(*args, **kwargs):
        if kwargs.get("file") in ("/System/media-cover.png", "/System/media-transport.png"):
            kwargs["file"] = str(SYSTEM / Path(kwargs["file"]).name)
        return original_image(*args, **kwargs)

    root = tk.Tk()
    try:
        root.overrideredirect(True)
        root.attributes("-alpha", 0)
        with patch.dict(sys.modules, modules), patch.object(tk, "PhotoImage", image), patch.object(
            infinity_app_design, "load", lambda app, path=None: original_load(app, design)
        ), patch.object(tk.Misc, "focus_force"), patch.object(tk.Misc, "focus_set"):
            window = root
            document = None
            if kind == "media":
                player = runpy.run_path(str(SYSTEM / "media-player.py"))["Player"](root, scene_path=scene)
                player.title.set("Blue Hour")
                player.status.set("Mira Vale")
                row = str(player.visible_paths.index(catalog[2]))
                player.catalog.selection_set(row)
                player.library_items.selection_set(row)
                # Studio uses the approved board's sample library; runtime reads the account's files.
                from PIL import Image
                import io
                board = Image.open(ROOT / "assets/ui-design-kit/default/media-workspace-v2-reference.png")
                sleeves = []
                for item, top, duration in zip(catalog, (171, 246, 320, 402, 483, 560),
                                               ("4:21", "3:56", "3:48", "4:07", "3:33", "4:18")):
                    thumb = board.crop((26, top, 88, top+62)).resize((40, 40), Image.Resampling.LANCZOS)
                    png = io.BytesIO()
                    thumb.save(png, format="PNG")
                    sleeves.append(tk.PhotoImage(data=png.getvalue(), format="PNG"))
                    player.library_items.item(str(player.visible_paths.index(item)), image=sleeves[-1], values=(duration,))

                player.transport.configure(text="Pause")
                player.slider.maximum = 228
                player.slider.set(84)
                player.time.configure(text="1:24")
                player.end_time.configure(text="3:48")
                if index == 1:
                    player.compact()
                    window, bindings = player.mini, player.compact_scene
                else:
                    bindings = player.workspace_scene
            elif kind == "code" and index in range(6):
                from infinitycode import Studio
                ide = Studio(root, scene_path=scene)
                ide.tabs.select(index if index < 3 else 0)
                ide.bind_tab()
                bindings = ide.scene
                if index == 5:
                    window = ide.form_appearance()
                    window.grab_release()
                    bindings = window.scene
                elif index >= 3:
                    if index == 3:
                        ide.add("Button",320,200)
                        sample=ide.item()
                        sample.update(id="btnLaunch",text="Launch",height=48,
                                      design={"icon":"Rocket","radius":12,"anchor":"center","margins":[8]*4})
                        ide.selected=sample["id"]
                        ide.render()
                    document = ide.properties_scene if index == 3 else ide.palette_scene
            elif kind == "fabric" and index in (0, 1, 2):
                manager = runpy.run_path(str(SYSTEM / "infinity-fabric.py"))["FabricManager"](root, scene_path=scene)
                if index == 1:
                    manager.connection_guide()
                bindings = manager.scene
                if index == 2:
                    document = manager.inspector_scene
            elif kind == "memory" and index == 0:
                browser = runpy.run_path(str(SYSTEM / "infinity-memory.py"))["Browser"](root, scene_path=scene)
                bindings = browser.scene
            else:
                raise ValueError("Unknown application screen")
            if not bindings or ((index in (3,4) if kind == "code" else index >= 2) and not document):
                raise ValueError("Application rejected its screen bindings")
            for event in root.tk.call("after", "info"):
                if root.tk.call("after", "info", event)[1] == "timer":
                    root.after_cancel(event)
            window.overrideredirect(True)
            window.attributes("-alpha", 0)
            window.minsize(1, 1)
            view_height = min(height, 480) if document else height
            window.maxsize(width, view_height)
            window.geometry(f"{width}x{view_height}")
            root.update()
            if (window.winfo_width(), window.winfo_height()) != (width, view_height):
                raise RuntimeError("Tk did not apply the requested viewport")
            if kind == "media" and index == 0:
                viewport = bindings.widgets["artwork"]
                player.size_cover(viewport.winfo_width(), viewport.winfo_height())
                root.update_idletasks()
            if document:
                bindings.close()
                # Present the scroll document at its authored extent in the preview window.
                canvas = document.root.master
                parent = canvas
                while parent is not root:
                    parent.place(x=0, y=0, width=width, height=view_height, bordermode="ignore")
                    parent.tk.call("raise", parent._w)
                    parent = parent.master
                root.update()
                canvas.configure(scrollregion=(0, 0, width, height))
                pixels = bytearray()
                for start in range(0, height, view_height):
                    offset = min(start, height-view_height)
                    canvas.yview_moveto(offset / height)
                    root.update()
                    tile = capture(window, width, view_height)
                    pixels.extend(tile[(start-offset)*width*4:])
                Path(output).write_bytes(pixels)
                return
            Path(output).write_bytes(capture(window, width, height))
    finally:
        root.destroy()


if __name__ == "__main__":
    kind, index, scene, design, output, width, height = sys.argv[1:]
    render(kind, int(index), scene, design, output, int(width), int(height))

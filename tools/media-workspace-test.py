"""Exercise the actual player and library Tk controls with an account-scoped media catalog."""
import base64
import json
import os
import subprocess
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
    if kwargs.get("file") in ("/System/media-cover.png", "/System/media-transport.png"):
        kwargs["file"] = str(system / Path(kwargs["file"]).name)
    return photo(*args, **kwargs)

# ------------------------=
# FUNC: capture
# DESC: Captures the player window itself even when another Mac app covers it.
# ------------------=
def capture(window, filename):
    from PIL import ImageGrab
    window.update()
    painted = tk.BooleanVar(window, False)
    window.after(700, lambda: painted.set(True))
    window.wait_variable(painted)
    if sys.platform == "darwin":
        script = """ObjC.import('CoreGraphics');
        const windows = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(1, 0)));
        windows.find(w => w.kCGWindowOwnerPID === %d && w.kCGWindowLayer === 0 &&
            w.kCGWindowName === %s).kCGWindowNumber""" % (os.getpid(), json.dumps(window.title()))
        wid = int(subprocess.check_output(["osascript", "-l", "JavaScript", "-e", script], text=True))
        shot = ImageGrab.grab(window=wid)
        assert max(shot.convert("L").getextrema()) > 100
        shot.save(filename)
    else:
        x, y = window.winfo_rootx(), window.winfo_rooty()
        ImageGrab.grab(bbox=(x,y,x+window.winfo_width(),y+window.winfo_height())).save(filename)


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
        for widget, expected in (("menu", 32), ("search", 38)):
            assert player.workspace_scene.widgets[widget].winfo_height() == expected
        player.library_query.set("absent")
        assert len(player.library_items.get_children()) == 0 and player.play_selection.instate(["!disabled"])
        opened = []
        player.open = opened.append
        field = player.header["search.field"]
        player.catalog.focus_force()
        root.update()
        assert root.focus_get() is player.catalog
        field.event_generate("<ButtonPress-1>", x=12, y=8)
        field.event_generate("<ButtonRelease-1>", x=12, y=8)
        root.update()
        assert root.focus_get() is field
        field.delete(0, "end")
        for letter in "aurora":
            field.event_generate("<KeyPress>", keysym=letter)
        root.update()
        assert field.get() == "aurora" and player.visible_paths == [paths[1]]
        field.event_generate("<Return>")
        root.update()
        assert player.catalog.winfo_ismapped() and player.catalog.focus() == "0"
        assert player.header["search"].winfo_width() == root.winfo_width()
        assert player.header["search.field"].winfo_height() == 28
        player.catalog.event_generate("<Return>")
        assert opened == [paths[1]]
        opened.clear()
        with patch("infinity_file_dialog.show", return_value=paths[1]):
            player.play_selection.invoke()
        assert opened == [paths[1]]
        root.update()
        assert player.catalog.winfo_ismapped()
        player.library()
        root.update()
        assert len(player.library_items.get_children()) == 2
        player.navigation.selection_set("Videos")
        root.update()
        assert not player.visible_paths
        player.navigation.selection_set("Music")
        root.update()
        assert len(player.visible_paths) == 2
        player.navigation.selection_set("All media")
        root.update()
        for size in ("800x600", "960x640", "1280x800"):
            root.geometry(size); root.update()
            assert player.transport.winfo_ismapped()
            assert player.slider.winfo_ismapped()
            assert player.play_selection.winfo_ismapped()
            assert not any(isinstance(w, tk.Toplevel) for w in root.winfo_children())
        capture(root, repo / "builds/validation/media-workspace-v2.png")
        player.show_view("Now Playing")
        root.update()
        assert not player.catalog.winfo_ismapped()
        capture(root, repo / "builds/validation/media-vista-playing.png")
        player.show_view("Library")
        root.update()
        assert player.catalog.winfo_ismapped()
        player.show_view("Now Playing")
        root.update()
        if sys.platform == "darwin":
            capture_pixels = runpy.run_path(str(repo / "tools/studio-tk-preview.py"))["capture"]
            w, h = root.winfo_width(), root.winfo_height()
            rgba = capture_pixels(root, w, h)
            sidebar = player.library_items.master
            y = sidebar.winfo_y() + sidebar.winfo_height() - 24
            x = sidebar.winfo_x()
            row = rgba[y*w*4:(y+1)*w*4]
            fill = row[(x+16)*4:(x+16)*4+3]
            right = x + sidebar.winfo_width() - 1
            for px in (x+3, x+4, x+5, right-4, right-3):
                assert row[px*4:px*4+3] == fill
            divider = row[right*4:right*4+3]
            assert divider != fill and max(divider) < 100
        original_paths = player.paths
        player.paths = [f"/home/test/Track-{i:02}.mp3" for i in range(30)]
        player.library_query.set("Track")
        assert player.catalog.exists("24") and not player.catalog.exists("25")
        player.catalog.selection_set("page-next")
        player.open_catalog(None)
        assert player.catalog.exists("25") and not player.catalog.exists("24")
        player.catalog.selection_set("page-previous")
        player.open_catalog(None)
        assert player.catalog.exists("0")
        player.paths = original_paths
        player.library_query.set("")
        services = ("YouTube", "Spotify", "Amazon Music")
        player.catalog_accounts = {service: {"token": "fixture"} for service in services}
        # ------------------------=
        # FUNC: catalog_page
        # DESC: Supplies distinct pages per provider to the actual search and navigation widgets.
        # ------------------=
        def catalog_page(service, query, token, cursor, **options):
            assert query == "jazz" and token == "fixture"
            page = cursor or "first"
            return [(page, service + " " + page, "Artist")], None if cursor else "second"
        with patch.dict(sys.modules, {"infinity_music_catalog": types.SimpleNamespace(search_tracks=catalog_page)}):
            player.library_query.set("jazz")
            player.search("jazz")
            assert list(player.online_tracks.values()) == [(service, "first") for service in services]
            player.catalog.selection_set("catalog-4-page-1")
            player.open_catalog(None)
            assert list(player.online_tracks.values()) == [(services[0], "first"), (services[1], "second"), (services[2], "first")]
            player.catalog.selection_set("catalog-4-page--1")
            player.open_catalog(None)
            assert player.online_tracks["catalog-4-track-0"] == ("Spotify", "first")
            player.library_query.set("different")
            assert not player.online_tracks
        player.catalog_accounts.clear()
        player.library_query.set("")
        player.compact()
        root.update()
        assert root.state() == "withdrawn" and player.mini.winfo_viewable()
        assert all(w.winfo_ismapped() for w in player.compact_scene.widgets.values())
        player.position = 1.25
        player.compact_scene.widgets["expand"].invoke()
        root.update()
        assert root.winfo_viewable() and not player.mini.winfo_viewable() and player.position == 1.25
        player.compact()
        root.update()
        win = player.mini
        capture(win, repo / "builds/validation/media-widget.png")
        launches = []
        player.provider = lambda index, item: launches.append((index, item))
        player.search("https://youtu.be/abcdefghijk?t=2")
        player.search("https://open.spotify.com/track/abcdefghijklmnopqrstuv?si=abc")
        player.search("https://open.spotify.com.example.com/track/abcdefghijklmnopqrstuv")
        player.search("https://music.amazon.com/albums/B012345678?trackAsin=B098765432")
        player.library_query.set("rhythm & blues")
        for provider in (3, 4, 5):
            player.catalog.selection_set("provider-" + str(provider))
            player.open_catalog(None)
        assert launches == [(0, "abcdefghijk"), (1, "track/abcdefghijklmnopqrstuv"),
            (2, "tracks/B098765432"), (3, "rhythm & blues"), (4, "rhythm & blues"), (5, "rhythm & blues")]
finally:
    root.destroy()

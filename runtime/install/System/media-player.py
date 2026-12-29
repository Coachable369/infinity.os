"""InfinityOS Media Player. Media bytes and sound output belong to the signed-in session."""
import sys
import time
import re
from urllib.parse import parse_qs, urlsplit
import tkinter as tk
from tkinter import ttk
import _infinity_media as codec

from infinity_uikit import workspace_header


CANVAS, PANEL, SILVER, LIGHT, MUTED = "#0a1624", "#0b1520", "#34485d", "#edf4fb", "#a7b9cc"

# ------------------------=
# FUNC: timestamp
# DESC: Formats position and duration without requiring a wall clock or time zone.
# ------------------=
def timestamp(seconds):
    minutes, seconds = divmod(max(0, int(seconds)), 60)
    return f"{minutes}:{seconds:02d}"


# ------------------------=
# FUNC: stream_link
# DESC: Converts supported share URLs to an allowlisted provider and resource identifier.
# ------------------=
def stream_link(text):
    url = urlsplit(text.strip())
    if url.scheme != "https":
        return None
    if url.netloc in ("youtube.com", "www.youtube.com", "m.youtube.com", "youtu.be"):
        if url.netloc == "youtu.be":
            video = url.path.lstrip("/")
        elif url.path == "/watch":
            video = parse_qs(url.query).get("v", [""])[0]
        else:
            video = url.path.removeprefix("/shorts/") if url.path.startswith("/shorts/") else ""
        if re.fullmatch(r"[A-Za-z0-9_-]{11}", video):
            return 0, video
    if url.netloc == "open.spotify.com":
        item = url.path.strip("/")
        if re.fullmatch(r"(track|album|playlist|episode|show|artist)/[A-Za-z0-9]{22}", item):
            return 1, item
    if url.netloc == "music.amazon.com":
        item = url.path.strip("/")
        if re.fullmatch(r"(albums|tracks|playlists|artists)/[A-Z0-9]{10}", item):
            track = parse_qs(url.query).get("trackAsin", [""])[0]
            if item.startswith("albums/") and re.fullmatch(r"[A-Z0-9]{10}", track):
                return 2, "tracks/" + track
            return 2, item
    return None


class TransportButton(tk.Canvas):
    # ------------------------=
    # FUNC: __init__
    # DESC: Implements the kit's circular primary transport with pointer and keyboard activation.
    # ------------------=
    def __init__(self, parent, command, skin, key):
        self.width_px = 64 if key == "play" else 62
        super().__init__(parent, width=self.width_px, height=64, bg=CANVAS,
                         borderwidth=0, highlightthickness=0, takefocus=True)
        self.skin, self.key, self.command = skin, key, command
        self.paused, self.hovered, self.focused = True, False, False
        self.bind("<ButtonPress-1>", lambda event: self.focus_set())
        self.bind("<ButtonRelease-1>", self.release)
        self.bind("<Return>", self.activate)
        self.bind("<space>", self.activate)
        for event, attr, value in (("<FocusIn>", "focused", True), ("<FocusOut>", "focused", False),
                                   ("<Enter>", "hovered", True), ("<Leave>", "hovered", False)):
            self.bind(event, lambda e, a=attr, v=value: self.highlight(a, v))
        self.draw()

    # ------------------------=
    # FUNC: release
    # DESC: Activates the key when the pointer releases inside its face.
    # ------------------=
    def release(self, event):
        if 0 <= event.x < self.width_px and 0 <= event.y < 64:
            return self.activate()

    # ------------------------=
    # FUNC: activate
    # DESC: Handles keyboard and pointer activation once.
    # ------------------=
    def activate(self, event=None):
        self.command()
        return "break"

    # ------------------------=
    # FUNC: highlight
    # DESC: Retains hover and keyboard focus independently.
    # ------------------=
    def highlight(self, attr, value):
        setattr(self, attr, value)
        self.draw()

    # ------------------------=
    # FUNC: configure
    # DESC: Selects the play or pause face when playback state changes.
    # ------------------=
    def configure(self, **options):
        if "text" in options:
            self.paused = options.pop("text") != "Pause"
            self.draw()
        if options:
            super().configure(**options)

    # ------------------------=
    # FUNC: draw
    # DESC: Clips the generated metal and glass faces to each key's native hit area.
    # ------------------=
    def draw(self):
        self.delete("all")
        offset = {"previous": 0, "play": 62 if self.paused else 126, "next": 190}[self.key]
        self.create_image(-offset, 0, anchor="nw", image=self.skin)
        if self.focused or self.hovered:
            self.create_line(8, 62, self.width_px-8, 62, fill="#e7e7e7", width=2)


class MediaRail(tk.Canvas):
    """A seek or volume rail with a six-pixel track and sapphire thumb."""

    # ------------------------=
    # FUNC: __init__
    # DESC: Bind the rail to pointer, focus and arrow-key input.
    # ------------------=
    def __init__(self, parent, maximum, variable=None, commit=None, begin=None, width=100):
        super().__init__(parent, width=width, height=24, bg=CANVAS, borderwidth=0,
                         highlightthickness=0, takefocus=True)
        self.maximum, self.variable = maximum, variable
        self.commit, self.begin = commit, begin
        self.value = variable.get() if variable is not None else 0
        self.bind("<Configure>", self.draw)
        self.bind("<FocusIn>", self.draw)
        self.bind("<FocusOut>", self.draw)
        self.bind("<ButtonPress-1>", self.press)
        self.bind("<B1-Motion>", self.move)
        self.bind("<ButtonRelease-1>", self.release)
        self.bind("<Left>", lambda event: self.nudge(-1))
        self.bind("<Right>", lambda event: self.nudge(1))

    # ------------------------=
    # FUNC: set
    # DESC: Refresh the displayed position and any bound volume setting.
    # ------------------=
    def set(self, value):
        self.value = min(self.maximum, max(0, value))
        if self.variable is not None:
            self.variable.set(round(self.value))
        self.draw()

    # ------------------------=
    # FUNC: draw
    # DESC: Draw the reference rail, filled portion and focus indicator.
    # ------------------=
    def draw(self, event=None):
        right = (self.winfo_width() or 0) - 8
        if right <= 8:
            return
        x = 8 + (right - 8) * self.value / max(1, self.maximum)
        self.delete("all")
        self.create_line(8, 12, right, 12, fill=SILVER, width=4)
        self.create_line(8, 12, x, 12, fill="#469fee", width=4)
        self.create_oval(x-6, 6, x+6, 18, fill="#59adfa",
                         outline=LIGHT if self.focus_get() is self else "#67aeed")

    # ------------------------=
    # FUNC: move
    # DESC: Map the pointer to the bounded media position.
    # ------------------=
    def move(self, event):
        self.set((event.x-8) * self.maximum / max(1, self.winfo_width()-16))

    # ------------------------=
    # FUNC: press
    # DESC: Keep periodic playback updates from overriding the drag position.
    # ------------------=
    def press(self, event):
        self.focus_set()
        if self.begin:
            self.begin()
        self.move(event)

    # ------------------------=
    # FUNC: release
    # DESC: Apply the selected position on release.
    # ------------------=
    def release(self, event):
        self.move(event)
        if self.commit:
            self.commit(event)

    # ------------------------=
    # FUNC: nudge
    # DESC: Apply a single keyboard increment through the same seek callback.
    # ------------------=
    def nudge(self, direction):
        self.set(self.value + direction * max(1, self.maximum / 100))
        if self.commit:
            self.commit(None)
        return "break"


class Player:
    # ------------------------=
    # FUNC: __init__
    # DESC: Builds the native player window and loads the selected object or opens its library.
    # ------------------=
    def __init__(self, root, initial=None, scene_path="/System/app-screens.json"):
        self.root = root
        self.scene_path = scene_path
        root.title("Media Player")
        root.configure(bg=CANVAS)
        root.geometry("960x640")
        root.minsize(800, 600)
        self.raw = self.audio = self.video = self.pending_video = None
        self.pcm = bytearray()
        self.target = self.duration = self.position = 0.0
        self.playing = self.dragging = self.eof = False
        self.paths = []
        self.visible_paths = []
        self.durations = {}
        self.catalog_accounts = {}
        self.online_pages = {}
        self.online_query = ""
        self.current = None
        self.ticket = None
        self.mini = None
        self.rate = max(16000, codec.io(2, b"", 0))
        self.title = tk.StringVar(value="Media library")
        self.status = tk.StringVar(value="Ready")
        menus = (
            ("File", (("Open file…", self.open_file), ("Open library", self.library), ("YouTube web player…", lambda: self.provider(0)),
                      ("Spotify web player…", lambda: self.provider(1)),
                      ("Amazon Music web player…", lambda: self.provider(2)),
                      ("Search genre on YouTube…", lambda: self.genre(3)),
                      ("Search genre on Spotify…", lambda: self.genre(4)),
                      ("Search genre on Amazon Music…", lambda: self.genre(5)), ("Close", self.close))),
            ("Playback", (("Play or pause", self.toggle), ("Previous", lambda: self.step(-1)),
                          ("Next", lambda: self.step(1)), ("Minimize to desktop widget", self.compact))),
            ("View", (("Now Playing", lambda: self.show_view("Now Playing")),
                      ("Library", self.library), ("Mini player", self.compact))),
            ("Help", (("Player controls", lambda: self.status.set(
                "Search for a file and press Enter. Use Playback for transport controls.")),)),
        )
        self.header = workspace_header(root, menus, "Search", self.search, dividers=True)
        style = ttk.Style(root)
        self.library_query = tk.StringVar(root, value="")
        entry = self.header["search.field"]
        entry.configure(textvariable=self.library_query, takefocus=True)
        # Native Tk requires an explicit focus claim on the user's gesture.
        entry.bind("<ButtonPress-1>", lambda event: entry.focus_force(), add="+")
        root.bind("<Control-f>", lambda event: entry.focus_force())
        root.bind("<Command-f>", lambda event: entry.focus_force())
        library = tk.Frame(root, bg=PANEL)
        library.pack(side="left", fill="y")
        self.library_heading = ttk.Label(library, text="Library", background=PANEL, foreground=MUTED)
        entry.configure(font=("Inter", -16))
        style.configure("Media.TButton", background="#142333", foreground=LIGHT, bordercolor=SILVER)
        style.map("Media.TButton", background=[("pressed", "#193c5b"), ("active", "#20384e")])
        # The sidebar owns the divider. Treeview's default field draws a second frame.
        style.layout("Media.Treeview", [("Treeview.treearea", {"sticky": "nsew"})])
        style.configure("Media.Treeview", background=PANEL, fieldbackground=PANEL, foreground=LIGHT,
                        rowheight=52, font=("Inter", -15), borderwidth=0)
        style.map("Media.Treeview", background=[("selected", "#182d43")], foreground=[("selected", LIGHT)])
        self.library_items = ttk.Treeview(library, columns=("duration",), style="Media.Treeview",
                                          show="tree", selectmode="browse")
        self.library_items.column("#0", width=205, minwidth=85, stretch=True)
        self.library_items.column("duration", width=44, minwidth=36, stretch=False, anchor="e")
        self.library_items.pack(fill="both", expand=True, padx=16)
        self.category = "All media"
        self.navigation = ttk.Treeview(library, style="Media.Treeview", show="tree", selectmode="browse")
        self.navigation.column("#0", width=160)
        for name in ("All media", "Music", "Videos"):
            self.navigation.insert("", "end", iid=name, text="   " + name)
        self.navigation.selection_set(self.category)
        self.navigation.bind("<<TreeviewSelect>>", self.select_category)
        self.play_selection = self.button(library, "Open file…", self.open_file)
        self.play_selection.pack(fill="x", padx=16, pady=16)
        self.library_items.bind("<Return>", self.choose)
        self.library_items.bind("<Double-Button-1>", self.choose)
        self.library_query.trace_add("write", lambda *_: self.filter_library(self.library_query.get()))
        head = tk.Frame(root, bg=CANVAS)
        head.pack(fill="x")
        self.caption = tk.Frame(head, bg=CANVAS)
        self.caption.pack(anchor="w")
        tk.Label(self.caption, textvariable=self.title, anchor="w", font=("Inter", -25, "bold"),
                 bg=CANVAS, fg=LIGHT).pack(anchor="w")
        self.note = tk.Label(self.caption, textvariable=self.status, bg=CANVAS, fg=MUTED,
                             anchor="w", font=("Inter", -15))
        self.note.pack(anchor="w")
        controls = tk.Frame(root, bg=CANVAS, highlightbackground=SILVER, highlightthickness=1)
        controls.pack(side="bottom", fill="x")
        display = tk.Frame(controls, bg=CANVAS)
        display.pack(fill="x", padx=24, pady=(10, 0))
        self.time = tk.Label(display, text="0:00", bg=CANVAS, fg=LIGHT)
        self.time.pack(side="left")
        self.end_time = tk.Label(display, text="0:00", bg=CANVAS, fg=LIGHT)
        self.end_time.pack(side="right")
        self.slider = MediaRail(display, 1, commit=self.drop_seek,
                                begin=lambda: setattr(self, "dragging", True))
        self.slider.pack(fill="x", expand=True, padx=12)
        self.volume = tk.IntVar(value=85)
        transport_row = tk.Frame(controls, bg=CANVAS, height=72)
        transport_row.pack(fill="x")
        transport_row.pack_propagate(False)
        bar = tk.Frame(transport_row, bg=CANVAS)
        bar.place(relx=.5, y=4, anchor="n")
        self.key_skin = tk.PhotoImage(file="/System/media-transport.png")
        TransportButton(bar, lambda: self.step(-1), self.key_skin, "previous").pack(side="left")
        self.transport = TransportButton(bar, self.toggle, self.key_skin, "play")
        self.transport.pack(side="left")
        TransportButton(bar, lambda: self.step(1), self.key_skin, "next").pack(side="left")
        volume = tk.Frame(transport_row, bg=CANVAS)
        volume.pack(side="right", padx=8, pady=24)
        tk.Label(volume, text="Volume", fg=MUTED, bg=CANVAS).pack(side="left", padx=8)
        MediaRail(volume, 100, variable=self.volume).pack(side="left")
        viewport = tk.Frame(root, bg=CANVAS, width=512, height=288)
        viewport.pack(fill="both", expand=True, padx=24, pady=8)
        viewport.pack_propagate(False)
        self.screen = tk.Label(viewport, bg=CANVAS, borderwidth=0)
        self.screen.pack(fill="both", expand=True)
        self.art = tk.PhotoImage(file="/System/media-cover.png")
        self.thumbnail = self.art.subsample(max(1, (self.art.width()+39)//40))
        viewport.bind("<Configure>", self.fit_cover)
        self.cover_display = self.art
        self.screen.configure(image=self.art)
        self.catalog = ttk.Treeview(viewport, columns=("title", "type", "folder"), style="Media.Treeview",
                                    show="headings", selectmode="browse")
        for key, label, width in (("title", "Title", 210), ("type", "Type", 65), ("folder", "Folder", 150)):
            self.catalog.heading(key, text=label, anchor="w")
            self.catalog.column(key, width=width, minwidth=45, anchor="w")
        self.catalog.bind("<Double-Button-1>", self.open_catalog)
        self.catalog.bind("<Return>", self.open_catalog)
        self.catalog.bind("<<TreeviewSelect>>", self.select_catalog)
        self.show_view("Now Playing")
        root.bind("<space>", self.space)
        from infinity_app_design import apply
        apply(root, "media", menu=self.header["menu"], content=viewport)
        widgets = dict(self.header, track=head, artwork=viewport, transport=controls, library=library,
            **{"library.heading": self.library_heading, "library.results": self.library_items, "library.play": self.play_selection})
        self.workspace_scene = self.bind_screen(root, "workspace", widgets)
        self.library_divider = tk.Frame(library, background="#29394b", borderwidth=0,
                                        highlightthickness=0, takefocus=False)
        self.library_divider.place(relx=1, rely=0, relheight=1, width=1, anchor="ne")
        self.header["search"].lift()
        root.protocol("WM_DELETE_WINDOW", self.close)
        if initial:
            self.scan()
            self.filter_library("")
            root.after(1, lambda: self.open(initial))
        else:
            self.scan()
            self.filter_library("")

        self.root.after(160, self.open_request)

    # ------------------------=
    # FUNC: fit_cover
    # DESC: Center the cover and align the caption to its left edge on resize.
    # ------------------=
    def fit_cover(self, event):
        if getattr(self, "fit_ticket", None):
            self.root.after_cancel(self.fit_ticket)
        self.fit_ticket = self.root.after(80, lambda: self.size_cover(event.width, event.height))

    # ------------------------=
    # FUNC: size_cover
    # DESC: Fit the complete sleeve to the viewport and align the caption to its visible edge.
    # ------------------=
    def size_cover(self, width, height):
        self.fit_ticket = None
        if min(width, height) < 2:
            return
        sw, sh = self.art.width(), self.art.height()
        scale = min(width / sw, height / sh, 1.0)
        w, h = max(1, round(sw * scale)), max(1, round(sh * scale))
        if (w, h) != getattr(self, "cover_size", None):
            self.cover_size = (w, h)
            if (w, h) == (sw, sh):
                self.cover_display = self.art
            else:
                if not hasattr(self, "cover_rgb"):
                    data = self.art.tk.call(str(self.art), "data", "-format", "ppm")
                    self.cover_rgb = data.split(b"\n", 3)[3]
                offsets = [x * sw // w * 3 for x in range(w)]
                image = bytearray(f"P6\n{w} {h}\n255\n".encode())
                for y in range(h):
                    start = (y * sh // h) * sw * 3
                    row = self.cover_rgb[start:start + sw * 3]
                    image.extend(b"".join(row[x:x+3] for x in offsets))
                self.cover_display = tk.PhotoImage(data=bytes(image), format="PPM")
            if self.video is None:
                self.screen.configure(image=self.cover_display)
        self.caption.pack_configure(padx=max(0, (width - w)//2))

    # ------------------------=
    # FUNC: space
    # DESC: Leaves keyboard activation to focused interactive controls.
    # ------------------=
    def space(self, event):
        if event.widget.winfo_class() not in ("Entry", "TEntry", "TButton", "TMenubutton", "TScale", "Menu"):
            self.toggle()
            return "break"

    # ------------------------=
    # FUNC: search
    # DESC: Opens a supported share link or selects the first matching local track.
    # ------------------=
    def search(self, query):
        if query.strip().lower().startswith(("http:", "https:")):
            try:
                target = stream_link(query)
            except ValueError:
                target = None
            if target is None:
                self.status.set("Paste a YouTube, Spotify or Amazon Music link.")
            else:
                self.provider(*target)
        else:
            self.show_view("Library")
            self.online_query = query.strip()
            self.online_pages.clear()
            if self.online_query and len(self.online_query) <= 96:
                for service in self.catalog_accounts:
                    self.load_online_page(service, [None])
            self.filter_library(query)
            rows = self.catalog.get_children()
            if rows:
                self.catalog.focus_set()
                selected = self.catalog.selection() or rows[:1]
                self.catalog.selection_set(selected[0])
                self.catalog.focus(selected[0])

    # ------------------------=
    # FUNC: load_online_page
    # DESC: Keeps each connected catalog's cursor history separate and retains its current page on failure.
    # ------------------=
    def load_online_page(self, service, history):
        from infinity_music_catalog import search_tracks
        grant = self.catalog_accounts[service]
        try:
            tracks, following = search_tracks(service, self.online_query, grant["token"], history[-1],
                device_id=grant.get("device_id"), market=grant.get("market"), youtube_oauth=True)
        except (ValueError, OSError, KeyError, TypeError):
            self.status.set(service + " catalog unavailable. Check your connection and account.")
            return
        self.online_pages[service] = (tracks, history, following)

    # ------------------------=
    # FUNC: genre
    # DESC: Submits a genre to the selected service using the shared search field.
    # ------------------=
    def genre(self, provider):
        query = self.library_query.get().strip()
        if query and len(query.encode("utf-8")) <= 96:
            self.provider(provider, query)
        else:
            self.status.set("Enter a genre in the search field (up to 96 UTF-8 bytes), then choose the service in File.")
            self.header["search.field"].focus_set()

    # ------------------------=
    # FUNC: provider
    # DESC: Hands the selected official web player to the session browser.
    # ------------------=
    def provider(self, index, item=""):
        if codec.io(8, item.encode("utf-8"), index) != 0:
            self.status.set("The streaming browser is unavailable.")
        else:
            self.status.set("Opened in Infinity Browser")


    # ------------------------=
    # FUNC: compact
    # DESC: Shares the running transport and track metadata with a compact desktop window.
    # ------------------=
    def compact(self):
        if self.mini is None:
            win = self.mini = tk.Toplevel(self.root)
            win.title("Media Player")
            win.configure(bg=PANEL)
            win.geometry("440x142")
            win.minsize(440, 142)
            self.sleeve = self.art.subsample(max(1, (self.art.width()+87)//88))
            widgets = {
                "cover": tk.Label(win, image=self.sleeve, bg=PANEL),
                "title": ttk.Label(win, background=PANEL, textvariable=self.title, anchor="w", foreground=LIGHT,
                                  font=("Inter", -18, "bold")),
                "status": ttk.Label(win, background=PANEL, textvariable=self.status, anchor="w", justify="left", wraplength=310, foreground=MUTED),
            }
            for key, label, callback in (
                ("previous", "Prev", lambda: self.step(-1)), ("toggle", "Play", self.toggle),
                ("next", "Next", lambda: self.step(1)), ("expand", "Expand", self.expand)):
                widgets[key] = self.button(win, label, callback)
            self.mini_toggle = widgets["toggle"]
            from infinity_app_scene import ScreenBindings, load
            registry = {key: (None, "label" if key in ("cover", "title", "status") else "button")
                        for key in widgets}
            self.compact_scene = ScreenBindings(win, load("media", "compact", registry, self.scene_path), widgets)
            win.protocol("WM_DELETE_WINDOW", self.expand)
            win.bind("<Escape>", lambda event: self.expand())
        self.mini_toggle.configure(text="Pause" if self.playing else "Play")
        self.mini.deiconify()
        self.root.withdraw()
        self.mini.lift()
        self.mini_toggle.focus_set()

    # ------------------------=
    # FUNC: expand
    # DESC: Restores the workspace without reopening media or seeking.
    # ------------------=
    def expand(self):
        self.root.deiconify()
        self.mini.withdraw()
        self.root.lift()
        self.transport.focus_set()

    # ------------------------=
    # FUNC: open_request
    # DESC: Accepts a double-click handoff from File Navigator while this player window is already open.
    # ------------------=
    def open_request(self):
        path = codec.io(7, b"", 0)
        if path:
            self.open(path)
        self.root.after(160, self.open_request)

    # ------------------------=
    # FUNC: button
    # DESC: Creates a keyboard-accessible transport control.
    # ------------------=
    def button(self, parent, label, action):
        return ttk.Button(parent, text=label, command=action,
                          style="Media.TButton")

    # ------------------------=
    # FUNC: scan
    # DESC: Refreshes only the files the kernel currently allows this account to open.
    # ------------------=
    def scan(self):
        self.paths.clear()
        for i in range(128):
            path = codec.io(0, b"", i)
            if path is None:
                break
            self.paths.append(path)
        self.paths.sort(key=str.casefold)

    # ------------------------=
    # FUNC: open_file
    # DESC: Opens the OS file panel on media objects available to this player.
    # ------------------=
    def open_file(self):
        from tkinter.filedialog import Open
        from infinity_file_dialog import Catalog, show
        self.scan()
        path = show(Open(self.root), False, parent=self.root, title="Open media",
                    initialdir="/", catalog=Catalog(self.paths))
        if path:
            self.open(path)

    # ------------------------=
    # FUNC: library
    # DESC: Opens a single reusable chooser of accessible media objects.
    # ------------------=
    def library(self, query=""):
        self.scan()
        if self.library_query.get() == query:
            self.filter_library(query)
        else:
            self.library_query.set(query)
        self.show_view("Library")
        self.catalog.focus_set()

    # ------------------------=
    # FUNC: choose
    # DESC: Plays the selected authorized object by identity rather than its displayed filename.
    # ------------------=
    def choose(self, event=None):
        selected = self.library_items.selection()
        if selected and int(selected[0]) < len(self.visible_paths):
            self.open(self.visible_paths[int(selected[0])])
        return "break"

    # ------------------------=
    # FUNC: bind_screen
    # DESC: Attaches Studio geometry to the player or library while retaining each playback callback.
    # ------------------=
    def bind_screen(self, window, screen, widgets):
        from infinity_app_scene import ScreenBindings, load
        registry = {"menu": (None, "panel"), "menu.file": ("menu", "button"),
                    "search": (None, "panel"), "search.label": ("search", "label"),
                    "search.field": ("search", "field")}
        if screen == "workspace":
            registry.update({"menu.view": ("menu", "button"), "menu.playback": ("menu", "button"), "menu.help": ("menu", "button"),
                             "track": (None, "panel"), "artwork": (None, "panel"),
                             "transport": (None, "panel"), "library": (None, "panel"),
                             "library.heading": ("library", "label"), "library.results": ("library", "table"),
                             "library.play": ("library", "button")})
        else:
            registry.update({"results": (None, "table"), "play": (None, "button")})
        try:
            return ScreenBindings(window, load("media", screen, registry, self.scene_path), widgets)
        except FileNotFoundError:
            return None
        except (OSError, ValueError) as error:
            self.status.set("Media layout: " + str(error))
            return None

    # ------------------------=
    # FUNC: show_view
    # DESC: Switches between the browsable library and live video surface without interrupting playback.
    # ------------------=
    def show_view(self, name):
        if name == "Library":
            self.navigation.place(in_=self.library_items, relwidth=1, relheight=1)
            self.navigation.lift()
            self.screen.pack_forget()
            self.catalog.pack(fill="both", expand=True)
            self.catalog.lift()
        else:
            self.catalog.pack_forget()
            self.screen.pack(fill="both", expand=True)
            self.navigation.place_forget()

    # ------------------------=
    # FUNC: select_category
    # DESC: Applies the selected media category alongside the current search.
    # ------------------=
    def select_category(self, event):
        rows = self.navigation.selection()
        if rows and self.category != rows[0]:
            self.category = rows[0]
            self.filter_library(self.library_query.get())

    # ------------------------=
    # FUNC: select_catalog
    # DESC: Keeps library playback actions pointed at the highlighted row.
    # ------------------=
    def select_catalog(self, event):
        rows = self.catalog.selection()
        if rows and self.library_items.exists(rows[0]):
            self.library_items.selection_set(rows[0])

    # ------------------------=
    # FUNC: open_catalog
    # DESC: Opens the selected library item through the normal decoder path.
    # ------------------=
    def open_catalog(self, event):
        rows = self.catalog.selection()
        if not rows:
            return
        if rows[0] in ("page-next", "page-previous"):
            step = 1 if rows[0] == "page-next" else -1
            self.filter_library(self.library_query.get(), self.catalog_page + step)
            return "break"
        if rows[0] in self.online_controls:
            service, direction = self.online_controls[rows[0]]
            _, history, following = self.online_pages[service]
            target = history + [following] if direction == 1 else history[:-1]
            self.load_online_page(service, target)
            self.filter_library(self.library_query.get(), self.catalog_page)
            return "break"
        if rows[0] in self.online_tracks:
            self.status.set("In-player streaming is unavailable for this track.")
            return "break"
        if rows[0] in self.provider_rows:
            return self.genre(self.provider_rows[rows[0]])
        if self.library_items.exists(rows[0]):
            self.select_catalog(event)
            return self.choose()
        return "break"

    # ------------------------=
    # FUNC: filter_library
    # DESC: Filters authorized paths and selects the first visible match for keyboard playback.
    # ------------------=
    def filter_library(self, query, page=0):
        items = self.library_items
        items.delete(*items.get_children())
        self.catalog.delete(*self.catalog.get_children())
        query = query.strip().casefold()
        self.visible_paths = [path for path in self.paths if query in path.casefold()]
        if self.category != "All media":
            music = self.category == "Music"
            self.visible_paths = [path for path in self.visible_paths
                                  if path.lower().endswith((".wav", ".mp3")) == music]
        page_size = 25
        pages = max(1, (len(self.visible_paths) + page_size - 1) // page_size)
        self.catalog_page = max(0, min(page, pages - 1))
        start = self.catalog_page * page_size
        filenames = [path.rsplit("/", 1)[-1] for path in self.visible_paths]
        for index, (path, filename) in enumerate(zip(self.visible_paths, filenames)):
            folder = path.rsplit("/", 1)[0]
            if start <= index < start + page_size:
                self.catalog.insert("", "end", iid=str(index), values=(filename, filename.rpartition(".")[2].upper(), folder))
            if filenames.count(filename) > 1:
                parent = path.rsplit("/", 2)[-2]
                filename += "  /  " + parent
            artist, separator, title = filename.rsplit(".", 1)[0].partition(" - ")
            caption = title + "\n" + artist if separator and filenames.count(path.rsplit("/", 1)[-1]) == 1 else filename
            items.insert("", "end", iid=str(index), text=caption, image=self.thumbnail,
                         values=(self.durations.get(path, ""),))
        for key, offset, caption in (("page-previous", -1, "Previous page"), ("page-next", 1, "Next page")):
            target = self.catalog_page + offset
            if 0 <= target < pages:
                self.catalog.insert("", "end", iid=key, values=(caption, "Library", f"Page {target + 1} of {pages}"))
        self.online_tracks = {}
        self.online_controls = {}
        self.provider_rows = {}
        if self.online_query.casefold() != query:
            self.online_pages.clear()
            self.online_query = ""
        if query and self.category != "Videos":
            for index, service in enumerate(("YouTube", "Spotify", "Amazon Music"), start=3):
                if service in self.online_pages:
                    tracks, history, following = self.online_pages[service]
                    group = "catalog-" + str(index)
                    self.catalog.insert("", "end", iid=group, values=(service, "Tracks", f"Page {len(history)}"))
                    for ordinal, (track_id, title, artist) in enumerate(tracks):
                        key = f"{group}-track-{ordinal}"
                        self.online_tracks[key] = (service, track_id)
                        self.catalog.insert("", "end", iid=key, values=(title, service, artist))
                    for direction, available, label in ((-1, len(history) > 1, "Previous page"), (1, following, "Next page")):
                        if available:
                            key = f"{group}-page-{direction}"
                            self.online_controls[key] = (service, direction)
                            self.catalog.insert("", "end", iid=key, values=(label, service, ""))
                    continue
                key = "provider-" + str(index)
                self.provider_rows[key] = index
                self.catalog.insert("", "end", iid=key, values=("Search " + service, "Online search", service))
        self.library_heading.configure(text="LIBRARY   /   " + str(len(self.visible_paths)))
        self.play_selection.configure(state="normal")
        if self.visible_paths:
            index = self.visible_paths.index(self.current) if self.current in self.visible_paths else 0
            items.selection_set(str(index))
            visible = str(index) if self.catalog.exists(str(index)) else str(start)
            self.catalog.selection_set(visible)
            self.catalog.focus(visible)
            if not self.current:
                self.status.set("Ready")
        elif not self.playing:
            self.status.set("No matches. Try a different search." if self.paths else "Add an audio or video file to your library.")

    # ------------------------=
    # FUNC: open
    # DESC: Opens independent audio and video tracks and starts playback after a successful decode.
    # ------------------=
    def open(self, path):
        self.pause()
        self.audio = self.video = self.raw = None
        self.show_view("Now Playing")
        self.current = path
        self.position = self.target = self.duration = 0
        self.slider.set(0)
        self.time.configure(text="0:00")
        self.end_time.configure(text="0:00")
        if path in self.visible_paths:
            row = str(self.visible_paths.index(path))
            self.library_items.selection_set(row)
            self.library_items.see(row)
        filename = path.rsplit("/", 1)[-1]
        stem = filename.rsplit(".", 1)[0] or filename
        artist, separator, name = stem.partition(" - ")
        self.track_artist = artist if separator else ""
        self.title.set(name if separator else stem)
        self.screen.configure(image=self.cover_display)
        try:
            self.raw = codec.io(1, path.encode(), 0)
            self.rate = max(16000, codec.io(2, b"", 0))
            a = codec.open(self.raw, 0, self.rate)
            v = codec.open(self.raw, 1, self.rate)
            if a and codec.io(2, b"", 0) < 0:
                raise OSError("No audio output device available")
            self.audio, self.video = a and a[0], v and v[0]
            if not (a or v):
                raise ValueError("No playable audio or video track")
            self.duration = max((a or (0,0))[1], (v or (0,0))[1])
            self.durations[path] = timestamp(self.duration)
            if path in self.visible_paths:
                self.library_items.set(str(self.visible_paths.index(path)), "duration", self.durations[path])
            self.end_time.configure(text=self.durations[path])
            self.slider.maximum = max(1, self.duration)
            self.position = self.target = 0
            self.play(fresh=True)
        except (ValueError, OSError, MemoryError) as exc:
            self.status.set(str(exc))

    # ------------------------=
    # FUNC: play
    # DESC: Restarts the playback clock from the selected position and schedules the first frame.
    # ------------------=
    def play(self, fresh=False):
        if not self.audio and not self.video:
            self.choose()
            return
        self.pending_video = None
        self.pcm.clear()
        self.eof = False
        self.audio_done = not self.audio
        self.video_done = not self.video
        self.wait_start = None
        if self.position >= self.duration and self.duration > 0:
            self.position = 0
        self.target = self.position
        self.submitted = self.chunk_start = self.position
        try:
            for stream in (self.audio, self.video):
                if stream and not fresh:
                    codec.seek(stream, self.position)
        except ValueError as exc:
            self.status.set(str(exc))
            return
        self.clock = time.monotonic() - self.position
        self.playing = True
        self.status.set(self.track_artist or "Playing")
        self.transport.configure(text="Pause")
        if self.mini is not None:
            self.mini_toggle.configure(text="Pause")
        self.tick()

    # ------------------------=
    # FUNC: pause
    # DESC: Cancels scheduled decoding and releases this player's audio lease.
    # ------------------=
    def pause(self):
        if self.ticket is not None:
            self.root.after_cancel(self.ticket)
            self.ticket = None
        if self.playing and not self.audio:
            self.position = max(0.0, time.monotonic() - self.clock)
        self.playing = False
        codec.io(4, b"", 0)
        self.transport.configure(text="Play")
        if self.mini is not None:
            self.mini_toggle.configure(text="Play")
        self.status.set("Paused")

    # ------------------------=
    # FUNC: toggle
    # DESC: Applies Play or Pause consistently from the keyboard and transport.
    # ------------------=
    def toggle(self):
        self.pause() if self.playing else self.play()

    # ------------------------=
    # FUNC: step
    # DESC: Opens the adjacent file in the user's sorted library.
    # ------------------=
    def step(self, delta):
        if self.visible_paths:
            paths = self.visible_paths
            if self.current in paths:
                index = (paths.index(self.current) + delta) % len(paths)
            else:
                index = 0 if delta > 0 else -1
            self.open(paths[index])

    # ------------------------=
    # FUNC: drop_seek
    # DESC: Changes playback position after releasing the scrubber.
    # ------------------=
    def drop_seek(self, event):
        active = self.playing
        self.pause()
        self.dragging = False
        self.position = self.slider.value
        if active:
            self.play()
        else:
            self.time.configure(text=timestamp(self.position))

    # ------------------------=
    # FUNC: tick
    # DESC: Paces decoded audio batches and timestamped video frames without blocking on the speaker.
    # ------------------=
    def tick(self):
        self.ticket = None
        if not self.playing:
            return
        try:
            if self.audio_done:
                self.position = time.monotonic() - self.clock
            if self.audio and not self.eof and len(self.pcm) < self.rate * 2:
                for _ in range(8):
                    frame = codec.next(self.audio)
                    if frame is None:
                        self.eof = True
                        break
                    pts, samples = frame
                    skip = min(len(samples)//4, max(0, round((self.target - pts)*self.rate)))
                    self.pcm.extend(samples[skip*4:])
                    if len(self.pcm) >= self.rate * 2:
                        break
            busy = codec.io(5, b"", 0)
            if self.audio and not self.audio_done:
                if busy > 0:
                    self.position = min(self.submitted, self.chunk_start + (busy-1)/self.rate)
                elif busy == 0:
                    self.position = self.submitted
                if busy < 0:
                    if self.wait_start is None:
                        self.wait_start = time.monotonic()
                    elif time.monotonic()-self.wait_start > 5:
                        raise OSError("Audio output is busy")
                else:
                    self.wait_start = None
            if self.pcm and (len(self.pcm) >= self.rate*2 or self.eof) and not busy:
                count = min(len(self.pcm), self.rate*4)
                result = codec.io(3, memoryview(self.pcm)[:count], self.volume.get())
                if result == 0:
                    self.chunk_start = self.submitted
                    self.submitted += count / (4 * self.rate)
                    del self.pcm[:count]
                    busy = 1
                elif result != -11:
                    raise OSError("Audio output unavailable")
            if self.audio and not self.audio_done and self.eof and not self.pcm and not busy:
                if self.video and not self.video_done:
                    self.clock = time.monotonic() - self.position
                self.audio_done = True
            if self.video and not self.video_done:
                for _ in range(3):
                    if self.pending_video is None:
                        self.pending_video = codec.next(self.video)
                    if self.pending_video is None:
                        self.video_done = True
                        break
                    pts, pixels = self.pending_video
                    if pts > self.position:
                        break
                    self.pending_video = None
                    if pts + .15 >= self.position:
                        self.picture = tk.PhotoImage(data=pixels, format="PPM")
                        self.screen.configure(image=self.picture)
            self.time.configure(text=timestamp(self.position))
            if not self.dragging:
                self.slider.set(self.position)
            if self.video_done and (not self.audio or self.eof and not self.pcm and not busy):
                self.pause()
                self.position = self.duration
                self.status.set("Finished")
                return
            self.ticket = self.root.after(16, self.tick)
        except (ValueError, OSError, tk.TclError, MemoryError) as exc:
            self.pause()
            self.status.set(str(exc))

    # ------------------------=
    # FUNC: close
    # DESC: Stops playback before destroying the native window.
    # ------------------=
    def close(self):
        self.pause()
        self.root.destroy()


if __name__ == "__main__":
    root = tk.Tk()
    Player(root, sys.argv[1] if len(sys.argv)>1 else None)
    root.mainloop()

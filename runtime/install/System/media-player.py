"""InfinityOS Media Player. Media bytes and sound output belong to the signed-in session."""
import sys
import time
import tkinter as tk
from tkinter import ttk
import _infinity_media as codec

from infinity_uikit import workspace_header
from infinity_uikit_artwork import COLORS

NAVY, PANEL, BLUE, LIGHT, MUTED = (COLORS[key] for key in ("canvas","panel","accent","text","muted"))

# ------------------------=
# FUNC: timestamp
# DESC: Formats position and duration without requiring a wall clock or time zone.
# ------------------=
def timestamp(seconds):
    minutes, seconds = divmod(max(0, int(seconds)), 60)
    return f"{minutes}:{seconds:02d}"


class TransportButton(tk.Canvas):
    # ------------------------=
    # FUNC: __init__
    # DESC: Implements the kit's circular primary transport with pointer and keyboard activation.
    # ------------------=
    def __init__(self, parent, command):
        super().__init__(parent, width=64, height=64, bg=NAVY, highlightthickness=0, takefocus=True)
        self.command, self.paused, self.focused = command, True, False
        self.bind("<Button-1>", lambda e: (self.focus_set(), self.command()))
        self.bind("<Return>", lambda e: self.activate())
        self.bind("<space>", lambda e: self.activate())
        self.bind("<FocusIn>", lambda e: self.highlight(True))
        self.bind("<FocusOut>", lambda e: self.highlight(False))
        self.bind("<Enter>", lambda e: self.highlight(True))
        self.bind("<Leave>", lambda e: self.highlight(False))
        self.draw()

    # ------------------------=
    # FUNC: activate
    # DESC: Consumes keyboard activation so the root's space shortcut does not toggle twice.
    # ------------------=
    def activate(self):
        self.command()
        return "break"

    # ------------------------=
    # FUNC: highlight
    # DESC: Applies the shared cyan focus ring without animation or layout changes.
    # ------------------=
    def highlight(self, active):
        self.focused = active
        self.draw()

    # ------------------------=
    # FUNC: configure
    # DESC: Keeps the existing transport state contract while presenting play and pause glyphs.
    # ------------------=
    def configure(self, **options):
        if "text" in options:
            self.paused = options.pop("text") != "Pause"
            self.draw()
        if options:
            super().configure(**options)

    # ------------------------=
    # FUNC: draw
    # DESC: Renders the sapphire circular transport and a clear white playback glyph.
    # ------------------=
    def draw(self):
        self.delete("all")
        self.create_oval(2, 2, 62, 62, fill="#1263df", outline="#6ee7ff" if self.focused else "#2799ec", width=2)
        self.create_arc(5, 5, 59, 59, start=20, extent=140, style="arc", outline="#72bfff", width=1)
        if self.paused:
            self.create_polygon(26, 20, 26, 44, 44, 32, fill=LIGHT, outline=LIGHT)
        else:
            self.create_rectangle(23, 21, 28, 43, fill=LIGHT, outline=LIGHT)
            self.create_rectangle(36, 21, 41, 43, fill=LIGHT, outline=LIGHT)


class Player:
    # ------------------------=
    # FUNC: __init__
    # DESC: Builds the native player window and loads the selected object or opens its library.
    # ------------------=
    def __init__(self, root, initial=None, scene_path="/System/app-screens.json"):
        self.root = root
        self.scene_path = scene_path
        root.title("Media Player")
        root.configure(bg=NAVY)
        root.geometry("960x640")
        root.minsize(800, 600)
        self.raw = self.audio = self.video = self.pending_video = None
        self.pcm = bytearray()
        self.target = self.duration = self.position = 0.0
        self.playing = self.dragging = self.eof = False
        self.paths = []
        self.current = None
        self.ticket = None
        self.rate = max(16000, codec.io(2, b"", 0))
        self.title = tk.StringVar(value="Your next favorite sound")
        self.status = tk.StringVar(value="Choose a file from your library")
        menus = (
            ("File", (("Open library", self.library), ("Close", self.close))),
            ("Playback", (("Play or pause", self.toggle), ("Previous", lambda: self.step(-1)),
                          ("Next", lambda: self.step(1)))),
            ("Help", (("Player controls", lambda: self.status.set(
                "Search for a file and press Enter. Use Playback for transport controls.")),)),
        )
        self.header = workspace_header(root, menus, "Search library", self.library)
        self.library_query = tk.StringVar(root, value="")
        self.header["search.field"].configure(textvariable=self.library_query)
        library = tk.Frame(root, bg=PANEL)
        library.pack(side="left", fill="y")
        self.library_heading = tk.Label(library, text="YOUR LIBRARY", anchor="w",
            font=("Inter", -14, "bold"), bg=PANEL, fg=MUTED)
        self.library_heading.pack(fill="x", padx=16, pady=16)
        style = ttk.Style(root)
        style.configure("Media.Treeview", background=PANEL, fieldbackground=PANEL, foreground=LIGHT,
            rowheight=52, font=("Inter", -16), borderwidth=0)
        style.map("Media.Treeview", background=[("selected", "#123d70")], foreground=[("selected", LIGHT)])
        style.configure("Media.Horizontal.TScale", background=NAVY, troughcolor="#203c60",
            bordercolor=NAVY, lightcolor=BLUE, darkcolor=BLUE, sliderlength=16, gripcount=0)
        self.library_items = ttk.Treeview(library, style="Media.Treeview", show="tree", selectmode="browse")
        self.library_items.column("#0", width=240, stretch=True)
        self.library_items.pack(fill="both", expand=True, padx=16)
        self.play_selection = self.button(library, "Play selection", self.choose, True)
        self.play_selection.pack(fill="x", padx=16, pady=16)
        self.library_items.bind("<Return>", self.choose)
        self.library_items.bind("<Double-Button-1>", self.choose)
        self.library_query.trace_add("write", lambda *_: self.filter_library(self.library_query.get()))
        head = tk.Frame(root, bg=NAVY)
        head.pack(fill="x", padx=20, pady=10)
        tk.Label(head, textvariable=self.title, anchor="center", font=("Inter", -24, "bold"),
                 bg=NAVY, fg=LIGHT).pack(side="left", expand=True, fill="x")
        # Reserve the transport before the expandable artwork in Tk's pack order.
        controls = tk.Frame(root, bg=NAVY)
        controls.pack(side="bottom", fill="x", padx=24, pady=(8, 16))
        self.note = tk.Label(controls, textvariable=self.status, bg=NAVY, fg=MUTED,
                             font=("Inter", -13), wraplength=700, justify="center")
        self.note.pack(fill="x", pady=(0, 4))
        self.slider = ttk.Scale(controls, from_=0, to=1, orient="horizontal")
        self.slider.configure(style="Media.Horizontal.TScale")
        self.slider.pack(fill="x")
        self.slider.bind("<ButtonPress-1>", lambda e: setattr(self, "dragging", True))
        self.slider.bind("<ButtonRelease-1>", self.drop_seek)
        self.volume = tk.IntVar(value=85)
        self.time = tk.Label(controls, text="0:00 / 0:00", bg=NAVY, fg=MUTED)
        self.time.pack()
        transport_row = tk.Frame(controls, bg=NAVY, height=72)
        transport_row.pack(fill="x")
        transport_row.pack_propagate(False)
        bar = tk.Frame(transport_row, bg=NAVY)
        bar.place(relx=.5, y=4, anchor="n")
        self.button(bar, "Previous", lambda: self.step(-1)).pack(side="left", padx=5)
        self.transport = TransportButton(bar, self.toggle)
        self.transport.pack(side="left", padx=5)
        self.button(bar, "Next", lambda: self.step(1)).pack(side="left", padx=5)
        volume = tk.Frame(transport_row, bg=NAVY)
        volume.pack(side="right", padx=8, pady=24)
        tk.Label(volume, text="Volume", fg=MUTED, bg=NAVY).pack(side="left", padx=8)
        ttk.Scale(volume, from_=0, to=100, variable=self.volume, length=100, orient="horizontal", style="Media.Horizontal.TScale").pack(side="left")
        viewport = tk.Frame(root, bg=NAVY, width=512, height=288)
        viewport.pack(fill="both", expand=True, padx=24, pady=8)
        viewport.pack_propagate(False)
        self.screen = tk.Label(viewport, bg=NAVY, borderwidth=0)
        self.screen.pack(fill="both", expand=True)
        original = tk.PhotoImage(file="/System/media-cover.png")
        factor = max(1, (original.width()+319)//320, (original.height()+319)//320)
        self.art = original.subsample(factor, factor)
        self.screen.configure(image=self.art)
        root.bind("<space>", lambda e: self.toggle() if e.widget is not self.header["search.field"] else None)
        from infinity_app_design import apply
        apply(root, "media", menu=self.header["menu"], content=viewport)
        widgets = dict(self.header, track=head, artwork=viewport, transport=controls, library=library,
            **{"library.heading": self.library_heading, "library.results": self.library_items, "library.play": self.play_selection})
        self.workspace_scene = self.bind_screen(root, "workspace", widgets)
        root.protocol("WM_DELETE_WINDOW", self.close)
        self.scan()
        if initial:
            root.after(1, lambda: self.open(initial))
        else:
            root.after(1, self.library)

        self.root.after(160, self.open_request)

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
    def button(self, parent, label, action, primary=False):
        return ttk.Button(parent, text=label, command=action,
                          style="Accent.TButton" if primary else "TButton")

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
    # FUNC: library
    # DESC: Opens a single reusable chooser of accessible media objects.
    # ------------------=
    def library(self, query=""):
        self.scan()
        self.library_query.set(query)
        self.filter_library(query)
        self.library_items.focus_set()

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
            registry.update({"menu.playback": ("menu", "button"), "menu.help": ("menu", "button"),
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
    # FUNC: filter_library
    # DESC: Filters authorized paths and selects the first visible match for keyboard playback.
    # ------------------=
    def filter_library(self, query):
        items = self.library_items
        items.delete(*items.get_children())
        query = query.strip().casefold()
        self.visible_paths = [path for path in self.paths if query in path.casefold()]
        for index, path in enumerate(self.visible_paths):
            items.insert("", "end", iid=str(index), text="  " + path.rsplit("/", 1)[-1])
        self.library_heading.configure(text="YOUR LIBRARY  ·  " + str(len(self.visible_paths)))
        self.play_selection.configure(state="normal" if self.visible_paths else "disabled")
        if self.visible_paths:
            items.selection_set("0")
            if not self.playing:
                self.status.set("Select a track and press Play.  Space pauses or resumes.")
        elif not self.playing:
            self.status.set("No matching media. Add WAV, MP3 or MP4 files to your Media folder.")

    # ------------------------=
    # FUNC: open
    # DESC: Opens independent audio and video tracks and starts playback after a successful decode.
    # ------------------=
    def open(self, path):
        self.pause()
        self.audio = self.video = self.raw = None
        self.current = path
        self.title.set(path.rsplit("/", 1)[-1])
        self.screen.configure(image=self.art)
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
            self.slider.configure(to=max(1, self.duration))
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
        self.status.set("Playing")
        self.transport.configure(text="Pause")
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
        if self.paths:
            i = self.paths.index(self.current) if self.current in self.paths else -1
            self.open(self.paths[(i + delta) % len(self.paths)])

    # ------------------------=
    # FUNC: drop_seek
    # DESC: Changes playback position after releasing the scrubber.
    # ------------------=
    def drop_seek(self, event):
        active = self.playing
        self.pause()
        self.dragging = False
        self.position = self.slider.get()
        if active:
            self.play()
        else:
            self.time.configure(text=f"{timestamp(self.position)} / {timestamp(self.duration)}")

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
            self.time.configure(text=f"{timestamp(self.position)} / {timestamp(self.duration)}")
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

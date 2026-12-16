"""InfinityOS Open and Save As panels for the standard tkinter file dialog API."""
import fnmatch
import os
import tkinter as tk
from tkinter import messagebox, ttk

from infinity_uikit import workspace_controls
from infinity_uikit_artwork import COLORS

EXAMPLES = "/InfinitySDK/Examples/InfinityCode"
FAMILIES = ("crystal-blue-glass", "luminous-obsidian", "frosted-quartz", "aurora-harmony")


class Catalog:
    """Read-only directories derived solely from the application's authorized object paths."""
    # ------------------------=
    # FUNC: __init__
    # DESC: Indexes accessible media objects without broadening filesystem access.
    # ------------------=
    def __init__(self, paths):
        self.children = {"/": set()}
        self.files = set()
        for path in paths:
            if not isinstance(path, str) or not path.startswith("/") or path.startswith("//") or path == "/" or os.path.normpath(path) != path:
                continue
            self.files.add(path)
            while path != "/":
                parent, name = os.path.split(path)
                self.children.setdefault(parent, set()).add(name)
                path = parent

    # ------------------------=
    # FUNC: isdir
    # DESC: Identifies directories containing accessible objects.
    # ------------------=
    def isdir(self, path):
        return path in self.children

    # ------------------------=
    # FUNC: isfile
    # DESC: Checks membership in the authorized catalog.
    # ------------------=
    def isfile(self, path):
        return path in self.files

    # ------------------------=
    # FUNC: listdir
    # DESC: Returns child names of a catalog directory.
    # ------------------=
    def listdir(self, path):
        if path not in self.children:
            raise FileNotFoundError(path)
        return self.children[path]


class FilePanel:
    # ------------------------=
    # FUNC: __init__
    # DESC: Builds one modal picker for both operations using the calling application's accessible filesystem.
    # ------------------=
    def __init__(self, parent, save=False, **options):
        catalog = options.get("catalog")
        self.isdir = catalog.isdir if catalog else os.path.isdir
        self.isfile = catalog.isfile if catalog else os.path.isfile
        self.listdir = catalog.listdir if catalog else os.listdir
        self.save = save
        self.options = options
        self.multiple = not save and bool(options.get("multiple"))
        self.result = () if self.multiple else ""
        self.history, self.position = [], -1
        self.window = win = tk.Toplevel(parent)
        win.withdraw()
        if parent.winfo_toplevel().winfo_viewable():
            win.transient(parent.winfo_toplevel())
        win.title(options.get("title") or ("Save As" if save else "Open File"))
        width = min(840, win.winfo_screenwidth()-32)
        height = min(520, win.winfo_screenheight()-80)
        win.geometry(f"{width}x{height}")
        win.configure(background=COLORS["canvas"])
        win.rowconfigure(1, weight=1)
        win.columnconfigure(1, weight=1)
        style = ttk.Style(win)
        if not getattr(win._root(), "_infinity_control_images", None):
            workspace_controls(win._root(), style)
        style.configure("Files.Treeview", background=COLORS["canvas"], fieldbackground=COLORS["canvas"],
                        foreground=COLORS["text"], rowheight=32, borderwidth=0)
        style.map("Files.Treeview", background=[("selected", COLORS["accent"])])
        self.icons = self.load_icons()
        self.folder = tk.StringVar(win)
        self.query = tk.StringVar(win)
        self.name = tk.StringVar(win, options.get("initialfile", ""))
        self.notice = tk.StringVar(win)
        self.types = dict(options.get("filetypes") or [("All files", "*")])
        self.filter = tk.StringVar(win, next(iter(self.types)))
        sidebar = ttk.Frame(win, padding=10)
        sidebar.grid(row=0, column=0, rowspan=3, sticky="nsew")
        ttk.Label(sidebar, text="Locations").pack(anchor="w", pady=(8, 12))
        for title, path, icon in (("My files", "/data", "home"), ("SDK examples", EXAMPLES, "projects"),
                                  ("File system", "/", "drive-internal")):
            if self.isdir(path):
                ttk.Button(sidebar, text=title, image=self.icons[icon], compound="left",
                           command=lambda target=path: self.navigate(target)).pack(fill="x", pady=2)
        bar = ttk.Frame(win, padding=8)
        bar.grid(row=0, column=1, sticky="ew")
        bar.columnconfigure(3, weight=1)
        self.back = ttk.Button(bar, image=self.icons["back"], command=lambda: self.travel(-1))
        self.forward = ttk.Button(bar, image=self.icons["forward"], command=lambda: self.travel(1))
        self.up = ttk.Button(bar, image=self.icons["up"], command=lambda: self.navigate(os.path.dirname(self.directory)))
        for column, button in enumerate((self.back, self.forward, self.up)):
            button.grid(row=0, column=column)
        self.location = ttk.Entry(bar, textvariable=self.folder)
        self.location.grid(row=0, column=3, sticky="ew", padx=6)
        self.location.bind("<Return>", lambda event: self.navigate(self.folder.get()))
        ttk.Label(bar, image=self.icons["search"]).grid(row=0, column=4)
        self.search = ttk.Entry(bar, width=14, textvariable=self.query)
        self.search.grid(row=0, column=5)
        body = ttk.Frame(win)
        body.grid(row=1, column=1, sticky="nsew")
        body.columnconfigure(0, weight=1)
        body.rowconfigure(0, weight=1)
        self.files = ttk.Treeview(body, columns=("kind",), style="Files.Treeview", selectmode="extended" if self.multiple else "browse")
        self.files.heading("#0", text="Name")
        self.files.heading("kind", text="Kind")
        self.files.column("#0", minwidth=100, width=240)
        self.files.column("kind", minwidth=50, width=110, stretch=False)
        self.files.grid(row=0, column=0, sticky="nsew")
        scroll = ttk.Scrollbar(body, command=self.files.yview)
        scroll.grid(row=0, column=1, sticky="ns")
        self.files.configure(yscrollcommand=scroll.set)
        self.files.bind("<<TreeviewSelect>>", self.selected)
        self.files.bind("<Double-1>", self.activate)
        self.files.bind("<Return>", self.activate)
        footer = ttk.Frame(win, padding=10)
        footer.grid(row=2, column=1, sticky="ew")
        footer.columnconfigure(1, weight=1)
        if save:
            ttk.Label(footer, text="Save as").grid(row=0, column=0, padx=4)
            entry = ttk.Entry(footer, textvariable=self.name)
            entry.grid(row=0, column=1, columnspan=3, sticky="ew", pady=4)
            entry.bind("<Return>", self.accept)
        ttk.Combobox(footer, textvariable=self.filter, state="readonly", values=list(self.types),
                     width=18).grid(row=1, column=0, columnspan=2, sticky="w")
        ttk.Button(footer, text="Cancel", command=win.destroy).grid(row=1, column=2, padx=4)
        self.ok = ttk.Button(footer, text="Save" if save else "Open", style="Accent.TButton", image=self.icons["save" if save else "folder-open"], compound="left", command=self.accept)
        self.ok.grid(row=1, column=3)
        ttk.Label(footer, textvariable=self.notice).grid(row=2, column=0, columnspan=4, sticky="w")
        start = options.get("initialdir") or ("/data" if self.isdir("/data") else os.getcwd())
        self.navigate(start if self.isdir(start) else os.getcwd())
        self.query.trace_add("write", self.refresh)
        self.filter.trace_add("write", self.refresh)
        self.name.trace_add("write", self.update_action)
        win.bind("<Escape>", lambda event: win.destroy())
        win.bind("<Control-f>", lambda event: self.search.focus_set())
        win.deiconify()
        (entry if save else self.files).focus_set()

    # ------------------------=
    # FUNC: load_icons
    # DESC: Resolves semantic artwork from the selected system icon family.
    # ------------------=
    def load_icons(self):
        from infinity_file_icons import ART
        try:
            with open("/System/icon-family", "rb") as stream:
                family = stream.read(1)[0]
        except (OSError, IndexError):
            family = 0
        return {name: tk.PhotoImage(master=self.window, data=data)
                for name, data in ART[FAMILIES[family if family < len(FAMILIES) else 0]].items()}

    # ------------------------=
    # FUNC: navigate
    # DESC: Commits a readable folder to history after listing succeeds.
    # ------------------=
    def navigate(self, path, record=True):
        path = os.path.abspath(path)
        try:
            names = self.listdir(path)
        except OSError as error:
            self.notice.set(str(error))
            if self.history:
                self.folder.set(self.directory)
            return
        self.directory, self.names = path, names
        if record and (self.position < 0 or self.history[self.position] != path):
            self.history[self.position+1:] = [path]
            self.position += 1
        self.folder.set(path)
        self.query.set("")
        self.back.state(["disabled" if self.position <= 0 else "!disabled"])
        self.forward.state(["disabled" if self.position+1 >= len(self.history) else "!disabled"])
        self.up.state(["disabled" if path == "/" else "!disabled"])
        self.notice.set("")
        self.refresh()

    # ------------------------=
    # FUNC: travel
    # DESC: Moves backward or forward without duplicating a history entry.
    # ------------------=
    def travel(self, delta):
        index = self.position + delta
        if 0 <= index < len(self.history) and self.isdir(self.history[index]):
            self.position = index
            self.navigate(self.history[index], False)

    # ------------------------=
    # FUNC: refresh
    # DESC: Filters the visible directory while keeping traversable folders available.
    # ------------------=
    def refresh(self, *args):
        self.files.delete(*self.files.get_children())
        patterns = self.types[self.filter.get()]
        if isinstance(patterns, str):
            patterns = self.window.tk.splitlist(patterns)
        rows = []
        for name in self.names:
            path = os.path.join(self.directory, name)
            folder = self.isdir(path)
            if self.query.get().casefold() in name.casefold() and (folder or any(fnmatch.fnmatchcase(name.lower(), pat.lower()) for pat in patterns)):
                rows.append((not folder, name.casefold(), name, path))
        for file, _, name, path in sorted(rows):
            self.files.insert("", "end", iid=path, text=name, image=self.icons[("projects" if name.lower().endswith(".icproj") else "documents") if file else "folder"],
                              values=("Folder" if not file else (os.path.splitext(name)[1][1:].upper() or "File"),))
        self.update_action()

    # ------------------------=
    # FUNC: selected
    # DESC: Copies a selected filename into the save field.
    # ------------------=
    def selected(self, event=None):
        paths = self.files.selection()
        if self.save and paths and self.isfile(paths[0]):
            self.name.set(os.path.basename(paths[0]))
        self.update_action()

    # ------------------------=
    # FUNC: update_action
    # DESC: Enables confirmation only with a filename or selection.
    # ------------------=
    def update_action(self, *args):
        enabled = bool(self.name.get().strip()) if self.save else bool(self.files.selection())
        self.ok.state(["!disabled" if enabled else "disabled"])

    # ------------------------=
    # FUNC: activate
    # DESC: Enters a selected folder or confirms the selected file.
    # ------------------=
    def activate(self, event=None):
        paths = self.files.selection()
        if paths and self.isdir(paths[0]):
            self.navigate(paths[0])
        elif paths:
            self.accept()
        return "break"

    # ------------------------=
    # FUNC: accept
    # DESC: Returns an existing file or a confirmed writable destination.
    # ------------------=
    def accept(self, event=None):
        paths = self.files.selection()
        if self.save:
            name = self.name.get().strip()
            if not name or name in (".", "..") or os.path.basename(name) != name:
                self.notice.set("Enter a filename.")
                return
            if not os.path.splitext(name)[1]:
                name += self.options.get("defaultextension", "")
            path = os.path.join(self.directory, name)
            if self.isdir(path):
                self.navigate(path)
                return
            if self.isfile(path) and not messagebox.askyesno("Replace file?", name, parent=self.window):
                return
            self.result = path
        elif paths and all(self.isfile(p) for p in paths):
            self.result = tuple(paths) if self.multiple else paths[0]
        elif len(paths) == 1 and self.isdir(paths[0]):
            self.navigate(paths[0])
            return
        else:
            return
        self.window.destroy()


# ------------------------=
# FUNC: show
# DESC: Runs the standard modal interaction and restores any parent modal grab.
# ------------------=
def show(dialog, save, **options):
    options = dict(dialog.options, **options)
    parent = options.pop("parent", None) or dialog.master or tk._get_temp_root()
    previous = parent.grab_current()
    try:
        panel = FilePanel(parent, save, **options)
        # Native Tk maps windows during idle layout and emits MapNotify.
        panel.window.update_idletasks()
        panel.window.grab_set()
        parent.wait_window(panel.window)
        return panel.result
    finally:
        if previous is not None and previous.winfo_exists():
            previous.grab_set()
        tk._destroy_temp_root(parent)

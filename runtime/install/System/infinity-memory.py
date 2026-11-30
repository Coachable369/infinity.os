"""Infinity Memory, the native signed-in AIKit catalog browser."""
import time
import tkinter as tk
from tkinter import ttk
from _infinity_app import memory_request
from infinity_uikit import MENU_HEIGHT, workspace_controls, workspace_menu
from infinity_uikit_artwork import COLORS

CATEGORIES = ("All memories", "Episodic", "Semantic", "Procedural")
NAVY, PANEL, WHITE, BLUE, MUTED = (COLORS[key] for key in ("canvas","panel","text","accent","muted"))

# ------------------------=
# FUNC: stamp
# DESC: Displays a stored UTC timestamp including the no-clock state.
# ------------------=
def stamp(value):
    return time.strftime("%Y-%m-%d %H:%M UTC", time.gmtime(value)) if value else "Unavailable"


# ------------------------=
# FUNC: message
# DESC: Maps native API failures to the relevant recovery action in the inspector.
# ------------------=
def message(error):
    detail = str(error)
    for code, explanation in ((-95, "Choose Keyword search for this text."),
                              (-28, "Memory is full. Remove a record and try again."),
                              (-13, "Access denied. Check your session and remove any credentials from the text."),
                              (-2, "This memory was removed. Refresh the list."),
                              (-5, "Memory storage is unavailable. Refresh to retry.")):
        if detail.endswith(f"({code})"):
            return explanation
    return detail


class Browser:
    # ------------------------=
    # FUNC: __init__
    # DESC: Creates the searchable collection and selected-record inspector in one native window.
    # ------------------=
    def __init__(self, root, scene_path="/System/app-screens.json"):
        body_px = 18
        body_font = ("Inter", -body_px)
        self.button_font = ("Inter", -max(14, body_px-3))
        root.option_add("*Font", body_font)
        style = ttk.Style(root)
        style.theme_use("clam")
        style.configure("TLabel", background=NAVY, foreground=WHITE, font=body_font)
        style.configure("TEntry", fieldbackground=PANEL, foreground=WHITE, padding=8, font=body_font, bordercolor=COLORS["border"], lightcolor=PANEL, darkcolor=PANEL, insertcolor=WHITE)
        style.configure("TCombobox", fieldbackground=PANEL, background=PANEL, foreground=WHITE, padding=6, font=body_font)
        style.configure("Library.Treeview", background=PANEL, fieldbackground=PANEL,
                        foreground=WHITE, font=body_font, rowheight=body_px+17, borderwidth=0,
                        lightcolor=PANEL, darkcolor=PANEL, bordercolor=COLORS["border"])
        style.map("Library.Treeview", background=[("selected", COLORS["accent"])],
                  foreground=[("selected", WHITE)])
        style.configure("TCombobox", arrowcolor=COLORS["muted"], bordercolor=COLORS["border"],
                        lightcolor=PANEL, darkcolor=PANEL)
        style.map("TEntry", bordercolor=[("focus", COLORS["focus"])])
        style.map("TCombobox", fieldbackground=[("readonly", PANEL)], foreground=[("readonly", WHITE)])
        root.option_add("*TCombobox*Listbox.background", PANEL)
        root.option_add("*TCombobox*Listbox.foreground", WHITE)
        self.control_images = workspace_controls(root,style)
        self.root = root
        root.title("Infinity Memory")
        width = min(1520, root.winfo_screenwidth() - 48, root.maxsize()[0])
        height = min(960, root.winfo_screenheight() - 124, root.maxsize()[1])
        root.geometry(f"{width}x{height}+{max(0,(root.winfo_screenwidth()-width)//2)}+{max(72,(root.winfo_screenheight()-height)//2)}")
        root.minsize(min(720,width), min(550,height))
        root.configure(bg=NAVY)
        self.record = self.page = self.total = 0
        self.pending = None
        self.confirmation = None
        self.original = ""
        self.original_category = "Semantic"
        self.ids = []
        self.recent_queries = []
        self.query = tk.StringVar()
        self.filter = tk.StringVar(value=CATEGORIES[0])
        self.mode = tk.StringVar(value="Semantic")
        self.category = tk.StringVar(value="Semantic")
        self.status = tk.StringVar(value="Loading memories...")
        self.heading = tk.StringVar(value="Memory details")
        self.metadata = [tk.StringVar(value="Not available") for _ in range(4)]
        self.page_label = tk.StringVar()
        self.empty_hint = tk.StringVar()
        menu_bar = tk.Frame(root, bg=PANEL, height=round(MENU_HEIGHT*body_px/16))
        menu_bar.pack_propagate(False)
        menu_bar.pack(fill="x", pady=(0, 6))
        style.layout("Library.TMenubutton", [("Menubutton.padding", {"sticky": "nswe", "children":
            [("Menubutton.label", {"sticky": "w"})]})])
        style.configure("Library.TMenubutton", font=body_font, background=PANEL, foreground=WHITE,
                        padding=(14, 6), relief="flat")
        style.map("Library.TMenubutton", background=[("active", COLORS["accent"]), ("focus", COLORS["accent"])])
        self.menus = {}
        self.scene_widgets = {"menu": menu_bar}
        for title, entries in (
            ("File", (("New memory", self.new, "Ctrl+N"), ("Save memory", self.save, "Ctrl+S"), ("Close", self.close, ""))),
            ("Edit", (("Undo typing", lambda: self.history(False), ""), ("Redo typing", lambda: self.history(True), ""),
                      ("Copy fact", self.copy_fact, ""), ("Duplicate as draft", self.duplicate, ""), ("Cut", lambda: self.edit_event("Cut"), ""), ("Copy", lambda: self.edit_event("Copy"), ""),
                      ("Paste", lambda: self.edit_event("Paste"), ""), ("Delete selected memory...", self.remove, ""))),
            ("View", (("Find memories", lambda: self.search.focus_force(), "Ctrl+F"),
                      ("Clear search", lambda: self.query.set(""), ""), ("Refresh library", self.refresh, "")))):
            button = ttk.Menubutton(menu_bar, text=title, width=0, style="Library.TMenubutton", takefocus=True)
            menu = tk.Menu(button, tearoff=False, bg=PANEL, fg=WHITE, activebackground=COLORS["accent"],
                           activeforeground=WHITE, font=body_font)
            self.menus[title] = menu
            for label, action, shortcut in entries:
                menu.add_command(label=label, command=action, accelerator=shortcut)
            self.scene_widgets["menu." + title.lower()] = button
            workspace_menu(button,menu)
            button.pack(side="left",fill="y")
        self.recent_menu = tk.Menu(self.menus["View"], tearoff=False, bg=PANEL, fg=WHITE, activebackground=COLORS["accent"])
        self.menus["View"].add_cascade(label="Recent searches", menu=self.recent_menu, state="disabled")
        self.fact_id = 0
        self.fact_job = None
        self.fact_last = ""
        self.fact = tk.StringVar()
        self.fact_state = tk.StringVar(value="Autosave on")
        capture = tk.Frame(root, bg=PANEL, padx=12, pady=8, highlightthickness=1, highlightbackground=COLORS["border"], highlightcolor=COLORS["border"])
        capture.pack(fill="x", padx=18, pady=4)
        fact_label = tk.Label(capture, text="Add a fact", width=10, anchor="w", bg=PANEL, fg=WHITE, font=("Inter",-body_px,"bold"))
        fact_label.pack(side="left", padx=(0,4))
        field = ttk.Entry(capture, textvariable=self.fact, font=body_font)
        field.pack(side="left", expand=True, fill="x")
        field.bind("<ButtonPress-1>", lambda event: field.focus_force(), add="+")
        field.bind("<Return>", lambda event: self.finish_fact())
        field.bind("<FocusOut>", lambda event: self.finish_fact())
        fact_state = tk.Label(capture, textvariable=self.fact_state, bg=PANEL, fg=COLORS["success"], width=12)
        fact_state.pack(side="right")
        self.fact.trace_add("write", self.fact_changed)
        controls = tk.Frame(root, bg=NAVY, padx=13)
        controls.pack(before=capture, fill="x", padx=18, pady=6)
        search_label = tk.Label(controls, text="Search", width=10, anchor="w", bg=NAVY, fg=WHITE,
                 font=("Inter",-body_px,"bold"))
        search_label.pack(side="left", padx=(0, 4))
        self.search = ttk.Entry(controls, textvariable=self.query, font=body_font)
        self.search.bind("<ButtonPress-1>", lambda event: self.search.focus_force(), add="+")
        self.search.bind("<Return>", lambda event: self.remember_search())
        self.search.bind("<FocusOut>", lambda event: self.remember_search())
        self.search.pack(side="left", expand=True, fill="x")
        for var, options in ((self.mode, ("Semantic", "Keyword")), (self.filter, CATEGORIES)):
            box = ttk.Combobox(controls, textvariable=var, values=options, width=11, state="readonly", font=body_font)
            box.pack(side="left", padx=(6, 0))
            box.bind("<<ComboboxSelected>>", self.changed)
            self.scene_widgets["search.mode" if var is self.mode else "search.filter"] = box
        self.list_title = tk.StringVar(value="Memories")
        self.query.trace_add("write", self.changed)
        body = tk.Frame(root, bg=NAVY)
        body.pack(expand=True, fill="both", padx=18, pady=10)
        left, right = (tk.Frame(body, bg=PANEL, highlightthickness=1, highlightbackground=COLORS["border"], highlightcolor=COLORS["border"]) for _ in range(2))
        left.pack(side="left", fill="both", expand=True)
        right.pack(side="right", fill="both", expand=True)
        list_heading = tk.Label(left,textvariable=self.list_title,anchor="w",bg=PANEL,fg=WHITE,font=("Inter",-body_px-2,"bold"))
        list_heading.pack(anchor="w", padx=14, pady=(10,8))
        list_area = tk.Frame(left, bg=PANEL)
        list_area.pack(expand=True, fill="both", padx=8, pady=6)
        self.listbox = ttk.Treeview(list_area, show="tree", selectmode="browse", height=4, style="Library.Treeview")
        self.listbox.column("#0", width=160, minwidth=80, stretch=True)
        self.listbox.pack(fill="both", expand=True)
        self.empty = tk.Label(list_area, textvariable=self.empty_hint, bg=PANEL, fg=MUTED,
                              font=("Inter", -body_px), justify="left", wraplength=180)
        self.listbox.bind("<<TreeviewSelect>>", self.select)
        nav = tk.Frame(left, bg=PANEL)
        nav.pack(fill="x", padx=8, pady=8)
        self.prev = self.button(nav, "Previous", lambda: self.move(-1))
        self.next = self.button(nav, "Next", lambda: self.move(1))
        self.prev.pack(side="left")
        self.next.pack(side="right")
        tk.Label(nav, textvariable=self.page_label, bg=PANEL, fg=MUTED,
                 font=("Inter",-13)).pack(expand=True)
        detail_heading = tk.Label(right, textvariable=self.heading, anchor="w", bg=PANEL, fg=WHITE, font=("Inter", -body_px-5, "bold"))
        detail_heading.pack(anchor="w", padx=14, pady=(12, 6))
        fact_heading = tk.Label(right, text="Fact", anchor="w", bg=PANEL, fg=MUTED, font=("Inter",-14,"bold"))
        fact_heading.pack(anchor="w", padx=14, pady=(0,4))
        self.editor = tk.Text(right, undo=True, maxundo=80, height=3, wrap="word", bg=NAVY, fg=WHITE, insertbackground=WHITE,
                              font=body_font, padx=12, pady=10, relief="flat", bd=0, highlightthickness=1,
                              highlightbackground=COLORS["border"], highlightcolor=COLORS["focus"])
        self.editor.bind("<ButtonPress-1>", lambda event: self.editor.focus_force(), add="+")

        row = tk.Frame(right, bg=PANEL)
        row.pack(fill="x", padx=14, pady=8)
        tk.Label(row, text="Category", bg=PANEL, fg=MUTED).pack(side="left")
        ttk.Combobox(row, values=CATEGORIES[1:], textvariable=self.category, state="readonly", width=14).pack(side="left", padx=8)
        meta = tk.Frame(right, bg=PANEL)
        meta.pack(fill="x", padx=14, pady=(2,5))
        for i,label in enumerate(("Source", "Record", "Created", "Updated")):
            col = i % 2
            meta.columnconfigure(col, weight=1, uniform="metadata")
            cell = tk.Frame(meta, bg=PANEL)
            cell.grid(row=i//2, column=col, sticky="ew", pady=2)
            tk.Label(cell, text=label, width=7, anchor="w", font=("Inter",-13),
                     fg=MUTED, bg=PANEL).pack(side="left")
            tk.Label(cell, textvariable=self.metadata[i], anchor="w", font=("Inter",-14),
                     fg=WHITE, bg=PANEL).pack(side="left", fill="x", expand=True)
        buttons = tk.Frame(right, bg=PANEL)
        self.delete = self.button(buttons, "Delete", self.remove)
        self.delete.configure(state="disabled")
        self.delete.pack(side="left")
        copy_button = self.button(buttons, "Copy fact", self.copy_fact)
        copy_button.pack(side="left", padx=6)
        self.commit = self.button(buttons, "Save", self.save, True)
        self.commit.pack(side="right")
        # Reserve the actions and metadata before allocating the flexible editor.
        buttons.pack(side="bottom", fill="x", padx=14, pady=(4, 9))
        self.editor.pack(fill="both", expand=True, padx=14, before=row)
        root.bind("<Escape>", lambda event: self.cancel_confirmation())
        status_bar = tk.Label(root, textvariable=self.status, bg=PANEL, fg=MUTED, anchor="w", padx=18, pady=5, font=("Inter",-14))
        status_bar.pack(fill="x")
        from infinity_app_design import apply
        apply(root, "memory", menu=menu_bar, content=body)
        self.scene_widgets.update({"capture": capture, "capture.label": fact_label,
            "capture.field": field, "capture.state": fact_state, "search": controls,
            "search.label": search_label, "search.field": self.search,
            "library": body, "status": status_bar,
            "library.collection": left, "library.inspector": right,
            "collection.heading": list_heading, "collection.records": list_area,
            "collection.navigation": nav, "navigation.previous": self.prev, "navigation.next": self.next,
            "inspector.heading": detail_heading, "inspector.fact-label": fact_heading, "inspector.editor": self.editor,
            "inspector.category": row, "inspector.metadata": meta, "inspector.actions": buttons,
            "actions.delete": self.delete, "actions.copy": copy_button, "actions.save": self.commit})
        self.scene = None
        self.scene_error = None
        self.apply_scene(scene_path)
        root.protocol("WM_DELETE_WINDOW", self.close)
        root.bind("<Control-n>", lambda event: self.new())
        root.bind("<Control-s>", lambda event: self.save())
        root.bind("<Control-f>", lambda event: self.search.focus_force())
        root.after_idle(self.open_catalog)
        root.after_idle(field.focus_force)

    # ------------------------=
    # FUNC: apply_scene
    # DESC: Applies validated Studio geometry to live controls while preserving memory actions and data.
    # ------------------=
    def apply_scene(self, path):
        from infinity_app_scene import load, ScreenBindings
        bindings = {"menu": (None, "panel"), "capture": (None, "panel"),
                    "search": (None, "panel"), "library": (None, "panel"),
                    "status": (None, "label")}
        for key in ("file", "edit", "view"):
            bindings["menu." + key] = ("menu", "button")
        for key, kind in (("label", "label"), ("field", "field"), ("state", "label")):
            bindings["capture." + key] = ("capture", kind)
        for key, kind in (("label", "label"), ("field", "field"), ("mode", "field"), ("filter", "field")):
            bindings["search." + key] = ("search", kind)
        for parent, children in (
            ("library", (("library.collection", "panel"), ("library.inspector", "panel"))),
            ("library.collection", (("collection.heading", "label"), ("collection.records", "panel"), ("collection.navigation", "panel"))),
            ("collection.navigation", (("navigation.previous", "button"), ("navigation.next", "button"))),
            ("library.inspector", (("inspector.heading", "label"), ("inspector.fact-label", "label"), ("inspector.editor", "field"), ("inspector.category", "panel"), ("inspector.metadata", "panel"), ("inspector.actions", "panel"))),
            ("inspector.actions", (("actions.delete", "button"), ("actions.copy", "button"), ("actions.save", "button"))),
        ):
            for key, kind in children:
                bindings[key] = (parent, kind)
        try:
            records = load("memory", "workspace", bindings, path)
            replacement = ScreenBindings(self.root, records, self.scene_widgets)
        except FileNotFoundError:
            return False
        except (OSError, ValueError) as error:
            self.scene_error = str(error)
            return False
        if self.scene is not None:
            self.scene.close()
        self.scene = replacement
        self.scene_error = None
        return True

    # ------------------------=
    # FUNC: remember_search
    # DESC: Keeps the last six distinct queries in this window for one-click recall.
    # ------------------=
    def remember_search(self):
        query = self.query.get().strip()
        if not query:
            return
        self.recent_queries = [query] + [q for q in self.recent_queries if q != query][:5]
        self.recent_menu.delete(0, "end")
        for value in self.recent_queries:
            self.recent_menu.add_command(label=value[:48], command=lambda q=value: self.query.set(q))
        self.menus["View"].entryconfigure("Recent searches", state="normal")

    # ------------------------=
    # FUNC: copy_fact
    # DESC: Copies the complete visible draft without requiring a text selection.
    # ------------------=
    def copy_fact(self):
        text = self.editor.get("1.0", "end-1c")
        if text:
            self.root.clipboard_clear()
            self.root.clipboard_append(text)
            self.status.set("Fact copied to clipboard")

    # ------------------------=
    # FUNC: duplicate
    # DESC: Starts an independent draft with the selected content and category.
    # ------------------=
    def duplicate(self):
        if not self.record or self.confirmation is not None:
            return
        text, category = self.editor.get("1.0", "end-1c"), self.category.get()
        # Switching to a copy must not silently discard edits to the original.
        self.discard(lambda: self.start_copy(text, category))

    # ------------------------=
    # FUNC: start_copy
    # DESC: Opens the confirmed copy with its own typing history.
    # ------------------=
    def start_copy(self, text, category):
        self.reset()
        self.editor.insert("1.0", text)
        self.editor.edit_reset()
        self.category.set(category)
        self.heading.set("Copy of memory")
        self.status.set("Edit this copy and save it as a new memory.")

    # ------------------------=
    # FUNC: history
    # DESC: Restores or reapplies edits within the current record only.
    # ------------------=
    def history(self, redo):
        try:
            (self.editor.edit_redo if redo else self.editor.edit_undo)()
        except tk.TclError:
            self.status.set("Nothing to redo" if redo else "Nothing to undo")

    # ------------------------=
    # FUNC: edit_event
    # DESC: Routes clipboard actions to the active editable field.
    # ------------------=
    def edit_event(self, operation):
        field = self.root.focus_get()
        if isinstance(field, (ttk.Entry, tk.Text)) and not isinstance(field, ttk.Combobox):
            field.event_generate(f"<<{operation}>>")

    # ------------------------=
    # FUNC: open_catalog
    # DESC: Displays the first actual record on launch while preserving the quick entry field for typing.
    # ------------------=
    def open_catalog(self):
        self.refresh()
        if self.ids:
            self.listbox.selection_set(str(self.ids[0]))
            self.show(self.ids[0])

    # ------------------------=
    # FUNC: fact_changed
    # DESC: Coalesces typing into one owner-scoped fact and leaves failed drafts editable.
    # ------------------=
    def fact_changed(self, *args):
        if self.fact_job is not None:
            self.root.after_cancel(self.fact_job)
            self.fact_job = None
        if self.fact.get().strip():
            self.fact_state.set("Saving...")
            self.fact_job = self.root.after(1000, self.store_fact)
        else:
            self.fact_id, self.fact_last = 0, ""

    # ------------------------=
    # FUNC: store_fact
    # DESC: Updates only a row created by this draft; a preexisting duplicate remains independently owned by its original record.
    # ------------------=
    def store_fact(self):
        self.fact_job = None
        value = self.fact.get().strip()
        if not value or value == self.fact_last:
            if value:
                self.fact_state.set("Autosaved")
            return True
        if len(value.encode()) > 512:
            self.fact_state.set("Too long")
            self.status.set("Facts can contain up to 512 UTF-8 bytes.")
            return False
        try:
            if self.fact_id:
                memory_request(5, self.fact_id, 2, value)
            else:
                identity, created = map(int, memory_request(7, 0, 2, value).split())
                self.fact_id = identity if created else 0
        except OSError as error:
            self.fact_state.set("Unsaved")
            self.status.set(message(error))
            return False
        self.fact_last = value
        self.fact_state.set("Autosaved")
        self.refresh()
        return True

    # ------------------------=
    # FUNC: finish_fact
    # DESC: Flushes the draft on Enter, focus transfer or close and starts a fresh capture after commit.
    # ------------------=
    def finish_fact(self):
        if self.fact_job is not None:
            self.root.after_cancel(self.fact_job)
            self.fact_job = None
        if not self.store_fact():
            return False
        self.fact.set("")
        return True

    # ------------------------=
    # FUNC: button
    # DESC: Uses shared stretchable UIKit button states and native press, focus and disabled behavior.
    # ------------------=
    def button(self, parent, label, action, primary=False):
        return ttk.Button(parent, text=label, command=action,
                          style="Accent.TButton" if primary else "TButton")

    # ------------------------=
    # FUNC: changed
    # DESC: Coalesces search input before querying the authorized index.
    # ------------------=
    def changed(self, *args):
        if self.pending is not None:
            self.root.after_cancel(self.pending)
        self.page = 0
        self.pending = self.root.after(320, self.refresh)

    # ------------------------=
    # FUNC: refresh
    # DESC: Loads at most six summaries and refreshes the authoritative counts.
    # ------------------=
    def refresh(self):
        self.pending = None
        try:
            raw = memory_request(2 if self.mode.get() == "Semantic" else 1, self.page,
                                 CATEGORIES.index(self.filter.get()), self.query.get()).decode()
            rows = raw.splitlines()
            _, count, total, embedded, size = rows.pop().split("\t")
            self.total = int(count)
            self.list_title.set(f"Library   |   {count}")
            self.page_label.set(f"{self.page+1} / {(self.total+5)//6}" if self.total>6 else "")
            if self.page and self.page * 6 >= self.total:
                self.page = max(0, (self.total - 1) // 6)
                return self.refresh()
            records = [row.split("\t", 2) for row in rows]
            ids = [int(row[0]) for row in records]
            titles = tuple(row[2] for row in records)
            if records != getattr(self, "rows", None):
                self.ids, self.rows = ids, records
                self.listbox.delete(*self.listbox.get_children())
                for identity, title in zip(ids, titles):
                    self.listbox.insert("", "end", iid=str(identity), text=title)
                if self.record in ids:
                    self.listbox.selection_set(str(self.record))
            if ids:
                self.empty.place_forget()
            else:
                self.empty_hint.set("No matches. Try a different search or filter." if int(total)
                                    else "Your library is empty. Add your first fact above.")
                self.empty.place(x=12,y=12)
            self.prev.configure(state="normal" if self.page else "disabled")
            self.next.configure(state="normal" if (self.page + 1) * 6 < self.total else "disabled")
            prefix = {0: "No matching memories", 1: "1 match"}.get(self.total, f"{count} matches")
            summary = f"{prefix}    |    {total} stored    |    {embedded} embedded    |    {size} bytes"
            if self.confirmation is None and self.status.get() != summary:
                self.status.set(summary)
        except (OSError, ValueError) as error:
            self.ids.clear()
            self.rows = None
            self.listbox.delete(*self.listbox.get_children())
            self.status.set(message(error))

    # ------------------------=
    # FUNC: move
    # DESC: Navigates within the current filtered result set.
    # ------------------=
    def move(self, delta):
        self.page += delta
        self.refresh()

    # ------------------------=
    # FUNC: discard
    # DESC: Protects unsaved content and category edits during navigation or close.
    # ------------------=
    def discard(self, action):
        if self.confirmation is not None:
            return
        if self.editor.get("1.0", "end-1c") == self.original and self.category.get() == self.original_category:
            action()
        else:
            self.confirm("Discard unsaved changes?", "Discard", action)

    # ------------------------=
    # FUNC: confirm
    # DESC: Offers explicit choices on the same native surface while retaining the original record identity.
    # ------------------=
    def confirm(self, prompt, label, action):
        self.confirmation = action
        self.status.set(prompt)
        self.delete.configure(text="Cancel", state="normal", command=self.cancel_confirmation)
        self.commit.configure(text=label, command=self.accept_confirmation)
        self.delete.focus_force()

    # ------------------------=
    # FUNC: cancel_confirmation
    # DESC: Returns to ordinary editing without modifying durable memory or the current draft.
    # ------------------=
    def cancel_confirmation(self):
        if self.confirmation is None:
            return
        self.confirmation = None
        self.delete.configure(text="Delete", command=self.remove, state="normal" if self.record else "disabled")
        self.commit.configure(text="Save", command=self.save)
        self.refresh()

    # ------------------------=
    # FUNC: accept_confirmation
    # DESC: Performs the captured operation once after an explicit confirmation.
    # ------------------=
    def accept_confirmation(self):
        action = self.confirmation
        if action is not None:
            self.cancel_confirmation()
            action()

    # ------------------------=
    # FUNC: show
    # DESC: Displays one complete authorized record and its original metadata.
    # ------------------=
    def show(self, identity):
        try:
            header, model, source, content = memory_request(3, identity, 0, "").decode().split("\0")
            _, category, created, updated, dimensions = map(int, header.split("\t"))
        except (OSError, ValueError) as error:
            self.status.set(message(error))
            return
        self.record = identity
        self.original = content
        self.original_category = CATEGORIES[category]
        self.category.set(self.original_category)
        self.editor.delete("1.0", "end")
        self.editor.insert("1.0", content)
        self.editor.edit_reset()
        self.heading.set(f"{self.original_category} memory")
        for field, value in zip(self.metadata,(source, f"#{identity}  |  {model or 'Keyword'}" +
                                                  (f" / {dimensions}d" if dimensions else ""),
                                                  stamp(created), stamp(updated))):
            field.set(value)
        self.delete.configure(state="normal")

    # ------------------------=
    # FUNC: select
    # DESC: Resolves the selected stable ID instead of inferring identity from a row position.
    # ------------------=
    def select(self, event):
        selection = self.listbox.selection()
        if selection:
            identity = int(selection[0])
            if identity == self.record or identity not in self.ids:
                return
            self.discard(lambda: self.show(identity))

    # ------------------------=
    # FUNC: new
    # DESC: Starts a blank record after protecting unsaved changes.
    # ------------------=
    def new(self):
        self.discard(self.reset)

    # ------------------------=
    # FUNC: reset
    # DESC: Clears selection and previous record metadata after deletion or new-record selection.
    # ------------------=
    def reset(self):
        self.record = 0
        self.original = ""
        self.original_category = "Semantic"
        self.category.set("Semantic")
        self.editor.delete("1.0", "end")
        self.listbox.selection_remove(*self.listbox.selection())
        self.editor.focus_force()
        self.editor.edit_reset()
        self.heading.set("New memory")
        for field in self.metadata:
            field.set("Not available")
        self.delete.configure(state="disabled")

    # ------------------------=
    # FUNC: save
    # DESC: Updates the current stable record or creates one and displays its durable receipt.
    # ------------------=
    def save(self):
        if self.confirmation is not None:
            return
        text = self.editor.get("1.0", "end-1c").strip()
        if not 0 < len(text.encode()) <= 512:
            self.status.set("Enter between 1 and 512 UTF-8 bytes.")
            return
        try:
            identity = int(memory_request(5 if self.record else 4, self.record, CATEGORIES.index(self.category.get()), text))
        except OSError as error:
            self.status.set(message(error))
            return
        self.show(identity)
        self.refresh()

    # ------------------------=
    # FUNC: remove
    # DESC: Confirms permanent removal and refreshes the catalog only on success.
    # ------------------=
    def remove(self):
        if self.record:
            identity = self.record
            self.confirm(f"Permanently delete memory {identity}?", "Delete memory", lambda: self.erase(identity))

    # ------------------------=
    # FUNC: erase
    # DESC: Deletes the confirmed stable ID and resets the inspector only after durable success.
    # ------------------=
    def erase(self, identity):
        try:
            memory_request(6, identity, 0, "")
        except OSError as error:
            self.status.set(message(error))
            return
        self.reset()
        self.refresh()

    # ------------------------=
    # FUNC: close
    # DESC: Releases the native window only after resolving outstanding edits.
    # ------------------=
    def close(self):
        if not self.finish_fact():
            return
        self.cancel_confirmation()
        self.discard(self.root.destroy)


if __name__ == "__main__":
    window = tk.Tk()
    Browser(window)
    window.mainloop()

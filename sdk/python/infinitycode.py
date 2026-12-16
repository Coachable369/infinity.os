"""InfinityCode: native Python source workspace and real-widget UI designer."""
import copy
import io
import keyword
import math
import os
import sys
import tkinter as tk
from tkinter import ttk, messagebox
from infinitycode_canvas_art import BACKGROUNDS
from infinitycode_form_header import form_header, form_background
from infinitycode_model import application_form, background_data, DEFAULT_MENUS, counter_widget, form_size, Project, KINDS, WIDTH, HEIGHT, make_widget, export_source, configure_theme, configure_workspace_bounds

from infinitycode_toolbox import Toolbox, PANEL
from infinity_uikit_artwork import COLORS
from infinity_uikit import MENU_HEIGHT, TOOLBAR_HEIGHT, workspace_tabs, workspace_controls, workspace_header


class Studio:
    # ------------------------=
    # FUNC: __init__
    # DESC: Builds the first native Python workspace with shared designer/export geometry and persistent project controls.
    # ------------------=
    def __init__(self, root, scene_path="/System/app-screens.json"):
        self.root, self.project = root, Project()
        self.project.data=application_form()
        self.selected, self.drag = None, None
        self.widgets, self.generated = {}, ""
        self.zoom = 1.0
        self.base_scale = 2 if root.winfo_screenwidth()>=2560 and root.winfo_screenheight()>=1440 else 1
        self.scale = self.base_scale
        root.title("InfinityCode")
        configure_workspace_bounds(root)
        root.configure(background=COLORS["canvas"])
        style = configure_theme(root)
        self.style = style
        self.tab_images = workspace_tabs(root, style, self.scale)
        style.configure("TNotebook", background=COLORS["canvas"], borderwidth=0)
        style.configure("TNotebook.Tab", padding=(14, 8), font=("Inter",-15,"bold"))
        style.map("TNotebook.Tab", background=[("selected", "#1A2E63")], foreground=[("selected", COLORS["text"])])
        style.configure("TFrame", background=COLORS["panel"])
        style.configure("TLabel", background=COLORS["panel"], foreground=COLORS["text"], font=("Inter",-15))
        style.configure("Heading.TLabel", font=("Inter",-19,"bold"), foreground=COLORS["text"])
        style.configure("TEntry", fieldbackground=COLORS["canvas"], foreground=COLORS["text"], padding=4)
        style.configure("TButton", padding=(8,5), font=("Inter",-14))
        style.configure("Accent.TButton", background=COLORS["accent"], foreground="white")
        style.layout("Workspace.TMenubutton", [("Menubutton.padding", {"sticky":"nswe", "children":
            [("Menubutton.label", {"sticky":"w"})]})])
        style.configure("Workspace.TMenubutton", background=COLORS["panel"], foreground=COLORS["text"],
                        padding=(12,6), font=("Inter",-15), relief="flat")
        style.map("Workspace.TMenubutton", background=[("active",COLORS["accent"]),("focus",COLORS["accent"])])
        self.scene_path = scene_path
        self.scene = None
        self.scene_id = None
        menus = (
            ("File", (("New Project...", self.new_project), ("New widget", self.new_widget), ("Form appearance...", self.form_appearance),
                      ("Open Project...", self.open_project), ("Save", self.save), ("Save As...", self.save_as),
                      ("Export Python", self.export), ("Exit", self.close))),
            ("Edit", (("Undo", lambda:self.edit_command("Undo")), ("Redo", lambda:self.edit_command("Redo")),
                      ("Cut", lambda: self.edit_command("Cut")), ("Copy", lambda: self.edit_command("Copy")),
                      ("Paste", lambda: self.edit_command("Paste")), ("Delete control", self.delete),
                      ("View code behind", self.code_behind))),
            ("View", (("Zoom in   Cmd +", lambda:self.set_zoom(self.zoom+0.1)),
                      ("Zoom out   Cmd -", lambda:self.set_zoom(self.zoom-0.1)),
                      ("Actual size   Cmd 0", lambda:self.set_zoom(1.0)))),
            ("Build", (("Check Python", self.check_python), ("Generate Python", self.generate))),
            ("Help", (("Designer help", self.help),)))
        commands = [(title, [(label, lambda fn=fn: self.perform(fn)) for label, fn in items])
                    for title, items in menus]
        self.header = workspace_header(root, commands, "Find", self.search_workspace, dividers=True)
        self.menu_bar = self.header["menu"]
        self.control_copy = None
        self.toolbar = self.header["search"]
        self.controls = dict(self.header)
        footer = ttk.Frame(root, padding=(12,5))
        footer.pack(side="bottom",fill="x")
        workspace = ttk.Frame(root, padding=8)
        workspace.pack(fill="both", expand=True)
        left = ttk.Frame(workspace, padding=3, width=308)
        self.toolbox = left
        left.pack_propagate(False)
        left.pack(side="left", fill="y")
        toolbox_view = tk.Canvas(left,background=COLORS["panel"],highlightthickness=0)
        toolbox_scroll = ttk.Scrollbar(left,orient="vertical",command=toolbox_view.yview)
        toolbox_scroll.pack(side="right",fill="y")
        toolbox_view.configure(yscrollcommand=toolbox_scroll.set)
        toolbox_view.pack(fill="both",expand=True)
        left = tk.Frame(toolbox_view, background=PANEL)
        toolbox_item = toolbox_view.create_window(0,0,window=left,anchor="nw")
        left.bind("<Configure>",lambda event:toolbox_view.configure(scrollregion=toolbox_view.bbox("all")))
        toolbox_view.bind("<Configure>",lambda event:toolbox_view.itemconfigure(toolbox_item,width=event.width))
        self.toolbox_filter = tk.StringVar()
        layers_title_widget = ttk.Label(left, text="Layers",style="Heading.TLabel")
        layers_title_widget.pack(anchor="w", pady=(15,5))
        self.layers = tk.Listbox(left, width=18, height=4, background=COLORS["canvas"], foreground="white",
                                 selectbackground=COLORS["accent"], exportselection=False, borderwidth=0)
        self.layers.pack(fill="both", expand=True)
        self.layers.bind("<<ListboxSelect>>", self.layer_selected)
        delete_widget = ttk.Button(left, text="Delete selected", command=lambda: self.perform(self.delete))
        delete_widget.pack(fill="x", pady=8)
        right = ttk.Frame(workspace, padding=12, width=342)
        self.inspector = right
        right.pack_propagate(False)
        right.pack(side="right", fill="y")
        inspector_view = tk.Canvas(right,background=COLORS["panel"],highlightthickness=0)
        inspector_scroll = ttk.Scrollbar(right,orient="vertical",command=inspector_view.yview)
        inspector_scroll.pack(side="right",fill="y")
        inspector_view.configure(yscrollcommand=inspector_scroll.set)
        inspector_view.pack(fill="both",expand=True)
        right=ttk.Frame(inspector_view)
        inspector_item=inspector_view.create_window(0,0,window=right,anchor="nw")
        right.bind("<Configure>",lambda event:inspector_view.configure(scrollregion=inspector_view.bbox("all")))
        inspector_view.bind("<Configure>",lambda event:inspector_view.itemconfigure(inspector_item,width=event.width))
        from infinitycode_inspector import Inspector
        self.property_editor = Inspector(self, inspector_view, inspector_item, right)
        self.properties_scene = self.property_editor.scene
        self.tools = Toolbox(self, left, toolbox_view, toolbox_item, layers_title_widget, self.layers, delete_widget)
        self.palette_scene = self.tools.scene
        self.palette_items = tuple(self.tools.tiles.items())
        self.tabs = ttk.Notebook(workspace, style="Workspace.TNotebook")
        self.tabs.pack(fill="both", expand=True, padx=10)
        designer = ttk.Frame(self.tabs, padding=10)
        self.tabs.add(designer, text="Form Designer")
        self.form_label = tk.StringVar(root, "Application form   640 x 420")
        form_caption = ttk.Label(designer, textvariable=self.form_label)
        form_caption.pack(anchor="w", pady=8)
        form_caption.bind("<Double-Button-1>",lambda event:self.form_appearance())
        viewport = tk.Canvas(designer,background=COLORS["canvas"],highlightthickness=0,
                             scrollregion=(0,0,WIDTH+24,HEIGHT+24))
        x_scroll = ttk.Scrollbar(designer,orient="horizontal",command=viewport.xview)
        y_scroll = ttk.Scrollbar(designer,orient="vertical",command=viewport.yview)
        x_scroll.pack(side="bottom",fill="x")
        y_scroll.pack(side="right",fill="y")
        viewport.pack(fill="both",expand=True)
        viewport.configure(xscrollcommand=x_scroll.set,yscrollcommand=y_scroll.set)
        self.canvas = tk.Frame(viewport, width=WIDTH, height=HEIGHT, background=COLORS["panel"],
                               highlightthickness=1,highlightbackground=COLORS["border"])
        self.viewport = viewport
        self.decoration_state = None
        self.header_host=tk.Frame(viewport,bg=COLORS["panel"])
        self.header_item=viewport.create_window(0,0,anchor="nw",window=self.header_host)
        self.header_state=None
        self.background_key=None
        self.backdrop=None
        self.canvas.bind("<Button-1>",lambda event:self.select(None))
        self.canvas.bind("<Button-3>",lambda event:self.form_appearance())
        self.surface = viewport.create_window(12,12,anchor="nw",window=self.canvas,width=WIDTH,height=HEIGHT)
        self.canvas.pack_propagate(False)
        self.form_drag = None
        self.form_grips = []
        for axis in ("e","s","se"):
            handle = tk.Frame(viewport, background=COLORS["focus"], width=10, height=10)
            marker = viewport.create_window(0,0,window=handle)
            self.form_grips.append((axis, marker))
            handle.bind("<ButtonPress-1>", lambda event,a=axis:self.begin_form_resize(event,a))
            handle.bind("<B1-Motion>", self.size_form)
            handle.bind("<ButtonRelease-1>", self.finish_form_resize)
        viewport.bind("<Configure>", lambda event:self.layout_form())
        self.object_grips = {}
        self.selection_edges = []
        self.grip_target = None
        source_frame = ttk.Frame(self.tabs)
        self.tabs.add(source_frame, text="Code")
        self.source = tk.Text(source_frame, undo=True, background=COLORS["canvas"], foreground=COLORS["text"],
                              insertbackground=COLORS["focus"], font=("IBM Plex Mono",-16), wrap="none", borderwidth=0)
        vertical = ttk.Scrollbar(source_frame, orient="vertical", command=self.source.yview)
        horizontal = ttk.Scrollbar(source_frame, orient="horizontal", command=self.source.xview)
        vertical.pack(side="right", fill="y")
        horizontal.pack(side="bottom", fill="x")
        self.source.pack(fill="both", expand=True)
        self.source.configure(yscrollcommand=vertical.set, xscrollcommand=horizontal.set)
        methods_frame = ttk.Frame(self.tabs)
        self.tabs.add(methods_frame, text="Event Methods")
        methods_hint = ttk.Label(methods_frame, text="Define methods here; enter a method name in the control's Handler property.\n"
                  "Methods take no arguments and access native widgets through controls['id'].")
        methods_hint.pack(anchor="w", padx=10, pady=10)
        self.methods = tk.Text(methods_frame, undo=True, background=COLORS["canvas"], foreground=COLORS["text"],
                               insertbackground=COLORS["focus"], font=("IBM Plex Mono",-16), wrap="none", borderwidth=0)
        methods_scroll = ttk.Scrollbar(methods_frame, orient="vertical", command=self.methods.yview)
        methods_scroll.pack(side="right", fill="y")
        self.methods.pack(fill="both", expand=True)
        self.methods.configure(yscrollcommand=methods_scroll.set)
        from infinity_app_design import apply, load
        self.app_design = load("code")
        apply(root, "code", menu=self.menu_bar, content=workspace, inspector=self.inspector)
        self.syntax_jobs = {}
        for editor in (self.source,self.methods):
            for role,color in (("keyword","#91BDFF"),("string","#9CE1C0"),("comment","#8A9BB4"),("number","#EBC293")):
                editor.tag_configure(role,foreground=color)
            editor.bind("<<Modified>>",lambda event,e=editor:self.schedule_syntax(e))
            editor.edit_modified(False)
            editor.tag_configure("diagnostic", background="#602D42", foreground=COLORS["text"])
            editor.bind("<Control-Return>",lambda event:self.check_python())
        path_label = ttk.Label(footer, text="Project")
        path_label.pack(side="left", padx=(0,6))
        self.path = ttk.Entry(footer, width=38)
        self.path.insert(0, "/data/Untitled.icproj" if sys.platform == "infinityos" else os.path.abspath("Untitled.icproj"))
        self.unbound_path = self.path.get()
        self.path.pack(side="left")
        self.status = tk.StringVar(root, "Ready")
        status_label = ttk.Label(footer, textvariable=self.status)
        status_label.pack(side="left", padx=12)
        self.popup = tk.Menu(root, tearoff=False, bg=COLORS["panel"], fg="white", activebackground=COLORS["accent"])
        self.popup.add_command(label="View / edit code behind",command=lambda:self.perform(self.code_behind))
        self.popup.add_command(label="Choose image…",command=lambda:self.perform(self.choose_image))
        self.popup.add_command(label="Save project and code",command=lambda:self.perform(self.save))
        self.canvas.bind("<Button-3>",self.context)
        root.protocol("WM_DELETE_WINDOW", self.close)
        self.saved = copy.deepcopy(self.project.data)

        for modifier in ("Mod4", "Control") + (("Command",) if sys.platform == "darwin" else ()):
            root.bind(f"<{modifier}-plus>",lambda event:self.set_zoom(self.zoom+0.1))
            root.bind(f"<{modifier}-equal>",lambda event:self.set_zoom(self.zoom+0.1))
            root.bind(f"<{modifier}-minus>",lambda event:self.set_zoom(self.zoom-0.1))
            root.bind(f"<{modifier}-0>",lambda event:self.set_zoom(1.0))
        self.page_controls = {
            "designer": dict(page=designer, form_caption=form_caption, form_view=viewport,
                             horizontal_scroll=x_scroll, vertical_scroll=y_scroll),
            "code": dict(page=source_frame, source=self.source, horizontal_scroll=horizontal,
                         vertical_scroll=vertical),
            "methods": dict(page=methods_frame, methods=self.methods, guidance=methods_hint,
                            vertical_scroll=methods_scroll),
        }
        self.controls.update(toolbox_view=toolbox_view, toolbox_scroll=toolbox_scroll,
                             inspector_view=inspector_view, inspector_scroll=inspector_scroll)
        self.controls.update(workspace=workspace, toolbox=self.toolbox, inspector=self.inspector,
                             tabs=self.tabs, status=footer, path=self.path,
                             path_label=path_label, status_label=status_label)
        self.set_zoom(1.0)
        self.bind_tab()
        self.tabs.bind("<<NotebookTabChanged>>", self.bind_tab, add="+")

    # ------------------------=
    # FUNC: search_workspace
    # DESC: Filters the palette or selects the next literal match in the active code buffer.
    # ------------------=
    def search_workspace(self, query):
        tab = self.tabs.index("current")
        if tab == 0:
            self.toolbox_filter.set(query)
            return
        editor = self.source if tab == 1 else self.methods
        if not query:
            editor.tag_remove("sel", "1.0", "end")
            return
        start = editor.index("sel.last") if editor.tag_ranges("sel") else editor.index("insert")
        found = editor.search(query, start, stopindex="end", nocase=True)
        if not found:
            found = editor.search(query, "1.0", stopindex="end", nocase=True)
        if found:
            editor.tag_remove("sel", "1.0", "end")
            editor.tag_add("sel", found, f"{found}+{len(query)}c")
            editor.see(found)
            self.status.set(f"Match on line {found.split('.')[0]}")
        else:
            editor.tag_remove("sel", "1.0", "end")
            self.status.set("No match in this tab")

    # ------------------------=
    # FUNC: upgrade_header
    # DESC: Preserve authored workspace controls when reading a pre-menu-only InfinityCode layout.
    # ------------------=
    @staticmethod
    def upgrade_header(screen):
        elements=screen.get("elements",[])
        if not isinstance(elements,list) or not all(isinstance(item,dict) for item in elements):
            return
        regions={item.get("id"):item for item in elements}
        if not {"toolbar","menu","workspace"} <= regions.keys():
            return
        menus=regions["menu"].get("children",[])
        view=next((item for item in menus if item.get("id")=="menu.view"),None)
        if not view or any(item.get("id")=="menu.build" for item in menus):
            return
        build=copy.deepcopy(view)
        build.update(id="menu.build",title="Build",text="Build")
        build.pop("appearance",None)
        build["frame"]["x"]+=build["frame"]["width"]+8
        menus.insert(menus.index(view)+1,build)
        bounds=regions["workspace"]["frame"]
        search=regions["search"]["frame"]
        start=search["y"]+search["height"]
        extra=max(0,bounds["y"]-start)
        bounds.update(y=start,height=bounds["height"]+extra)
        # Retain Studio's authored bottom insets as the workspace gains a row.
        growing=[regions["workspace"]]
        while growing:
            for child in growing.pop().get("children",[]):
                anchors=child.get("anchors",[])
                if "bottom" in anchors:
                    child["frame"]["height" if "top" in anchors else "y"]+=extra
                    if "top" in anchors:
                        growing.append(child)
        elements.remove(regions["toolbar"])

    # ------------------------=
    # FUNC: bind_tab
    # DESC: Applies the selected tab's Studio layout to its existing native controls.
    # ------------------=
    def bind_tab(self, event=None):
        from infinity_app_scene import ScreenBindings, load
        screen = ("designer", "code", "methods")[self.tabs.index("current")]
        if screen == self.scene_id:
            return
        controls = dict(self.controls, **self.page_controls[screen])
        parents = {widget: name for name, widget in controls.items()}
        kinds = {"TLabel":"label", "TEntry":"field", "TButton":"button", "TMenubutton":"button"}
        registry = {name:(parents.get(widget.master), kinds.get(widget.winfo_class(), "panel"))
                    for name,widget in controls.items()}
        try:
            records = load("code", screen, registry, self.scene_path, migrate=self.upgrade_header)
        except (OSError, ValueError):
            return
        if self.scene:
            self.scene.close()
        self.scene = ScreenBindings(self.root, records, controls, self.scale)
        self.scene_id = screen

    # ------------------------=
    # FUNC: set_zoom
    # DESC: Scale workspace controls and design preview without changing saved coordinates or shell chrome.
    # ------------------=
    def set_zoom(self, value):
        self.sync_source()
        self.zoom = min(1.75, max(0.75, round(value,2)))
        self.scale = self.zoom*self.base_scale
        size = round(14*self.scale)
        import tkinter.font as tkfont
        for name in ("TkDefaultFont","TkTextFont","TkMenuFont","TkHeadingFont"):
            tkfont.nametofont(name,root=self.root).configure(family="Inter",size=-size)
        self.tab_images=workspace_tabs(self.root,self.style,self.scale)
        self.control_images=workspace_controls(self.root,self.style,self.scale)
        self.style.configure(".", font=("Inter",-size))
        for name in ("TLabel", "TButton", "TEntry", "Workspace.TMenubutton"):
            self.style.configure(name,font=("Inter",-size))
        self.style.configure("Heading.TLabel",font=("Inter",-round(16*self.scale),"bold"))
        self.toolbox.configure(width=round(308*self.scale))
        self.inspector.configure(width=round((self.app_design["inspectorWidth"] if self.app_design else 342)*self.scale))
        # File Navigator uses a 32-pixel menu and a 38-pixel location row.
        header_font = ("Inter", -round(16*self.scale))
        menu_surface, tool_surface = "#07192f", "#040f1b"
        self.menu_bar.configure(height=round(32*self.scale), bg=menu_surface)
        self.toolbar.configure(height=round(38*self.scale), bg=tool_surface)
        self.style.configure("Navigator.Workspace.TMenubutton", background=menu_surface,
                             foreground="#dde9f1", font=header_font, padding=(round(8*self.scale), 0))
        for key, widget in self.header.items():
            if key.startswith("menu."):
                widget.configure(style="Navigator.Workspace.TMenubutton")
                if widget.winfo_manager() == "pack":
                    widget.pack_configure(side="left", padx=0)
        self.header["search.label"].configure(background=tool_surface, foreground="#dde9f1", font=header_font)
        self.header["search.field"].configure(font=header_font)
        from infinity_app_scene import zoom_document
        zoom_document(self.properties_scene, self.scale)
        self.tools.set_scale(self.scale)
        self.property_editor.update_styles()
        if self.scene:
            self.scene.scale = self.scale
            self.scene.schedule()
        self.layers.configure(font=("Inter",-size))
        for editor in (self.source,self.methods):
            editor.configure(font=("IBM Plex Mono",-round(15*self.scale)))
        self.render()
        self.status.set(f"Zoom {round(self.zoom*100)}%")
        return "break"

    # ------------------------=
    # FUNC: preview_geometry
    # DESC: Convert logical form coordinates to zoomed preview pixels without mutating the project.
    # ------------------=
    def preview_geometry(self,item):
        from infinitycode_style import placement
        container = next((p for p in self.project.data["elements"] if p["id"]==item.get("parent")),None)
        size = (container["width"],container["height"]) if container else form_size(self.project.data)
        return placement(item,size,self.scale)

    # ------------------------=
    # FUNC: mount_grips
    # DESC: Parent selection controls to the selected native surface for correct clipping and event delivery.
    # ------------------=
    def mount_grips(self,target):
        if self.grip_target is target:
            return
        for grip in (*self.selection_edges,*self.object_grips.values()):
            if grip.winfo_exists():
                grip.destroy()
        self.grip_target=target
        self.selection_edges=[]
        self.object_grips={}
        if target is None:
            return
        self.selection_edges = [tk.Frame(target,bg="#70bfff",borderwidth=0) for _ in range(4)]
        for axis in ("nw","n","ne","e","se","s","sw","w"):
            handle = tk.Frame(target,bg="#f1f8ff",highlightthickness=1,
                              highlightbackground="#398de1",borderwidth=0)
            cursor_name={"e":"sb_h_double_arrow","w":"sb_h_double_arrow","n":"sb_v_double_arrow",
                         "s":"sb_v_double_arrow","nw":"top_left_corner","ne":"top_right_corner",
                         "sw":"bottom_left_corner","se":"bottom_right_corner"}[axis]
            try:
                handle.configure(cursor=cursor_name)
            except tk.TclError:
                handle.configure(cursor="crosshair")
            handle.bind("<ButtonPress-1>",lambda event,a=axis:self.resize_start(event,a))
            handle.bind("<B1-Motion>",self.motion)
            handle.bind("<ButtonRelease-1>",self.release)
            self.object_grips[axis] = handle
    # ------------------------=
    # FUNC: place_grip
    # DESC: Keep the selected resize handle fixed in size at the zoomed control corner.
    # ------------------=
    def place_grip(self,item):
        target = self.widgets[item["id"]]
        for edge,geometry in zip(self.selection_edges,(
                dict(relwidth=1,height=1),dict(relwidth=1,height=1,rely=1,anchor="sw"),
                dict(relheight=1,width=1),dict(relheight=1,width=1,relx=1,anchor="ne"))):
            edge.place(in_=target,bordermode="ignore",**geometry)
            edge.lift()
        size = max(7,round(8*self.base_scale))
        for axis,handle in self.object_grips.items():
            x = 0 if "w" in axis else 1 if "e" in axis else .5
            y = 0 if "n" in axis else 1 if "s" in axis else .5
            handle.place(in_=target,relx=x,rely=y,anchor=axis,bordermode="ignore",width=size,height=size)
            handle.lift()

    # ------------------------=
    # FUNC: draw_workspace
    # DESC: Paints the drafting grid and design-only window chrome in viewport coordinates.
    # ------------------=
    def draw_workspace(self,x,y,width,height,vw,vh,bar):
        title = self.project.data.get("title") or ("Infinity widget" if self.project.data.get("form_type")=="widget" else "My Infinity app")
        state = (x,y,width,height,vw,vh,bar,title,self.scale)
        if state == self.decoration_state:
            return
        self.decoration_state = state
        v = self.viewport
        v.delete("decoration")
        step = max(4,round(10*self.scale))
        for dimension,vertical in ((vw,True),(vh,False)):
            for i,pos in enumerate(range(0,dimension+1,step)):
                v.create_line(*( (pos,0,pos,vh) if vertical else (0,pos,vw,pos) ),
                              fill="#263d50" if i%5==0 else "#152a3b",tags="decoration")
        edge="#5088ab"
        v.create_rectangle(x-1,y-bar,x+width+1,y+height+1,fill="#102439",outline=edge,tags="decoration")
        v.create_line(x,y-1,x+width,y-1,fill="#375a76",tags="decoration")
        cy=y-bar/2
        z=self.scale
        points=[]
        for i in range(49):
            angle=math.tau*i/48
            points.extend((x+23*z+13*z*math.sin(angle),cy+6*z*math.sin(2*angle)))
        v.create_line(*points,fill="#3baefa",width=max(2,round(2.4*z)),tags="decoration")
        v.create_text(x+44*z,cy,anchor="w",text=title,fill="#edf6ff",
                      width=max(20,width-146*z),font=("Inter",-round(16*z),"bold"),tags="decoration")
        for offset,symbol in ((57,"minus"),(35,"box"),(13,"close")):
            if width<180*z: break
            cx=x+width-offset*z
            r=4*z
            if symbol=="box":
                v.create_rectangle(cx-r,cy-r,cx+r,cy+r,outline="#b9cfe1",tags="decoration")
            elif symbol=="minus":
                v.create_line(cx-r,cy,cx+r,cy,fill="#b9cfe1",tags="decoration")
            else:
                v.create_line(cx-r,cy-r,cx+r,cy+r,fill="#b9cfe1",tags="decoration")
                v.create_line(cx-r,cy+r,cx+r,cy-r,fill="#b9cfe1",tags="decoration")
        v.tag_lower("decoration")

    # ------------------------=
    # FUNC: layout_form
    # DESC: Center the editable surface and its edge handles inside the available viewport.
    # ------------------=
    def layout_form(self, size=None):
        width,height = size or form_size(self.project.data)
        width,height = round(width*self.scale),round(height*self.scale)
        vw=max(self.viewport.winfo_width(),width+32)
        header_project=self.project.data
        header_height=round((MENU_HEIGHT+TOOLBAR_HEIGHT)*self.scale) if "menus" in header_project else 0
        header_state=(header_project.get("menus"),header_project.get("search_label"),self.scale)
        if header_state!=self.header_state:
            for child in self.header_host.winfo_children():
                child.destroy()
            if header_height:
                rows=form_header(self.header_host,header_project["menus"],header_project["search_label"],
                                 self.widgets,{},preview=True)
                rows["menu"].configure(height=round(MENU_HEIGHT*self.scale))
                rows["search"].configure(height=round(TOOLBAR_HEIGHT*self.scale))
            self.header_state=header_state
            workspace_controls(self.root,self.style,self.scale)
        bar=round(36*self.scale)+header_height
        vh=max(self.viewport.winfo_height(),height+bar+32)
        x,y=(vw-width)//2,(vh-height-bar)//2+bar
        self.draw_workspace(x,y-header_height,width,height+header_height,vw,vh,bar-header_height)
        self.viewport.coords(self.header_item,x,y-header_height)
        self.viewport.itemconfigure(self.header_item,width=width,height=max(1,header_height),
                                   state="normal" if header_height else "hidden")
        self.viewport.coords(self.surface,x,y)
        self.viewport.itemconfigure(self.surface,width=width,height=height)
        self.viewport.configure(scrollregion=(0,0,vw,vh))
        for axis,marker in self.form_grips:
            self.viewport.coords(marker,x+(width if "e" in axis else width//2),y+(height if "s" in axis else height//2))

    # ------------------------=
    # FUNC: begin_form_resize
    # DESC: Capture the initial form dimensions for a single resize transaction.
    # ------------------=
    def begin_form_resize(self,event,axis):
        self.sync_source()
        event.widget.grab_set()
        self.form_drag=(axis,event.x_root,event.y_root,*form_size(self.project.data))

    # ------------------------=
    # FUNC: size_form
    # DESC: Preview form bounds while keeping each existing control inside the surface.
    # ------------------=
    def size_form(self,event):
        if self.form_drag is None:
            return
        axis,x,y,w,h=self.form_drag
        items=[item for item in self.project.data["elements"] if not item.get("parent")]
        min_w=max([64]+[i["x"]+i["width"] for i in items])
        min_h=max([64]+[i["y"]+i["height"] for i in items])
        header=36 + (MENU_HEIGHT+TOOLBAR_HEIGHT if "menus" in self.project.data else 0)
        # A centered form grows in both directions. A scrolled form has a fixed leading margin.
        # ------------------------=
        # FUNC: dimension
        # DESC: Maps an edge drag to a clamped logical extent across the centering boundary.
        # ------------------=
        def dimension(initial,delta,span,minimum):
            pixels=round(initial*self.scale)
            far=max(16,(span-pixels)/2)+pixels+delta
            extent=2*far-span if far<=span-16 else far-16
            return min(4096,max(minimum,round(extent/self.scale)))
        width=dimension(w,event.x_root-x,self.viewport.winfo_width(),min_w) if "e" in axis else w
        height=dimension(h,event.y_root-y,self.viewport.winfo_height()-round(header*self.scale),min_h) if "s" in axis else h
        self.layout_form((width,height))
        return width,height

    # ------------------------=
    # FUNC: finish_form_resize
    # DESC: Commit the new form dimensions as one undoable operation.
    # ------------------=
    def finish_form_resize(self,event):
        event.widget.grab_release()
        size=self.size_form(event)
        if size:
            self.form_drag=None
            from infinitycode_style import reanchor_children
            value=copy.deepcopy(self.project.data)
            reanchor_children(value,None,form_size(value),size)
            self.project.replace(dict(value,width=size[0],height=size[1]))
            self.render()

    # ------------------------=
    # FUNC: drop_control
    # DESC: Place a toolbox item at its drop position or defer to the normal click binding.
    # ------------------=
    def drop_control(self,event,kind):
        event.widget.grab_release()
        x=round((event.x_root-self.canvas.winfo_rootx())/self.scale)
        y=round((event.y_root-self.canvas.winfo_rooty())/self.scale)
        width,height=form_size(self.project.data)
        if self.tabs.index("current") == 0 and 0<=x<width and 0<=y<height:
            parent = None
            hit = self.root.winfo_containing(event.x_root,event.y_root)
            while hit is not None and hit != self.canvas:
                parent = next((i["id"] for i in self.project.data["elements"]
                               if i["kind"] in ("Frame","Group") and self.widgets[i["id"]] == hit), None)
                if parent:
                    x = round((event.x_root-hit.winfo_rootx())/self.scale)
                    y = round((event.y_root-hit.winfo_rooty())/self.scale)
                    break
                hit = hit.master
            if self.snap.get():
                x,y=round(x/10)*10,round(y/10)*10
            event.widget.state(["!pressed"])
            self.perform(lambda:self.add(kind,x,y,parent))
            return "break"

    # ------------------------=
    # FUNC: context
    # DESC: Open the design context menu for a form or control.
    # ------------------=
    def context(self,event,key=None):
        self.select(key)
        self.popup.entryconfigure(1,state="normal" if self.item() and self.item()["kind"] in ("Image","Animation") else "disabled")
        self.popup.tk_popup(event.x_root,event.y_root)
        return "break"

    # ------------------------=
    # FUNC: choose_image
    # DESC: Assigns a local image to the selected media control using the native file chooser.
    # ------------------=
    def choose_image(self):
        from tkinter import filedialog
        item = self.item()
        if not item or item["kind"] not in ("Image", "Animation"):
            return
        path = filedialog.askopenfilename(parent=self.root, title="Choose image",
            filetypes=[("Images", "*.png *.gif *.ppm *.pgm"), ("All files", "*")])
        if path:
            tk.PhotoImage(master=self.root, file=path)
            field = self.fields["text"]
            field.delete(0, "end")
            field.insert(0, path)
            self.apply()

    # ------------------------=
    # FUNC: code_behind
    # DESC: Open the selected event method and create its binding on first edit.
    # ------------------=
    def code_behind(self):
        item=self.item()
        if item and item["kind"]!="Label":
            if not item.get("handler"):
                name="on_"+item["id"]
                self.fields["handler"].insert(0,name)
                self.apply()
            name=self.item()["handler"]
            import ast
            if not any(isinstance(n,ast.FunctionDef) and n.name==name for n in ast.parse(self.methods.get("1.0","end-1c")).body):
                self.methods.insert("end",f"\n\ndef {name}():\n    pass\n")
            self.goto_handler()
        else:
            self.tabs.select(2)
            self.methods.focus_set()

    # ------------------------=
    # FUNC: edit_command
    # DESC: Edit focused text or copy and paste selected design elements.
    # ------------------=
    def edit_command(self,action):
        target=self.root.focus_get()
        if isinstance(target,(tk.Text,tk.Entry,ttk.Entry)):
            target.event_generate("<<"+action+">>")
        elif action in ("Undo","Redo"):
            (self.undo if action=="Undo" else self.redo)()
        elif action in ("Copy","Cut") and self.item():
            self.control_copy=copy.deepcopy(self.item())
            if action=="Cut":
                self.delete()
        elif action=="Paste" and self.control_copy:
            self.sync_source()
            original=dict(self.control_copy)
            original.pop("parent", None)
            value=copy.deepcopy(self.project.data)
            number=1
            names={i["id"] for i in value["elements"]}
            while original["id"]+str(number) in names:
                number+=1
            self.selected=original["id"]+str(number)
            w,h=form_size(value)
            value["elements"].append(dict(original,id=self.selected,x=min(w-original["width"],original["x"]+10),y=min(h-original["height"],original["y"]+10)))
            self.project.replace(value)
            self.render()

    # ------------------------=
    # FUNC: new_form
    # DESC: Start an empty application form after protecting unsaved work.
    # ------------------=
    def new_form(self):
        if self.discard():
            self.project=Project()
            self.project.data=application_form()
            self.selected=None
            self.generated=""
            self.path.delete(0,"end")
            self.path.insert(0,"/data/Untitled.icproj" if sys.platform=="infinityos" else os.path.abspath("Untitled.icproj"))
            self.unbound_path = self.path.get()
            self.restore()
            self.saved=copy.deepcopy(self.project.data)
            self.tabs.select(0)

    # ------------------------=
    # FUNC: new_project
    # DESC: Creates a named empty project before switching away from the current document.
    # ------------------=
    def new_project(self):
        if not self.discard():
            return
        path = self.choose_path("New Project")
        if path:
            project = Project()
            project.data = application_form()
            project.data["title"] = os.path.splitext(os.path.basename(path))[0]
            project.save(path)
            self.activate_project(project, path)

    # ------------------------=
    # FUNC: choose_path
    # DESC: Choose a project path in the application namespace.
    # ------------------=
    def choose_path(self,title):
        from tkinter import filedialog
        examples = "/InfinitySDK/Examples/InfinityCode"
        current = self.path.get()
        opening = title == "Open project"
        directory = os.path.dirname(current)
        if opening and os.path.isdir(examples) and not os.path.isfile(current):
            directory = examples
        if not opening and directory.startswith("/InfinitySDK/"):
            directory = "/data"
        options = dict(parent=self.root, title=title, initialdir=directory,
                       filetypes=[("InfinityCode project", "*.icproj")])
        if opening:
            options["filetypes"].extend([("Legacy project", "*.yaml *.yml *.json"), ("All files", "*")])
            return filedialog.askopenfilename(**options)
        name = "Untitled" if title == "New Project" else os.path.splitext(os.path.basename(current))[0]
        return filedialog.asksaveasfilename(initialfile=name + ".icproj", defaultextension=".icproj", **options)

    # ------------------------=
    # FUNC: save_as
    # DESC: Persist the project to a new path and switch only after success.
    # ------------------=
    def save_as(self):
        path=self.choose_path("Save project as")
        if path:
            self.sync_source()
            self.project.save(path)
            self.path.delete(0,"end")
            self.path.insert(0,path)
            self.unbound_path = None
            self.saved=copy.deepcopy(self.project.data)
            self.status.set("Saved "+path)

    # ------------------------=
    # FUNC: open_project
    # DESC: Open a selected project without replacing the workspace on failure.
    # ------------------=
    def open_project(self):
        path=self.choose_path("Open project")
        if path and self.discard():
            project=Project()
            project.load(path)
            self.activate_project(project, path)

    # ------------------------=
    # FUNC: activate_project
    # DESC: Switches all editor tabs to a successfully created or loaded project.
    # ------------------=
    def activate_project(self, project, path):
        self.project = project
        self.generated = ""
        self.selected = None
        self.path.delete(0, "end")
        self.path.insert(0, path)
        self.unbound_path = None
        self.restore()
        self.saved = copy.deepcopy(project.data)
        self.tabs.select(0)
        self.status.set("Opened " + path)

    # ------------------------=
    # FUNC: help
    # DESC: Display the designer gestures and project save workflow.
    # ------------------=
    def help(self):
        messagebox.showinfo("InfinityCode","Use File → Form appearance to choose a background and edit the application header. Drag controls onto the form. Resize a selection with its eight handles. Right-click a control to edit its event method.",parent=self.root)

    # ------------------------=
    # FUNC: schedule_syntax
    # DESC: Coalesces edits before colorizing a bounded native Python document.
    # ------------------=
    def schedule_syntax(self, editor):
        if not editor.edit_modified():
            return
        editor.edit_modified(False)
        job = self.syntax_jobs.pop(editor,None)
        if job is not None:
            self.root.after_cancel(job)
        self.syntax_jobs[editor] = self.root.after(180,lambda:self.colorize(editor))

    # ------------------------=
    # FUNC: colorize
    # DESC: Applies real Python token ranges without altering source, history, selection or diagnostics.
    # ------------------=
    def colorize(self, editor):
        self.syntax_jobs.pop(editor,None)
        ranges = {role:[] for role in ("keyword","string","comment","number")}
        import tokenize
        roles = {tokenize.STRING:"string",tokenize.COMMENT:"comment",tokenize.NUMBER:"number"}
        source = editor.get("1.0","end-1c")
        try:
            for token in tokenize.generate_tokens(io.StringIO(source).readline):
                role = "keyword" if token.type==tokenize.NAME and keyword.iskeyword(token.string) else roles.get(token.type)
                if role:
                    ranges[role].extend((f"{token.start[0]}.{token.start[1]}",f"{token.end[0]}.{token.end[1]}"))
        except (tokenize.TokenError,IndentationError,SyntaxError):
            pass
        for role,indices in ranges.items():
            editor.tag_remove(role,"1.0","end")
            if indices:
                editor.tag_add(role,*indices)
        editor.tag_raise("diagnostic")

    # ------------------------=
    # FUNC: check_python
    # DESC: Checks source and event methods without execution and navigates to the first precise syntax diagnostic.
    # ------------------=
    def check_python(self):
        for editor,tab,label in ((self.source,1,"Python"),(self.methods,2,"Event Methods")):
            editor.tag_remove("diagnostic","1.0","end")
            try:
                compile(editor.get("1.0","end-1c"),label,"exec")
            except SyntaxError as error:
                line=max(1,error.lineno or 1)
                index=f"{line}.{max(0,(error.offset or 1)-1)}"
                self.tabs.select(tab);editor.mark_set("insert",index)
                editor.tag_add("diagnostic",f"{line}.0",f"{line}.end")
                editor.see(index);editor.focus_set()
                self.status.set(f"{label}:{line}:{error.offset or 1} — {error.msg}")
                return "break"
        self.status.set("Python and event methods: no syntax errors | not executed")
        return "break"

    # ------------------------=
    # FUNC: goto_handler
    # DESC: Navigates to an existing connected method using Python syntax rather than ambiguous text matching.
    # ------------------=
    def goto_handler(self):
        import ast
        name=self.fields["handler"].get().strip()
        if not name:
            self.status.set("Select a control with a connected handler first")
            return
        tree=ast.parse(self.methods.get("1.0","end-1c"))
        for node in tree.body:
            if isinstance(node,(ast.FunctionDef,ast.AsyncFunctionDef)) and node.name==name:
                index=f"{node.lineno}.0"
                self.tabs.select(2);self.methods.mark_set("insert",index)
                self.methods.see(index);self.methods.focus_set()
                self.status.set("Event method: "+name)
                return
        self.status.set("No event method defined: "+name)

    # ------------------------=
    # FUNC: perform
    # DESC: Reports failed editor actions without losing the project or swallowing diagnostics.
    # ------------------=
    def perform(self, action):
        try:
            action()
        except (ValueError, OSError, tk.TclError, SyntaxError) as error:
            self.status.set(str(error))
            messagebox.showerror("InfinityCode", str(error), parent=self.root)

    # ------------------------=
    # FUNC: item
    # DESC: Resolves the selected element by stable identifier.
    # ------------------=
    def item(self):
        return next((item for item in self.project.data["elements"] if item["id"] == self.selected), None)

    # ------------------------=
    # FUNC: sync_source
    # DESC: Retains manual Python edits when designer transactions or saves occur.
    # ------------------=
    def sync_source(self):
        self.project.data["source"] = self.source.get("1.0", "end-1c")
        self.project.data["methods"] = self.methods.get("1.0", "end-1c")

    # ------------------------=
    # FUNC: form_appearance
    # DESC: Edits the form material and application header without adding content to the form.
    # ------------------=
    def form_appearance(self):
        import base64
        from tkinter import filedialog
        project=self.project.data
        dialog=tk.Toplevel(self.root)
        dialog.title("Form appearance")
        dialog.transient(self.root)
        body=ttk.Frame(dialog,padding=16)
        body.pack(fill="both",expand=True)
        body.columnconfigure(0,weight=1)
        title=tk.StringVar(dialog,project.get("title","My Application"))
        caption=tk.StringVar(dialog,project.get("search_label","Find in application"))
        selected=tk.StringVar(dialog,project.get("material","plain"))
        custom=project.get("background_image","")
        ttk.Label(body,text="Application title").grid(row=0,column=0,sticky="w")
        title_entry=ttk.Entry(body,textvariable=title)
        title_entry.grid(row=1,column=0,sticky="ew",pady=(2,8))
        ttk.Label(body,text="Search label").grid(row=2,column=0,sticky="w")
        ttk.Entry(body,textvariable=caption).grid(row=3,column=0,sticky="ew",pady=(2,8))
        ttk.Label(body,text="Menu commands").grid(row=4,column=0,sticky="w")
        menus=tk.Text(body,height=4,width=49,wrap="none",bg=COLORS["canvas"],fg=COLORS["text"],
                      insertbackground=COLORS["text"],font=("IBM Plex Mono",-14))
        menus.grid(row=5,column=0,sticky="ew",pady=2)
        menus.insert("1.0","\n".join(" | ".join(entry) for entry in project.get("menus",DEFAULT_MENUS)))
        ttk.Label(body,text="Menu | Item | Method name, @close, @search or @about").grid(row=6,column=0,sticky="w")
        ttk.Label(body,text="Background").grid(row=7,column=0,sticky="w",pady=(14,2))
        gallery=ttk.Frame(body)
        gallery.grid(row=8,column=0,sticky="ew")
        thumbnails=[]
        for index,(key,label) in enumerate((("plain","Plain"),("sapphire-wave","Sapphire"),("aurora","Aurora"),("amethyst","Amethyst"))):
            if key=="plain":
                image=tk.PhotoImage(master=dialog,width=72,height=46)
                image.put(COLORS["canvas"],to=(0,0,72,46))
            else:
                image=tk.PhotoImage(master=dialog,data=BACKGROUNDS[key]).subsample(9)
            thumbnails.append(image)
            ttk.Radiobutton(gallery,text=label,image=image,compound="top",variable=selected,value=key).grid(row=0,column=index,padx=3)
        custom_button=ttk.Radiobutton(body,text="Imported image",variable=selected,value="custom")
        custom_button.grid(row=9,column=0,sticky="w",pady=6)
        if not custom:
            custom_button.state(["disabled"])

        # ------------------------=
        # FUNC: import_image
        # DESC: Stores a portable copy of the selected image in the project.
        # ------------------=
        def import_image():
            nonlocal custom
            path=filedialog.askopenfilename(parent=dialog,filetypes=[("Images","*.png *.gif *.ppm *.pgm")])
            if not path:
                return
            try:
                if os.path.getsize(path)>12*1024*1024:
                    raise ValueError("Choose an image under 12 MiB")
                image=tk.PhotoImage(master=dialog,file=path)
                factor=max(1,math.ceil(max(image.width()/960,image.height()/640)))
                thumbnail=image.subsample(factor)
                data=thumbnail.tk.call(str(thumbnail),"data","-format","png")
                encoded=base64.b64encode(data).decode("ascii")
                if len(encoded)>1048576:
                    raise ValueError("Choose a smaller image")
            except (OSError,ValueError,tk.TclError) as error:
                messagebox.showerror("Import background",str(error),parent=dialog)
                return
            custom=encoded
            custom_button.state(["!disabled"])
            selected.set("custom")
        ttk.Button(body,text="Import image…",command=import_image).grid(row=9,column=0,sticky="e")
        actions=ttk.Frame(body)
        actions.grid(row=10,column=0,sticky="e",pady=(12,0))

        # ------------------------=
        # FUNC: apply_appearance
        # DESC: Validates and commits all appearance fields as one undoable edit.
        # ------------------=
        def apply_appearance():
            self.sync_source()
            value=copy.deepcopy(self.project.data)
            value.update(title=title.get().strip(),material=selected.get())
            if value.get("form_type")!="widget":
                value.update(search_label=caption.get().strip(),menus=[
                    [part.strip() for part in line.split("|")] for line in menus.get("1.0","end-1c").splitlines() if line.strip()])
            if custom:
                value["background_image"]=custom
            try:
                self.project.replace(value)
            except ValueError as error:
                messagebox.showerror("Form appearance",str(error),parent=dialog)
                return
            dialog.destroy()
            self.render()
        ttk.Button(actions,text="Cancel",command=dialog.destroy).pack(side="left",padx=4)
        ttk.Button(actions,text="Apply",style="Accent.TButton",command=apply_appearance).pack(side="left")
        fields={key:body.grid_slaves(row=row)[0] for row,key in enumerate((
            "title_label","title","search_label","search","menu_label","commands","menu_hint","background_label","gallery"))}
        fields.update(body=body,actions=actions,custom=custom_button)
        fields["import"]=next(child for child in body.grid_slaves(row=9) if child!=custom_button)
        for index,key in enumerate(("plain",*BACKGROUNDS)):
            fields[key]=gallery.grid_slaves(column=index)[0]
        fields["cancel"],fields["apply"]=actions.winfo_children()
        registry={}
        for key,widget in fields.items():
            parent=next((name for name,node in fields.items() if node==widget.master),None)
            kind={"TFrame":"panel","TLabel":"label","TEntry":"field","Text":"field"}.get(widget.winfo_class(),"button")
            registry[key]=(parent,kind)
        from infinity_app_scene import load, ScreenBindings
        try:
            records=load("code","form_appearance",registry,self.scene_path)
        except (OSError,ValueError):
            dialog.scene=None
        else:
            dialog.geometry("488x496")
            body.configure(padding=0)
            dialog.scene=ScreenBindings(dialog,records,fields)
        if project.get("form_type")=="widget":
            unused={"search_label","search","menu_label","commands","menu_hint"}
            if dialog.scene:
                dialog.scene.hidden=unused
                dialog.scene.schedule()
            else:
                for key in unused:
                    fields[key].grid_remove()
        dialog.thumbnails=thumbnails
        dialog.bind("<Escape>",lambda event:dialog.destroy())
        title_entry.focus_set()
        dialog.grab_set()
        return dialog

    # ------------------------=
    # FUNC: new_widget
    # DESC: Opens a writable copy of the SDK widget example with its connected methods.
    # ------------------=
    def new_widget(self):
        if not self.discard():
            return
        self.project = Project()
        self.project.replace(counter_widget())
        self.project.data["source"] = export_source(self.project.data)
        self.generated = self.project.data["source"]
        self.selected = None
        self.path.delete(0, "end")
        self.path.insert(0, "/data/Widget.icproj" if sys.platform == "infinityos" else os.path.abspath("Widget.icproj"))
        self.unbound_path = self.path.get()
        self.restore()
        self.tabs.select(0)
        self.status.set("Widget form  |  Select a control to edit its event method")

    # ------------------------=
    # FUNC: render
    # DESC: Recreates actual exported widget types and binds editor-only manipulation gestures.
    # ------------------=
    def render(self):
        width, height = form_size(self.project.data)
        kind = "Widget" if self.project.data.get("form_type") == "widget" else "Application"
        self.form_label.set(f"{kind} form   {width} x {height}")
        self.layout_form()
        artwork=background_data(self.project.data)
        if artwork!=self.background_key:
            if self.backdrop is not None:
                if self.backdrop.pending is not None:
                    self.backdrop.after_cancel(self.backdrop.pending)
                self.backdrop.destroy()
            self.background_key=artwork
            self.backdrop=form_background(self.canvas,artwork) if artwork else None
            if self.backdrop is not None:
                self.backdrop.bind("<Button-1>",lambda event:self.select(None))
                self.backdrop.bind("<Button-3>",lambda event:self.form_appearance())
        for widget in self.widgets.values():
            widget.destroy()
        self.widgets.clear()
        self.layers.delete(0, "end")
        for item in self.project.data["elements"]:
            identifier = item["id"]
            widget = make_widget(self.widgets.get(item.get("parent"),self.canvas), item)
            if item.get("parent"):
                widget.place(bordermode="ignore")
            widget.place(**self.preview_geometry(item))
            self.widgets[identifier] = widget
            widget.bind("<ButtonPress-1>", lambda event, key=identifier: self.start(event, key))
            widget.bind("<Button-3>", lambda event,key=identifier:self.context(event,key))
            widget.bind("<B1-Motion>", self.motion)
            widget.bind("<ButtonRelease-1>", self.release)
            self.layers.insert("end", identifier)
        self.select(self.selected)

    # ------------------------=
    # FUNC: select
    # DESC: Synchronizes layer selection, resize grip and property fields.
    # ------------------=
    def select(self, identifier):
        self.selected = identifier
        item = self.item()
        self.layers.selection_clear(0, "end")
        for key, field in self.fields.items():
            field.delete(0, "end")
            if item:
                field.insert(0, str(item.get(key, "")))
        self.property_editor.select(item)
        self.mount_grips(self.widgets.get(identifier))
        if item:
            index = self.project.data["elements"].index(item)
            self.layers.selection_set(index)
            self.place_grip(item)


    # ------------------------=
    # FUNC: layer_selected
    # DESC: Selects the same stable element from the layer list as from the canvas.
    # ------------------=
    def layer_selected(self, event):
        choice = self.layers.curselection()
        if choice:
            self.select(self.layers.get(choice[0]))

    # ------------------------=
    # FUNC: add
    # DESC: Inserts a control and selects it for immediate placement.
    # ------------------=
    def add(self, kind, x=20, y=20, parent=None):
        self.sync_source()
        self.selected = self.project.add(kind,x,y,parent)
        self.tools.selected = kind
        self.tools.schedule()
        self.tabs.select(0)
        self.render()
        self.status.set("Control added | Generate Python to update source")

    # ------------------------=
    # FUNC: start
    # DESC: Starts a single undoable drag without activating the design-time widget.
    # ------------------=
    def start(self, event, identifier):
        self.sync_source()
        self.select(identifier)
        self.drag = (event.x_root, event.y_root, copy.deepcopy(self.item()), False)
        return "break"

    # ------------------------=
    # FUNC: resize_start
    # DESC: Starts a snapped resize transaction from the selected control's grip.
    # ------------------=
    def resize_start(self, event, axis="se"):
        if self.item():
            self.sync_source()
            if hasattr(event,"widget"):
                event.widget.grab_set()
            self.drag=(event.x_root,event.y_root,copy.deepcopy(self.item()),axis)
        return "break"

    # ------------------------=
    # FUNC: motion
    # DESC: Shows bounded snapped geometry while dragging without growing undo history per pixel.
    # ------------------=
    def motion(self, event):
        width,height=form_size(self.project.data)
        if not self.drag:
            return "break"
        x, y, original, resize = self.drag
        if original.get("parent"):
            container = next(i for i in self.project.data["elements"] if i["id"] == original["parent"])
            width,height = container["width"],container["height"]
        step = 10 if self.snap.get() else 1
        dx, dy = round((event.x_root - x) / (step*self.scale)) * step, round((event.y_root - y) / (step*self.scale)) * step
        item = copy.deepcopy(original)
        if resize:
            children = [child for child in self.project.data["elements"] if child.get("parent")==item["id"]]
            for low,extent,limit,delta,near,far in (
                    ("x","width",width,dx,"w","e"),("y","height",height,dy,"n","s")):
                minimum = max([20]+[child[low]+child[extent] for child in children])
                if "design" in original:
                    margins=original["design"].get("margins",[0]*4)
                    offset=0 if low=="x" else 1
                    minimum=max(minimum,margins[offset]+margins[offset+2]+1)
                end = original[low]+original[extent]
                if near in resize:
                    item[low] = max(0,min(end-minimum,original[low]+delta))
                    item[extent] = end-item[low]
                elif far in resize:
                    item[extent] = max(minimum,min(limit-original[low],original[extent]+delta))
        else:
            item["x"] = max(0, min(width - item["width"], original["x"] + dx))
            item["y"] = max(0, min(height - item["height"], original["y"] + dy))
        self.widgets[self.selected].place(**self.preview_geometry(item))
        for key in ("x", "y", "width", "height"):
            self.fields[key].delete(0, "end")
            self.fields[key].insert(0, str(item[key]))
        self.place_grip(item)
        return "break"

    # ------------------------=
    # FUNC: release
    # DESC: Commits a completed drag as one validated operation.
    # ------------------=
    def release(self, event):
        if event and getattr(event,"widget",None) in self.object_grips.values():
            event.widget.grab_release()
        if self.drag:
            original = self.drag[2]
            self.drag = None
            if any(self.fields[key].get() != str(original[key]) for key in ("x", "y", "width", "height")):
                self.perform(self.apply)
        return "break"

    # ------------------------=
    # FUNC: apply
    # DESC: Applies validated properties atomically, keeping invalid edits out of the model.
    # ------------------=
    def apply(self):
        if not self.item():
            return
        self.sync_source()
        value = copy.deepcopy(self.project.data)
        item = next(item for item in value["elements"] if item["id"] == self.selected)
        for key, field in self.fields.items():
            item[key] = int(field.get()) if key in ("x", "y", "width", "height") else field.get()
        from infinitycode_style import DEFAULT_STYLE, reanchor_children
        if item["kind"] in ("Frame","Group"):
            original=self.item()
            reanchor_children(value,self.selected,(original["width"],original["height"]),(item["width"],item["height"]))
        design = self.property_editor.design()
        if design != DEFAULT_STYLE or "design" in item:
            item["design"] = design
        for child in value["elements"]:
            if child.get("parent") == self.selected:
                child["parent"] = item["id"]
        self.project.replace(value)
        self.selected = item["id"]
        self.render()
        self.status.set("Designer updated | Python changes only when Generate Python is selected")

    # ------------------------=
    # FUNC: delete
    # DESC: Removes the selected control with undo support.
    # ------------------=
    def delete(self):
        self.sync_source()
        value = copy.deepcopy(self.project.data)
        removed = {self.selected} if self.selected else set()
        for item in value["elements"]:
            if item.get("parent") in removed:
                removed.add(item["id"])
        value["elements"] = [item for item in value["elements"] if item["id"] not in removed]
        self.project.replace(value)
        self.selected = None
        self.render()

    # ------------------------=
    # FUNC: undo
    # DESC: Restores the previous designer transaction.
    # ------------------=
    def undo(self):
        if self.project.history():
            self.sync_source()
            self.render()

    # ------------------------=
    # FUNC: redo
    # DESC: Reapplies an undone designer transaction.
    # ------------------=
    def redo(self):
        if self.project.history(True):
            self.sync_source()
            self.render()

    # ------------------------=
    # FUNC: restore
    # DESC: Restores source and designer after history or project loading.
    # ------------------=
    def restore(self):
        self.source.delete("1.0", "end")
        self.source.insert("1.0", self.project.data["source"])
        self.methods.delete("1.0", "end")
        self.methods.insert("1.0", self.project.data.get("methods", ""))
        for editor in (self.source, self.methods):
            editor.edit_reset()
            editor.mark_set("insert", "1.0")
            editor.see("1.0")
        self.render()

    # ------------------------=
    # FUNC: generate
    # DESC: Explicitly regenerates standalone Python while confirming replacement of manual source edits.
    # ------------------=
    def generate(self):
        self.sync_source()
        current = self.source.get("1.0", "end-1c")
        if current and current != self.generated and not messagebox.askyesno(
                "Replace Python?", "Replace manually edited Python with the current designer layout? Save or export your edits first.", parent=self.root):
            return
        self.generated = export_source(self.project.data)
        self.source.delete("1.0", "end")
        self.source.insert("1.0", self.generated)
        self.sync_source()
        self.tabs.select(1)
        self.status.set("Python generated | connected event methods included")

    # ------------------------=
    # FUNC: save
    # DESC: Saves both manual Python and layout to the user-selected project path.
    # ------------------=
    def save(self):
        if self.path.get().startswith("/InfinitySDK/") or self.path.get() == self.unbound_path:
            return self.save_as()
        self.sync_source()
        self.project.save(self.path.get())
        self.saved = copy.deepcopy(self.project.data)
        self.status.set("Saved " + self.path.get())

    # ------------------------=
    # FUNC: discard
    # DESC: Confirms leaving unsaved project work rather than silently discarding it.
    # ------------------=
    def discard(self):
        self.sync_source()
        return self.project.data == self.saved or messagebox.askyesno("Unsaved project", "Discard unsaved changes?", parent=self.root)

    # ------------------------=
    # FUNC: load
    # DESC: Opens a validated project without losing current work on read failure.
    # ------------------=
    def load(self):
        if self.discard():
            self.project.load(self.path.get())
            self.generated = ""
            self.selected = None
            self.restore()
            self.saved = copy.deepcopy(self.project.data)
            self.status.set("Opened " + self.path.get())

    # ------------------------=
    # FUNC: export
    # DESC: Syntax-checks and exports edited Python without executing it inside the designer.
    # ------------------=
    def export(self):
        source = self.source.get("1.0", "end-1c")
        if not source.strip():
            self.generate()
            source = self.source.get("1.0", "end-1c")
        from tkinter import filedialog
        current = self.path.get()
        directory = os.path.dirname(current)
        name = os.path.splitext(os.path.basename(current))[0] or "Untitled"
        compile(source, name + ".py", "exec")
        path = filedialog.asksaveasfilename(parent=self.root, title="Export Python",
            initialdir="/data" if directory.startswith("/InfinitySDK/") else directory,
            initialfile=name + ".py", defaultextension=".py", filetypes=[("Python source", "*.py")])
        if not path:
            return
        with open(path + ".tmp", "w", encoding="utf-8") as stream:
            stream.write(source)
        os.replace(path + ".tmp", path)
        self.status.set("Exported " + path + " | syntax checked; not executed")

    # ------------------------=
    # FUNC: close
    # DESC: Keeps unsaved projects open unless the user explicitly discards them.
    # ------------------=
    def close(self):
        if self.discard():
            self.root.destroy()


# ------------------------=
# FUNC: main
# DESC: Enters the existing native Tk application lifecycle, without an alternate execution framework.
# ------------------=
def main():
    root = tk.Tk()
    Studio(root)
    root.mainloop()


if __name__ == "__main__":
    main()

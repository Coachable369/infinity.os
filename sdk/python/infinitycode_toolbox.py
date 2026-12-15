"""Responsive, Studio-bound InfinityCode tool palette."""
import tkinter as tk
from tkinter import ttk
from infinity_app_scene import ScreenBindings, load
from infinitycode_controls import GROUPS, LABELS
from infinitycode_toolbox_art import GLYPHS, ATLAS, SURFACES

PANEL = "#112131"
INK = "#edf3fa"


# ------------------------=
# FUNC: section_key
# DESC: Returns a stable Studio binding for an accordion section.
# ------------------=
def section_key(group):
    return "section." + group.split()[0].lower()


# ------------------------=
# FUNC: factory
# DESC: Defines the reference-size editable frames shared with the Studio document.
# ------------------=
def factory():
    records = {}
    # ------------------------=
    # FUNC: put
    # DESC: Adds one editable control and its default logical rectangle.
    # ------------------=
    def put(key, parent, kind, x, y, w, h):
        records[key] = (parent,kind,dict(x=x,y=y,width=w,height=h))
    put("heading",None,"button",8,5,304,48)
    put("search",None,"field",12,62,296,42)
    put("palette",None,"panel",0,116,320,724)
    y = 0
    for group,kinds in GROUPS.items():
        put(section_key(group),"palette","button",6,y,308,39)
        y += 41
        for index,kind in enumerate(kinds):
            row,col = divmod(index,3)
            put("control."+kind.lower(),"palette","button",14+col*99,y+row*85,92,77)
        if group == "Common":
            y += 260
    put("layers_heading",None,"label",10,792,300,24)
    put("layers",None,"table",10,822,300,88)
    put("delete",None,"button",10,918,300,36)
    return records


class Toolbox:
    # ------------------------=
    # FUNC: __init__
    # DESC: Mounts accessible native controls and binds the saved Studio rectangles.
    # ------------------=
    def __init__(self, studio, document, viewport, window, layers_title, layers, delete):
        self.studio, self.root, self.viewport, self.window = studio, document, viewport, window
        self.open = {"Common"}
        self.collapsed = False
        self.selected = "Button"
        self.scale = 1
        self.pending = None
        self.atlas = tk.PhotoImage(master=document, data=ATLAS)
        self.skins = {key:tk.PhotoImage(master=document,data=data) for key,data in SURFACES.items()}
        self.icons = {}
        self.scales = {}
        self.sections = {}
        self.tiles = {}
        self.body = tk.Frame(document,background=PANEL)
        self.heading = ttk.Button(document, text="Toolbox", command=self.toggle_all)
        self.entry = ttk.Entry(document,textvariable=studio.toolbox_filter)
        self.search_icon = tk.Label(self.entry, bg=PANEL, borderwidth=0)
        self.hint = tk.Label(self.entry,text="Search controls...",bg=PANEL,fg="#b8c5d4",borderwidth=0)
        for child in (self.hint,self.search_icon):
            child.bind("<Button-1>",lambda event:self.entry.focus_set())
        self.empty = tk.Label(self.body,text="No matching controls",bg=PANEL,fg=INK)
        self.entry.bind("<Escape>",lambda event:studio.toolbox_filter.set(""))
        self.entry.bind("<FocusIn>",lambda event:self.schedule())
        self.entry.bind("<FocusOut>",lambda event:self.schedule())
        self.controls = dict(heading=self.heading, search=self.entry, palette=self.body,
                             layers_heading=layers_title,layers=layers,delete=delete)
        self.arrows = {}
        for group,kinds in GROUPS.items():
            row = ttk.Button(self.body,text=group,compound="left",command=lambda g=group:self.toggle(g))
            self.controls[section_key(group)] = self.sections[group] = row
            for kind in kinds:
                button = ttk.Button(self.body,text=LABELS.get(kind,kind),compound="top",
                                    command=lambda k=kind:self.insert(k))
                self.controls["control."+kind.lower()] = self.tiles[kind] = button
                button.bind("<ButtonPress-1>",lambda event:event.widget.grab_set())
                button.bind("<ButtonRelease-1>",lambda event,k=kind:studio.drop_control(event,k))
        registry = factory()
        try:
            records = load("code","tool_palette",{k:(v[0],v[1]) for k,v in registry.items()},studio.scene_path)
        except (OSError,ValueError):
            records = {k:(parent,320,960 if parent is None else 724,frame,("left","top"),{})
                       for k,(parent,_,frame) in registry.items()}
        self.original = records
        self.scene = ScreenBindings(document,records.copy(),self.controls)
        self.scene.document_item = window
        self.scene.document_height = 960
        self.scene.root.bind("<Configure>",self.schedule,add="+")
        studio.toolbox_filter.trace_add("write",self.query_changed)
        for widget in (document, self.body, self.heading, self.entry, *self.sections.values(), *self.tiles.values()):
            widget.bind("<MouseWheel>", self.scroll, add="+")
            widget.bind("<Button-4>", self.scroll, add="+")
            widget.bind("<Button-5>", self.scroll, add="+")
        self.set_scale(1)

    # ------------------------=
    # FUNC: scroll
    # DESC: Scrolls the toolbox under the pointer without moving the designer viewport.
    # ------------------=
    def scroll(self,event):
        if event.num in (4,5):
            steps = -1 if event.num == 4 else 1
        else:
            delta = event.delta
            if not delta:
                return
            steps = -max(1, abs(delta)//120) if delta > 0 else max(1, abs(delta)//120)
        self.viewport.yview_scroll(steps,"units")
        return "break"

    # ------------------------=
    # FUNC: query_changed
    # DESC: Reveals search results while retaining the previous expansion choices.
    # ------------------=
    def query_changed(self,*args):
        if self.studio.toolbox_filter.get():
            self.collapsed = False
        self.schedule()

    # ------------------------=
    # FUNC: toggle_all
    # DESC: Toggles the toolbox while keeping Layers accessible.
    # ------------------=
    def toggle_all(self):
        self.collapsed = not self.collapsed
        self.schedule()

    # ------------------------=
    # FUNC: toggle
    # DESC: Toggles one section without modifying its siblings.
    # ------------------=
    def toggle(self,group):
        if self.studio.toolbox_filter.get():
            self.studio.toolbox_filter.set("")
        self.open.symmetric_difference_update({group})
        self.schedule()

    # ------------------------=
    # FUNC: insert
    # DESC: Dispatches keyboard and pointer activation through the same designer transaction.
    # ------------------=
    def insert(self,kind):
        self.studio.perform(lambda:self.studio.add(kind))

    # ------------------------=
    # FUNC: icon
    # DESC: Scales an authored glyph with transparent edges and caches it per density.
    # ------------------=
    def icon(self,name,space=""):
        key = (name, self.scale, space)
        if key not in self.icons:
            index = GLYPHS.index(name)
            size = max(1,round(self.scale))
            image = tk.PhotoImage(master=self.root, width=(24+(8 if space=="right" else 0))*size,
                                  height=(24+(5 if space=="below" else 0))*size)
            # Preserve crisp native pixels at the two desktop densities.
            numerator = size
            image.tk.call(str(image),"copy",str(self.atlas),"-from",index*24,0,index*24+24,24,
                          "-zoom",numerator,numerator)
            self.icons[key] = image
        return self.icons[key]

    # ------------------------=
    # FUNC: set_scale
    # DESC: Updates tile surfaces, text, icons and focus treatments for the workspace zoom.
    # ------------------=
    def set_scale(self,scale):
        self.scale = scale
        key = str(round(scale*100))
        style = self.studio.style
        if key not in self.scales:
            self.scales[key] = True
            for role,base in (("Tile","normal"),("Chosen","selected"),("Section","row")):
                name = "Toolbox"+key+role
                style.element_create(name,"image",self.skins[base],("pressed",self.skins["selected"]),
                                     ("focus",self.skins["selected"]),("active",self.skins["hover"]),
                                     border=(7,20,7,20),padding=1,sticky="nsew")
                style.layout(name+".TButton",[(name,{"sticky":"nsew","children":[("Button.label",{"sticky":"nsew"})]})])
                style.configure(name+".TButton",foreground=INK,background=PANEL,anchor="center" if role!="Section" else "w",
                                padding=(round(12*scale) if role=="Section" else 1,1),font=("Inter",-round(15*scale)))
        self.style_prefix="Toolbox"+key
        style.layout("ToolboxHeading.TButton",[("Button.label",{"sticky":"nsew"})])
        style.configure("ToolboxHeading.TButton",background=PANEL,foreground=INK,anchor="w",font=("Inter",-round(22*scale),"bold"))
        self.heading.configure(style="ToolboxHeading.TButton")
        # Keep the insertion point clear of the inset magnifier.
        style.layout("Toolbox.TEntry",style.layout("TEntry"))
        style.configure("Toolbox.TEntry",padding=(round(32*scale),2,4,2),fieldbackground=PANEL)
        self.entry.configure(style="Toolbox.TEntry",font=("Inter",-round(15*scale)))
        self.search_icon.configure(image=self.icon("Search"))
        self.hint.configure(font=("Inter",-round(15*scale)))
        self.search_icon.place(x=round(8*scale),rely=.5,anchor="w")
        for group,row in self.sections.items():
            row.configure(style=self.style_prefix+"Section.TButton",image=self.icon("Down" if group=="Common" else group,"right"))
        for group,kinds in GROUPS.items():
            for kind in kinds:
                glyph = kind if kind in GLYPHS else group
                self.tiles[kind].configure(image=self.icon(glyph,"below"))
        self.schedule()

    # ------------------------=
    # FUNC: schedule
    # DESC: Coalesces reflow during typing, resizing and section changes.
    # ------------------=
    def schedule(self,*args):
        if self.pending is None:
            self.pending = self.root.after_idle(self.layout)

    # ------------------------=
    # FUNC: layout
    # DESC: Compacts filtered groups while preserving authored offsets and proportional tile widths.
    # ------------------=
    def layout(self):
        self.pending = None
        scale = self.scale
        query = self.studio.toolbox_filter.get().strip().casefold()
        ratio = max(1,self.root.winfo_width()) / (320*scale)
        hidden = set()
        shift = {}
        offset = 0
        for group,kinds in GROUPS.items():
            visible = [k for k in kinds if not query or query in (k+" "+LABELS.get(k,k)+" "+group).casefold()]
            expanded = bool(query) or group in self.open
            section = section_key(group)
            shift[section] = offset
            if self.collapsed or not visible:
                hidden.add(section)
                offset -= 41
            for idx,kind in enumerate(kinds):
                key = "control."+kind.lower()
                if self.collapsed or not expanded or kind not in visible:
                    hidden.add(key)
                else:
                    shift[key] = offset + ((visible.index(kind)//3)-(idx//3))*85
            rows = (len(visible)+2)//3 if expanded and not self.collapsed else 0
            offset += (rows*85+5 if rows else 0) - (260 if group=="Common" else 0)
            self.arrow(self.sections[group],"Down" if expanded else "Right")
        self.arrow(self.heading,"Down" if self.collapsed else "Up")
        empty = all(section_key(group) in hidden for group in GROUPS) and bool(query) and not self.collapsed
        if empty:
            self.empty.place(x=8,y=0,relwidth=.93,height=32*scale)
            offset += 38
        else:
            self.empty.place_forget()
        compact = -68 if self.collapsed else 0
        if self.collapsed:
            hidden.update(("search","palette"))
        for key,record in self.original.items():
            parent,w,h,original,anchors,appearance = record
            frame = original.copy()
            if key.startswith("control.") and query and key not in hidden:
                kind = next(k for k in self.tiles if "control."+k.lower()==key)
                group,kinds = next((g,ks) for g,ks in GROUPS.items() if kind in ks)
                visible = [k for k in kinds if query in (k+" "+LABELS.get(k,k)+" "+group).casefold()]
                frame["x"] += (visible.index(kind)%3-kinds.index(kind)%3)*99
            if key in ("layers_heading","layers","delete"):
                frame["y"] += offset+compact
            elif key=="palette":
                frame["height"] = max(1,frame["height"]+offset)
            else:
                frame["y"] += shift.get(key,0)
            frame["x"] = round(frame["x"]*ratio)
            frame["width"] = max(1,round(frame["width"]*ratio))
            self.scene.records[key]=(parent,w,h,frame,("left","top"),appearance)
        self.scene.scale = scale
        self.scene.hidden = hidden
        self.viewport.itemconfigure(self.window,height=round((self.original["delete"][3]["y"]+46+offset+compact)*scale))
        for kind,button in self.tiles.items():
            button.configure(style=self.style_prefix+("Chosen" if kind==self.selected else "Tile")+".TButton")
        if not query and self.root.focus_get()!=self.entry:
            self.hint.place(x=round(38*scale),rely=.5,anchor="w")
        else:
            self.hint.place_forget()
        self.scene.schedule()

    # ------------------------=
    # FUNC: arrow
    # DESC: Places a chevron inside the focusable section button and forwards activation.
    # ------------------=
    def arrow(self,row,name):
        if row not in self.arrows:
            arrow=tk.Label(row,borderwidth=0,background=PANEL)
            arrow.bind("<ButtonRelease-1>",lambda event:row.invoke())
            self.arrows[row]=arrow
        arrow=self.arrows[row]
        arrow.configure(image=self.icon(name))
        arrow.place(relx=1,rely=.5,x=-round(10*self.scale),anchor="e")

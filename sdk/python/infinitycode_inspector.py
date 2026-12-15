"""Selection-aware property inspector for the InfinityCode visual designer."""
import tkinter as tk
from tkinter import ttk
from infinitycode_style import ANCHORS, DEFAULT_STYLE, ICONS, PALETTES
from infinitycode_controls import LABELS
from infinity_app_scene import ScreenBindings, load

PAGES = ("Properties", "Style", "Events", "AI")


class Inspector:
    # ------------------------=
    # FUNC: __init__
    # DESC: Construct the tab strip, control identity and collapsible property cards.
    # ------------------=
    def __init__(self, studio, canvas, item, root):
        self.studio,self.root = studio,root
        self.canvas,self.item=canvas,item
        self.nodes={}
        self.frames={}
        self.base={}
        self.scene=None
        self.tab,self.closed = "Properties",set()
        self.cards,self.bodies,self.toggles,self.buttons = {},{},{},{}
        self.vars = {key:tk.StringVar(root) for key in ("theme","variant","fill","icon","anchor","radius","brief")}
        self.margin = [tk.StringVar(root) for _ in range(4)]
        tabs=ttk.Frame(root)
        tabs.pack(fill="x")
        studio.style.configure("InspectorTab.TButton",padding=(1,4),font=("Inter",-12))
        studio.style.configure("SelectedInspectorTab.TButton",background="#216BB6",foreground="white",padding=(1,4),font=("Inter",-12,"bold"))
        for i,name in enumerate(PAGES):
            tabs.columnconfigure(i,weight=1,uniform="tabs")
            button=ttk.Button(tabs,text=name,width=1,command=lambda n=name:self.show(n))
            button.grid(row=0,column=i,sticky="ew")
            self.buttons[name]=button
        self.heading=ttk.Label(root,compound="left",padding=6,style="Inspector.TLabel")
        self.heading.pack(fill="x",pady=4)
        body=ttk.Frame(root)
        body.pack(fill="both",expand=True)
        self.register("tabs",tabs,None,"panel",0,0,320,34)
        for i,name in enumerate(PAGES):
            self.register("tab."+name.lower(),self.buttons[name],"tabs","button",i*80,0,79,34)
        self.register("heading",self.heading,None,"label",0,37,320,45)
        self.register("controls",body,None,"panel",0,84,320,545)
        for name in ("Identity","Layout","Appearance","Events","AI"):
            card=tk.Frame(body,background="#142637",highlightthickness=1,highlightbackground="#30495C")
            self.cards[name]=card
            toggle=ttk.Button(card,command=lambda n=name:self.toggle(n),style="InspectorGroup.TButton")
            self.toggles[name]=toggle
            toggle.pack(fill="x")
            self.bodies[name]=ttk.Frame(card,padding=3)
            key=name.lower()
            y,h={"Identity":(0,123),"Layout":(126,152),"Appearance":(281,175),"Events":(0,110),"AI":(0,110)}[name]
            self.register(key,card,"controls","panel",0,y,320,h)
            self.register(key+".toggle",toggle,key,"button",1,1,318,29)
            self.register(key+".body",self.bodies[name],key,"panel",4,31,312,h-34)
        studio.style.configure("Inspector.TLabel",font=("Inter",-14,"bold"),foreground="#edf4fa",background="#152433")
        studio.style.configure("InspectorGroup.TButton",anchor="w",font=("Inter",-13,"bold"),padding=(3,4))
        studio.fields={}
        for index,(key,label) in enumerate((("id","Name"),("text","Text"),("icon","Icon"))):
            self.row("Identity",index,key,label,values=tuple(ICONS) if key=="icon" else ())
        for index,key in enumerate(("x","y","width","height")):
            self.row("Layout",index//2,key,key.capitalize(),column=2*(index%2))
        area=self.bodies["Layout"]
        anchor_title=ttk.Label(area,text="Anchor",font=("Inter",-12))
        anchor_title.grid(row=2,column=0,columnspan=2,sticky="w")
        margin_title=ttk.Label(area,text="Margin  L T R B",font=("Inter",-11))
        margin_title.grid(row=2,column=2,columnspan=2,sticky="w")
        grid=tk.Canvas(area,bg="#132537",highlightthickness=0,takefocus=True)
        grid.grid(row=3,column=0,columnspan=2)
        self.anchor_pad=grid
        grid.bind("<Configure>",self.draw_anchor)
        grid.bind("<Button-1>",self.pick_anchor)
        for direction,delta in (("Left",-1),("Right",1),("Up",-3),("Down",3)):
            grid.bind("<"+direction+">",lambda event,d=delta:self.vars["anchor"].set(
                tuple(ANCHORS)[max(0,min(8,tuple(ANCHORS).index(self.vars["anchor"].get())+d))]))
        self.vars["anchor"].trace_add("write",self.draw_anchor)
        margins=ttk.Frame(area)
        margins.grid(row=3,column=2,columnspan=2,sticky="ew")
        for i,var in enumerate(self.margin):
            margins.columnconfigure(i,weight=1,uniform="margins")
            ttk.Entry(margins,textvariable=var,width=2).grid(row=0,column=i,sticky="ew")
        for key,w,x,y,ww,hh in (("anchor.caption",anchor_title,4,58,70,20),("margin.caption",margin_title,145,58,158,20),
                                ("anchor.field",grid,6,79,112,39),("margins",margins,145,81,163,31)):
            self.register(key,w,"layout.body","label" if key.endswith("caption") else "panel",x,y,ww,hh)
        self.row("Appearance",0,"theme","Theme",values=tuple(PALETTES))
        self.row("Appearance",1,"variant","Variant",values=("Primary","Secondary","Outline"))
        appearance=self.bodies["Appearance"]
        radius_title=ttk.Label(appearance,text="Radius")
        radius_title.grid(row=2,column=0,sticky="w")
        rail=ttk.Frame(appearance)
        rail.grid(row=2,column=1,sticky="ew")
        self.radius_text=ttk.Label(rail,width=5,font=("Inter",-12))
        self.radius_text.pack(side="right")
        self.slider=tk.Canvas(rail,bg="#142637",highlightthickness=0,takefocus=True,width=32,height=18)
        self.slider.pack(side="left",fill="both",expand=True)
        self.slider.bind("<Configure>",self.draw_radius)
        for sequence in ("<Button-1>","<B1-Motion>"):
            self.slider.bind(sequence,self.pick_radius)
        for key,step in (("Left",-1),("Right",1)):
            self.slider.bind("<"+key+">",lambda e,d=step:self.vars["radius"].set(max(0,min(32,int(self.vars["radius"].get())+d))))
        self.vars["radius"].trace_add("write",self.draw_radius)
        self.register("radius.caption",radius_title,"appearance.body","label",4,60,70,26)
        self.register("radius.field",rail,"appearance.body","panel",81,60,227,26)
        self.row("Appearance",3,"fill","Fill")
        self.swatch=tk.Label(appearance,text="Choose color…",relief="flat",takefocus=True,
                             foreground="white",font=("Inter",-12))
        self.swatch.bind("<Button-1>",lambda event:self.pick_color())
        self.swatch.bind("<Return>",lambda event:self.pick_color())
        self.swatch.grid(row=4,column=1,sticky="ew")
        self.register("swatch",self.swatch,"appearance.body","panel",83,89,28,23)
        self.frames["fill.field"][2].update(x=114,width=193)
        self.vars["theme"].trace_add("write",lambda *_:self.update_swatch())
        self.vars["fill"].trace_add("write",lambda *_:self.update_swatch())
        self.row("Events",0,"handler","Handler")
        self.handler=ttk.Button(self.bodies["Events"],text="Edit Python handler",command=lambda:studio.perform(self.edit_event))
        self.handler.grid(row=1,column=0,columnspan=2,sticky="ew")
        self.row("AI",0,"brief","Brief")
        ask=ttk.Button(self.bodies["AI"],text="Open in Infinity AI",command=lambda:studio.perform(self.open_prompt))
        self.register("ask",ask,"ai.body","button",3,35,305,34)
        self.register("goto_handler",self.handler,"events.body","button",3,35,305,34)
        self.apply=ttk.Button(body,text="Apply changes",style="Accent.TButton",command=lambda:studio.perform(studio.apply))
        studio.snap=tk.BooleanVar(root,True)
        self.snap=ttk.Checkbutton(body,text="Snap to 10 px",variable=studio.snap)
        self.register("apply",self.apply,"controls","button",0,461,320,34)
        self.register("snap",self.snap,"controls","button",4,499,307,32)
        registry={key:(par,kind) for key,(par,kind,_) in self.frames.items()}
        try:
            self.base=load("code","properties",registry,studio.scene_path)
        except (OSError,ValueError):
            for key,(par,kind,frame) in self.frames.items():
                pw,ph=(320,630) if par is None else (self.frames[par][2]["width"],self.frames[par][2]["height"])
                self.base[key]=(par,pw,ph,frame,("left","top"),{})
        self.scene=ScreenBindings(root,self.base.copy(),self.nodes)
        self.scene.document_item=item
        self.scene.document_height=next(iter(self.base.values()))[2]
        canvas.itemconfigure(item,height=self.scene.document_height)
        root.bind("<Configure>",self.reflow,add="+")
        self.show("Properties")

    # ------------------------=
    # FUNC: row
    # DESC: Attach an editable value to its property label and constrained grid column.
    # ------------------=
    def row(self,group,index,key,label,column=0,values=()):
        parent=self.bodies[group]
        caption=ttk.Label(parent,text=label,font=("Inter",-12))
        caption.grid(row=index,column=column,sticky="w",padx=2)
        parent.columnconfigure(column+1,weight=1)
        if values:
            field=ttk.Combobox(parent,textvariable=self.vars[key],values=values,state="readonly",width=4)
        elif key=="radius":
            field=ttk.Spinbox(parent,from_=0,to=32,textvariable=self.vars[key],width=4)
        else:
            field=ttk.Entry(parent,width=3,textvariable=self.vars.get(key))
        field.grid(row=index,column=column+1,sticky="ew",padx=2,pady=3)
        field.bind("<Return>",lambda e:self.studio.perform(self.studio.apply))
        x=column*78+3
        split=61 if group=="Layout" else 78
        width=154 if group=="Layout" else 309
        self.register(key+".caption",caption,group.lower()+".body","label",x,index*29,split-3,27)
        self.register(key+".field",field,group.lower()+".body","panel" if values else "field",x+split,index*29,width-split-2,27)
        if key not in self.vars:
            self.studio.fields[key]=field

    # ------------------------=
    # FUNC: draw_radius
    # DESC: Paint a continuous cyan track and high-contrast thumb at the current radius.
    # ------------------=
    def draw_radius(self,*args):
        value=int(self.vars["radius"].get() or 0)
        w,h=self.slider.winfo_width(),self.slider.winfo_height()
        x=6+(w-12)*value/32
        self.slider.delete("all")
        self.slider.create_line(6,h/2,w-6,h/2,width=4,fill="#31485E",capstyle="round")
        self.slider.create_line(6,h/2,x,h/2,width=4,fill="#36BFF4",capstyle="round")
        self.slider.create_oval(x-5,h/2-5,x+5,h/2+5,fill="#F3F9FF",outline="#8DB3D0")
        self.radius_text.configure(text=f"{value} px")

    # ------------------------=
    # FUNC: pick_radius
    # DESC: Convert a click or drag on the radius track into logical pixels.
    # ------------------=
    def pick_radius(self,event):
        self.slider.focus_set()
        self.vars["radius"].set(max(0,min(32,round((event.x-6)*32/max(1,self.slider.winfo_width()-12)))))

    # ------------------------=
    # FUNC: draw_anchor
    # DESC: Show the current anchor and its surrounding attachment points.
    # ------------------=
    def draw_anchor(self,*args):
        pad=self.anchor_pad
        w,h=pad.winfo_width(),pad.winfo_height()
        pad.delete("all")
        pad.create_rectangle(6,4,w-6,h-4,outline="#466279")
        for key,(fx,fy) in ANCHORS.items():
            x,y=7+fx*(w-14),5+fy*(h-10)
            selected=key==self.vars["anchor"].get()
            r=4 if selected else 2
            pad.create_rectangle(x-r,y-r,x+r,y+r,outline="#DAF3FF",fill="#168EF2" if selected else "#345065")

    # ------------------------=
    # FUNC: pick_anchor
    # DESC: Select the closest anchor cell using the current physical size.
    # ------------------=
    def pick_anchor(self,event):
        pad=self.anchor_pad
        pad.focus_set()
        col=min(2,max(0,event.x*3//max(1,pad.winfo_width())))
        row=min(2,max(0,event.y*3//max(1,pad.winfo_height())))
        self.vars["anchor"].set(tuple(ANCHORS)[row*3+col])

    # ------------------------=
    # FUNC: update_styles
    # DESC: Reuse toolbox tile and header artwork for active, idle and folded states.
    # ------------------=
    def update_styles(self):
        prefix=self.studio.tools.style_prefix
        scale=self.studio.scale
        for name,button in self.buttons.items():
            role="Chosen" if name==self.tab else "Tile"
            style="Inspector."+prefix+role+".TButton"
            self.studio.style.configure(style,font=("Inter",-max(10,round(11*scale))),padding=0)
            button.configure(style=style)
        for name,button in self.toggles.items():
            button.configure(style=prefix+"Section.TButton",compound="left",text=name,
                             image=self.studio.tools.icon("Right" if name in self.closed else "Down","right"))

    # ------------------------=
    # FUNC: update_swatch
    # DESC: Preview the draft fill or its inherited theme while the field is being edited.
    # ------------------=
    def update_swatch(self):
        import re
        color=self.vars["fill"].get() or PALETTES.get(self.vars["theme"].get(),"#26496A")
        if re.fullmatch(r"#[0-9A-Fa-f]{6}",color):
            self.swatch.configure(background=color,text="")

    # ------------------------=
    # FUNC: pick_color
    # DESC: Select a fill from a native Tk palette without relying on a host color dialog.
    # ------------------=
    def pick_color(self):
        menu=tk.Menu(self.root,tearoff=False)
        menu.add_command(label="Use theme color",command=lambda:self.vars["fill"].set(""))
        for color in (*PALETTES.values(),"#47C5DA","#C34C70","#F0A45C","#EEF6FF"):
            menu.add_command(label=color,background=color,command=lambda c=color:self.vars["fill"].set(c))
        menu.tk_popup(self.swatch.winfo_rootx(),self.swatch.winfo_rooty()+self.swatch.winfo_height())

    # ------------------------=
    # FUNC: toggle
    # DESC: Fold a property section while retaining its pending edits.
    # ------------------=
    def toggle(self,name):
        self.closed.symmetric_difference_update({name})
        self.show(self.tab)

    # ------------------------=
    # FUNC: show
    # DESC: Switch pages without replacing fields or losing pending changes.
    # ------------------=
    def show(self,page):
        self.tab=page
        for name,button in self.buttons.items():
            button.configure(style="SelectedInspectorTab.TButton" if page==name else "InspectorTab.TButton")
        for name,toggle in self.toggles.items():
            toggle.configure(text=("▸  " if name in self.closed else "⌄  ")+name)
        if hasattr(self.studio,"tools"):
            self.update_styles()
        self.reflow()

    # ------------------------=
    # FUNC: register
    # DESC: Register a stable editable widget and its reference-size frame.
    # ------------------=
    def register(self,key,widget,parent,kind,x,y,width,height):
        self.nodes[key]=widget
        self.frames[key]=(parent,kind,dict(x=x,y=y,width=width,height=height))

    # ------------------------=
    # FUNC: reflow
    # DESC: Compact collapsed cards and scale authored horizontal positions to the column width.
    # ------------------=
    def reflow(self,event=None):
        if self.scene is None or self.scene.closed:
            return
        pages={"Properties":("Identity","Layout","Appearance"),"Style":("Appearance",),"Events":("Events",),"AI":("AI",)}
        visible=pages[self.tab]
        cursor=0
        shift={}
        hidden=set()
        for name in self.cards:
            key=name.lower()
            if name not in visible:
                hidden.add(key)
                continue
            original=self.frames[key][2]
            shift[key]=cursor-original["y"]
            cursor+=(31 if name in self.closed else original["height"])+3
            if name in self.closed:
                hidden.add(key+".body")
        shift["apply"]=cursor+2-self.frames["apply"][2]["y"]
        shift["snap"]=cursor+40-self.frames["snap"][2]["y"]
        if self.tab!="Properties":
            hidden.add("snap")
        scale=self.scene.scale
        ratio=max(1,self.root.winfo_width())/(320*scale)
        for key,(parent,w,h,source,anchors,appearance) in self.base.items():
            frame=source.copy()
            frame["x"]=round(frame["x"]*ratio)
            frame["width"]=max(1,round(frame["width"]*ratio))
            frame["y"]+=shift.get(key,0)
            if key in {n.lower() for n in self.closed}:
                frame["height"]=31
            self.scene.records[key]=(parent,w,h,frame,("left","top"),appearance)
        self.scene.hidden=hidden
        self.scene.schedule()

    # ------------------------=
    # FUNC: select
    # DESC: Reflect selection capabilities and real stored style values.
    # ------------------=
    def select(self,item):
        kind=item["kind"] if item else None
        name=LABELS.get(kind,kind)
        self.heading.configure(text=f"  {name}\n  UI.{kind}" if kind else "Select a control",
                               image=self.studio.tools.icon(kind,"right") if kind else "")
        design=dict(DEFAULT_STYLE,**((item or {}).get("design",{})))
        for k,var in self.vars.items():
            var.set(design[k])
        for var,n in zip(self.margin,design["margins"]):
            var.set(n)
        self.apply.state(["!disabled" if item else "disabled"])
        self.handler.state(["!disabled" if item and kind!="Label" else "disabled"])

    # ------------------------=
    # FUNC: design
    # DESC: Gather draft values for the model's atomic validation transaction.
    # ------------------=
    def design(self):
        spec={key:var.get() for key,var in self.vars.items()}
        spec.update(radius=int(spec["radius"]),margins=[int(var.get()) for var in self.margin])
        return spec

    # ------------------------=
    # FUNC: edit_event
    # DESC: Commit the handler name before opening or creating its Python definition.
    # ------------------=
    def edit_event(self):
        self.studio.apply()
        self.studio.code_behind()

    # ------------------------=
    # FUNC: open_prompt
    # DESC: Open an authorized desktop assistant draft with the selected control and its design brief.
    # ------------------=
    def open_prompt(self):
        item=self.studio.item()
        if item:
            import json
            try:
                from _infinity_app import inspector_prompt
            except ImportError:
                self.root.clipboard_clear()
                self.root.clipboard_append(self.vars["brief"].get()+" "+json.dumps(item))
                self.studio.status.set("Control prompt copied in Studio preview")
                return
            prompt=json.dumps({"request":self.vars["brief"].get() or "Review this control design",
                               "control":{k:v for k,v in item.items() if k!="design"},
                               "style":{k:v for k,v in self.design().items() if k!="brief"}},ensure_ascii=True)
            if len(prompt)>2048:
                raise ValueError("Shorten the control brief to fit the desktop assistant.")
            try:
                inspector_prompt(prompt)
            except OSError as error:
                raise ValueError("Could not open the AI draft. Check AI access and send or clear the current desktop draft first.") from error
            self.studio.status.set("Review and send the control prompt in Infinity AI")

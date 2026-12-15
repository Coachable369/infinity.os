"""Selection-aware property inspector for the InfinityCode visual designer."""
import tkinter as tk
from tkinter import ttk
from infinitycode_style import ANCHORS, DEFAULT_STYLE, ICONS, PALETTES
from infinitycode_controls import LABELS
from infinity_app_scene import ScreenBindings, load
from infinitycode_inspector_art import SKINS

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
        self.skins={}
        self.style_density=0
        self.views={}
        self.tab,self.closed = "Properties",set()
        self.cards,self.bodies,self.toggles,self.buttons = {},{},{},{}
        self.vars = {key:tk.StringVar(root) for key in ("theme","variant","fill","icon","anchor","radius","brief")}
        self.margin = [tk.StringVar(root) for _ in range(4)]
        tabs=ttk.Frame(root,style="InspectFlat.TFrame")
        tabs.pack(fill="x")
        studio.style.configure("InspectorTab.TButton",padding=(1,4),font=("Inter",-12))
        studio.style.configure("SelectedInspectorTab.TButton",background="#216BB6",foreground="white",padding=(1,4),font=("Inter",-12,"bold"))
        for i,name in enumerate(PAGES):
            tabs.columnconfigure(i,weight=1,uniform="tabs")
            button=ttk.Button(tabs,text=name,width=0,command=lambda n=name:self.show(n))
            button.grid(row=0,column=i,sticky="ew")
            self.buttons[name]=button
        self.heading=ttk.Frame(root,style="InspectCard.TFrame")
        self.badge=ttk.Label(self.heading,anchor="center",style="InspectBadge.TLabel")
        self.type_title=ttk.Label(self.heading,style="InspectTitle.TLabel")
        self.type_class=ttk.Label(self.heading,style="InspectCaption.TLabel")
        self.heading.pack(fill="x",pady=4)
        body=ttk.Frame(root,style="InspectFlat.TFrame")
        body.pack(fill="both",expand=True)
        self.register("tabs",tabs,None,"panel",9,8,301,35)
        for i,name in enumerate(PAGES):
            self.register("tab."+name.lower(),self.buttons[name],"tabs","button",(0,90,157,226)[i],0,(89,66,68,74)[i],35)
        self.register("heading",self.heading,None,"panel",9,48,302,52)
        self.register("badge",self.badge,"heading","label",7,7,46,33)
        self.register("type.title",self.type_title,"heading","label",61,5,232,20)
        self.register("type.class",self.type_class,"heading","label",61,25,232,18)
        self.register("controls",body,None,"panel",9,96,302,533)
        for name in ("Identity","Layout","Appearance","Events","AI"):
            card=ttk.Frame(body,style="InspectCard.TFrame")
            self.cards[name]=card
            toggle=ttk.Button(card,command=lambda n=name:self.toggle(n),style="InspectorGroup.TButton")
            self.toggles[name]=toggle
            toggle.pack(fill="x")
            self.bodies[name]=ttk.Frame(card,style="InspectBody.TFrame")
            key=name.lower()
            y,h={"Identity":(0,124),"Layout":(124,139),"Appearance":(263,183),"Events":(0,110),"AI":(0,110)}[name]
            self.register(key,card,"controls","panel",0,y,302,h)
            self.register(key+".toggle",toggle,key,"button",6,2,289,26)
            self.register(key+".body",self.bodies[name],key,"panel",6,29,290,h-33)
        studio.style.configure("Inspector.TLabel",font=("Inter",-14,"bold"),foreground="#edf4fa",background="#152433")
        studio.style.configure("InspectorGroup.TButton",anchor="w",font=("Inter",-13,"bold"),padding=(3,4))
        studio.fields={}
        for index,(key,label) in enumerate((("id","Name"),("text","Text"),("icon","Icon"))):
            self.row("Identity",index,key,label,values=tuple(ICONS) if key=="icon" else ())
        self.icon_badge=tk.Label(self.views["icon"],bg="#101E2B",borderwidth=0)
        self.icon_badge.bind("<Button-1>",lambda e:self.views["icon"].event_generate("<Down>"))
        self.vars["icon"].trace_add("write",self.icon_changed)
        for index,key in enumerate(("x","y","width","height")):
            self.row("Layout",index//2,key,key.capitalize(),column=2*(index%2))
        area=self.bodies["Layout"]
        anchor_title=ttk.Label(area,text="Anchor",style="InspectCaption.TLabel")
        anchor_title.grid(row=2,column=0,columnspan=2,sticky="w")
        margin_title=ttk.Label(area,text="Margin",style="InspectCaption.TLabel")
        margin_title.grid(row=2,column=2,columnspan=2,sticky="w")
        grid=tk.Canvas(area,bg="#142231",highlightthickness=0,takefocus=True)
        grid.grid(row=3,column=0,columnspan=2)
        self.anchor_pad=grid
        grid.bind("<Configure>",self.draw_anchor)
        grid.bind("<Button-1>",self.pick_anchor)
        for direction,delta in (("Left",-1),("Right",1),("Up",-3),("Down",3)):
            grid.bind("<"+direction+">",lambda event,d=delta:self.vars["anchor"].set(
                tuple(ANCHORS)[max(0,min(8,tuple(ANCHORS).index(self.vars["anchor"].get())+d))]))
        self.vars["anchor"].trace_add("write",self.draw_anchor)
        margins=ttk.Frame(area,style="InspectBody.TFrame")
        margins.grid(row=3,column=2,columnspan=2,sticky="ew")
        for i,var in enumerate(self.margin):
            margins.columnconfigure(i,weight=1,uniform="margins")
            ttk.Entry(margins,textvariable=var,width=2,justify="center",style="InspectNumber.TEntry").grid(row=0,column=i,sticky="ew")
        for key,w,x,y,ww,hh in (("anchor.caption",anchor_title,11,58,53,21),("margin.caption",margin_title,157,52,120,18),
                                ("anchor.field",grid,76,57,68,46),("margins",margins,157,72,130,25)):
            self.register(key,w,"layout.body","label" if key.endswith("caption") else "panel",x,y,ww,hh)
        self.row("Appearance",0,"theme","Theme",values=tuple(PALETTES))
        self.row("Appearance",1,"variant","Variant",values=("Primary","Secondary","Outline"))
        appearance=self.bodies["Appearance"]
        radius_title=ttk.Label(appearance,text="Radius",style="InspectCaption.TLabel")
        radius_title.grid(row=2,column=0,sticky="w")
        rail=ttk.Frame(appearance,style="InspectBody.TFrame")
        rail.grid(row=2,column=1,sticky="ew")
        self.radius_text=ttk.Label(rail,width=6,anchor="center",style="InspectValue.TLabel")
        self.radius_text.pack(side="right")
        self.slider=tk.Canvas(rail,bg="#142637",highlightthickness=0,takefocus=True,width=32,height=18)
        self.slider.pack(side="left",fill="both",expand=True)
        self.slider.bind("<Configure>",self.draw_radius)
        for sequence in ("<Button-1>","<B1-Motion>"):
            self.slider.bind(sequence,self.pick_radius)
        for key,step in (("Left",-1),("Right",1)):
            self.slider.bind("<"+key+">",lambda e,d=step:self.vars["radius"].set(max(0,min(32,int(self.vars["radius"].get())+d))))
        self.vars["radius"].trace_add("write",self.draw_radius)
        self.register("radius.caption",radius_title,"appearance.body","label",11,51,69,24)
        self.register("radius.field",rail,"appearance.body","panel",90,51,197,24)
        self.row("Appearance",3,"fill","Fill")
        self.swatch=tk.Label(appearance,text="Choose color…",relief="flat",takefocus=True,
                             foreground="white",font=("Inter",-12))
        self.swatch.bind("<Button-1>",lambda event:self.pick_color())
        self.swatch.bind("<Return>",lambda event:self.pick_color())
        self.swatch.grid(row=4,column=1,sticky="ew")
        self.register("swatch",self.swatch,"appearance.body","panel",92,82,26,17)
        self.frames["fill.field"][2].update(x=88,y=78,width=199)
        self.frames["fill.caption"][2]["y"]=78
        self.vars["theme"].trace_add("write",self.theme_changed)
        self.vars["fill"].trace_add("write",lambda *_:self.update_swatch())
        self.row("Events",0,"handler","Handler")
        self.handler=ttk.Button(self.bodies["Events"],text="Edit Python handler",command=lambda:studio.perform(self.edit_event))
        self.handler.grid(row=1,column=0,columnspan=2,sticky="ew")
        self.row("AI",0,"brief","Brief")
        ask=ttk.Button(self.bodies["AI"],text="Open in Infinity AI",command=lambda:studio.perform(self.open_prompt))
        self.register("ask",ask,"ai.body","button",4,32,282,32)
        self.register("goto_handler",self.handler,"events.body","button",4,32,282,32)
        self.apply=ttk.Button(body,text="Apply changes",style="Accent.TButton",command=lambda:studio.perform(studio.apply))
        studio.snap=tk.BooleanVar(root,True)
        self.snap=ttk.Checkbutton(body,text="Snap to 10 px",variable=studio.snap)
        self.register("apply",self.apply,"controls","button",1,453,300,31)
        self.register("snap",self.snap,"controls","button",7,490,284,28)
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
        caption=ttk.Label(parent,text=label,style="InspectCaption.TLabel")
        caption.grid(row=index,column=column,sticky="w",padx=2)
        parent.columnconfigure(column+1,weight=1)
        if values:
            field=ttk.Combobox(parent,textvariable=self.vars[key],values=values,state="readonly",width=4,style="Inspect.TCombobox")
        elif key=="radius":
            field=ttk.Spinbox(parent,from_=0,to=32,textvariable=self.vars[key],width=4)
        else:
            field=ttk.Entry(parent,width=3,textvariable=self.vars.get(key),style="InspectFill.TEntry" if key=="fill" else "Inspect.TEntry")
        field.grid(row=index,column=column+1,sticky="ew",padx=2,pady=3)
        field.bind("<Return>",lambda e:self.studio.perform(self.studio.apply))
        self.views[key]=field
        if group=="Layout":
            x=11 if column==0 else 158
            fx,fw=(76,75) if column==0 else (216,71)
            y=index*26+1
        else:
            x=11
            fx=98 if group=="Identity" else 88
            fw=287-fx
            y=index*28+2 if group!="Appearance" else index*26
        self.register(key+".caption",caption,group.lower()+".body","label",x,y,fx-x-4,23)
        self.register(key+".field",field,group.lower()+".body","panel" if values else "field",fx,y,fw,24)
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
    # FUNC: icon_changed
    # DESC: Preview the selected icon inline and reserve enough space for its name.
    # ------------------=
    def icon_changed(self,*args):
        key=self.vars["icon"].get()
        field=self.views["icon"]
        if key not in ICONS or not ICONS[key]:
            self.icon_badge.place_forget()
            field.configure(style="Inspect.TCombobox")
            return
        self.icon_badge.picture=tk.PhotoImage(master=self.root,data=ICONS[key])
        self.icon_badge.configure(image=self.icon_badge.picture)
        self.icon_badge.place(x=round(6*self.studio.scale),rely=.5,anchor="w")
        field.configure(style="InspectIcon.TCombobox")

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
        pad.create_rectangle(2,2,w-3,h-3,outline="#334B60",fill="#192D40",width=2)
        pad.create_rectangle(5,5,w-6,h-6,outline="#293E50",fill="#162635")
        pad.create_line(w/2,5,w/2,h-5,fill="#385269")
        pad.create_line(5,h/2,w-5,h/2,fill="#385269")
        for key,(fx,fy) in ANCHORS.items():
            x,y=7+fx*(w-14),5+fy*(h-10)
            selected=key==self.vars["anchor"].get()
            if fx!=.5 and fy!=.5 and not selected:
                continue
            if selected:
                pad.create_rectangle(x-6,y-6,x+6,y+6,outline="#2E94D6",fill="#145885")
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
        scale=self.studio.scale
        density=2 if scale>=1.5 else 1
        style=self.studio.style
        if density not in self.skins:
            art={key[:-1]:tk.PhotoImage(master=self.root,data=data) for key,data in SKINS.items() if key.endswith(str(density))}
            self.skins[density]=art
            for key in ("active","idle","field","number","panel","badge"):
                el=f"Inspector{density}.{key}"
                border=(8*density,15*density) if key in ("active","idle") else (7*density,6*density)
                style.element_create(el,"image",art[key],border=border,padding=0,sticky="nswe")
            style.element_create(f"Inspector{density}.arrow","image",art["chevron"],sticky="")
        art=self.skins[density]
        px=max(11,round(12*scale))
        normal=("Inter",-px)
        bold=("Inter",-max(11,round(13*scale)),"bold")
        flat="#142231"
        # ------------------------=
        # FUNC: frame_layout
        # DESC: Place native text or field contents inside one sampled material with no extra border.
        # ------------------=
        def frame_layout(name,skin,children=()):
            opts={"sticky":"nswe"}
            if children:
                opts["children"]=children
            style.layout(name,[(f"Inspector{density}."+skin,opts)])
        frame_layout("InspectCard.TFrame","panel")
        for name,color in (("InspectBody.TFrame",flat),("InspectFlat.TFrame","#091522")):
            style.layout(name,[("Frame.fill",{"sticky":"nswe"})])
            style.configure(name,background=color,borderwidth=0,relief="flat")
        for name,skin in (("SelectedInspectorTab.TButton","active"),("InspectorTab.TButton","idle")):
            frame_layout(name,skin,[("Button.label",{"sticky":"nswe"})])
            style.configure(name,padding=0,font=normal,anchor="center",foreground="#EFF3FA")
        for name in ("InspectCaption.TLabel","InspectTitle.TLabel"):
            style.layout(name,[("Label.label",{"sticky":"nswe"})])
            style.configure(name,background=flat,foreground="#E2EAF1",font=bold if "Title" in name else normal)
        frame_layout("InspectBadge.TLabel","badge",[("Label.label",{"sticky":""})])
        frame_layout("InspectValue.TLabel","number",[("Label.label",{"sticky":""})])
        style.configure("InspectValue.TLabel",foreground="#EBF0F6",font=normal)
        for name,pad,skin in (("Inspect.TEntry",(5,0),"field"),("InspectFill.TEntry",(33,0,4,0),"field"),("InspectNumber.TEntry",(1,0),"number")):
            frame_layout(name,skin,[("Entry.padding",{"sticky":"nswe","children":[("Entry.textarea",{"sticky":"nswe"})]})])
            style.configure(name,padding=tuple(round(n*scale) for n in pad),foreground="#EFF3F7",insertcolor="white",fieldbackground="#101E2B")
        frame_layout("Inspect.TCombobox","field",[(f"Inspector{density}.arrow",{"side":"right","sticky":"ns"}),
                ("Combobox.padding",{"sticky":"nswe","children":[("Combobox.textarea",{"sticky":"nswe"})]})])
        style.configure("Inspect.TCombobox",padding=(round(5*scale),0),foreground="#EAF0F5",fieldbackground="#101E2B")
        style.map("Inspect.TCombobox",foreground=[("readonly","#EAF0F5")],fieldbackground=[("readonly","#101E2B")])
        style.layout("InspectIcon.TCombobox",style.layout("Inspect.TCombobox"))
        style.configure("InspectIcon.TCombobox",padding=(round(29*scale),0,1,0),foreground="#EAF0F5",fieldbackground="#101E2B")
        style.map("InspectIcon.TCombobox",foreground=[("readonly","#EAF0F5")])
        self.icon_changed()
        for field in (*self.views.values(),*self.nodes["margins"].winfo_children()):
            field.configure(font=normal)
        style.layout("InspectorGroup.TButton",[("Button.label",{"sticky":"w"})])
        style.configure("InspectorGroup.TButton",background=flat,foreground="#F3F5F8",padding=0,font=bold,anchor="w")
        for name,button in self.buttons.items():
            button.configure(style="SelectedInspectorTab.TButton" if name==self.tab else "InspectorTab.TButton",
                             image=art["spark"] if name=="AI" else "",compound="left")
        for key,w in self.nodes.items():
            if key.endswith(".caption") and w.winfo_class()=="TLabel":
                glyph=art.get("caption"+str(w.cget("text")))
                w.configure(image=glyph if glyph else "",anchor="w")
        for name,button in self.toggles.items():
            button.configure(style="InspectorGroup.TButton",compound="left",text="  "+name,
                             image=self.studio.tools.icon("Right") if name in self.closed else art["down"])

    # ------------------------=
    # FUNC: theme_changed
    # DESC: Refresh the displayed inherited fill while preserving an explicitly chosen color.
    # ------------------=
    def theme_changed(self,*args):
        color=PALETTES.get(self.vars["theme"].get(),"#26496A")
        if self.vars["fill"].get() in ("",getattr(self,"inherited_fill","")):
            self.vars["fill"].set(color)
        self.inherited_fill=color
        self.update_swatch()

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
            cursor+=29 if name in self.closed else original["height"]
            if name in self.closed:
                hidden.add(key+".body")
        shift["apply"]=cursor+12-self.frames["apply"][2]["y"]
        shift["snap"]=cursor+50-self.frames["snap"][2]["y"]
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
                frame["height"]=29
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
        self.type_title.configure(text=name or "Select a control")
        self.type_class.configure(text=f"UI.{kind}" if kind else "")
        self.badge.configure(image=self.studio.tools.icon(kind) if kind else "")
        design=dict(DEFAULT_STYLE,**((item or {}).get("design",{})))
        for k,var in self.vars.items():
            var.set(design[k] or PALETTES[design["theme"]] if k=="fill" else design[k])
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
        if spec["fill"]==PALETTES[spec["theme"]]:
            spec["fill"]=""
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

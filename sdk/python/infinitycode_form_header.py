"""Shared designer and standalone application header implementation."""

HEADER_SOURCE = '''# ------------------------=
# FUNC: form_header
# DESC: Creates the application menu and search rows and resolves authored callbacks on activation.
# ------------------=
def form_header(root, entries, caption, controls, actions, preview=False):
    import tkinter as tk
    from tkinter import ttk, messagebox

    # ------------------------=
    # FUNC: search
    # DESC: Focuses the first authored control matching its name or displayed text.
    # ------------------=
    def search(query):
        query=query.strip().casefold()
        if query:
            for name,widget in controls.items():
                label=str(widget.cget("text")) if "text" in widget.keys() else ""
                if query in name.casefold() or query in label.casefold():
                    widget.focus_set()
                    return
        root.bell()

    # ------------------------=
    # FUNC: invoke
    # DESC: Routes a chosen menu command to its application.
    # ------------------=
    def invoke(handler):
        if handler=="@search":
            header["search.field"].focus_set()
        elif preview:
            return
        elif handler=="@close":
            root.destroy()
        elif handler=="@about":
            messagebox.showinfo("About",root.title(),parent=root)
        else:
            actions[handler]()

    groups={}
    for menu,label,handler in entries:
        groups.setdefault(menu,[]).append((label,lambda handler=handler:invoke(handler)))
    try:
        from infinity_uikit import workspace_header
    except ImportError:
        bar=ttk.Frame(root,height=36)
        bar.pack(fill="x")
        bar.pack_propagate(False)
        for name,commands in groups.items():
            button=ttk.Menubutton(bar,text=name)
            popup=tk.Menu(button,tearoff=False)
            for label,callback in commands:
                popup.add_command(label=label,command=callback)
            button.configure(menu=popup)
            button.pack(side="right" if name=="Help" else "left")
        row=ttk.Frame(root,height=48)
        row.pack(fill="x")
        row.pack_propagate(False)
        ttk.Label(row,text=caption).pack(side="left",padx=8)
        entry=ttk.Entry(row)
        entry.pack(fill="x",expand=True,side="left",padx=8)
        entry.bind("<Return>",lambda event:search(entry.get()))
        header={"menu":bar,"search":row,"search.field":entry}
    else:
        header=workspace_header(root,groups.items(),caption,search)
    return header
'''
exec(HEADER_SOURCE)

BACKGROUND_SOURCE = '''# ------------------------=
# FUNC: form_background
# DESC: Fits the selected image to the client, coalescing repeated resize events.
# ------------------=
def form_background(parent, data):
    import tkinter as tk
    import math
    from fractions import Fraction
    label=tk.Label(parent,anchor="center",bg="#061428",borderwidth=0,highlightthickness=0)
    label.original=tk.PhotoImage(master=parent,data=data)
    label.image=label.original
    label.configure(image=label.image)
    label.pending=None
    label.geometry_key=None

    # ------------------------=
    # FUNC: fit
    # DESC: Scales and crops the center of the original image to cover the visible form.
    # ------------------=
    def fit():
        label.pending=None
        width,height=label.winfo_width(),label.winfo_height()
        if width<2 or height<2 or (width,height)==label.geometry_key:
            return
        label.geometry_key=(width,height)
        source=label.original
        ratio=max(width/source.width(),height/source.height())
        # An upward-rounded rational keeps coverage complete at arbitrary zoom.
        ratio=Fraction(math.ceil(ratio*8),8)
        numerator,denominator=ratio.numerator,ratio.denominator
        if numerator==denominator:
            label.image=source
        else:
            w=min(source.width(),math.ceil(width*denominator/numerator))
            h=min(source.height(),math.ceil(height*denominator/numerator))
            x,y=(source.width()-w)//2,(source.height()-h)//2
            image=tk.PhotoImage(master=parent,width=width,height=height)
            image.tk.call(str(image),"copy",str(source),"-from",x,y,x+w,y+h,
                          "-zoom",numerator,numerator,"-subsample",denominator,denominator)
            label.image=image
        label.configure(image=label.image)

    # ------------------------=
    # FUNC: schedule_fit
    # DESC: Fits the background after the current layout pass.
    # ------------------=
    def schedule_fit(event):
        if label.pending is None:
            label.pending=label.after_idle(fit)
    label.bind("<Configure>",schedule_fit)
    label.place(relwidth=1,relheight=1)
    label.lower()
    return label
'''
exec(BACKGROUND_SOURCE)

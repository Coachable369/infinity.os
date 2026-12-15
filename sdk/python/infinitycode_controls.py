"""Tool categories and portable constructors for the native designer and exported forms."""

GROUPS = {
    "Common": ("Label", "Button", "Entry", "Checkbutton", "Radiobutton", "Toggle", "Combobox", "List", "Image"),
    "Containers": ("Group", "Frame"),
    "Layout": ("Separator", "Sizegrip"),
    "Navigation": ("Tabs",),
    "Inputs": ("Slider", "Spinbox", "Text"),
    "Data & Views": ("Table", "Progress"),
    "Media": ("Animation",),
    "Charts": ("BarChart",),
    "Advanced": ("Canvas",),
}
LABELS = {"Checkbutton":"Checkbox", "Radiobutton":"Radio", "Combobox":"ComboBox",
          "BarChart":"Bar chart", "Sizegrip":"Resize grip", "Animation":"Animation"}
DEFAULTS = {"Combobox":"One|Two|Three", "List":"One|Two|Three", "Tabs":"First|Second",
            "Table":"Name|Value", "Image":"", "Animation":"", "BarChart":"4|7|3|6",
            "Slider":"50", "Spinbox":"0", "Progress":"60", "Toggle":"Off|On"}
TALL = {"Image", "Animation", "Tabs", "Group", "Frame", "List", "Table", "Canvas", "BarChart", "Text"}
# Keep the extended constructors portable: this fixed function is also emitted into
# standalone exports. Project text is passed as data and never evaluated.
FACTORY = '''# ------------------------=
# FUNC: build_control
# DESC: Creates a native control from its kind and editable content.
# ------------------=
def build_control(parent, kind, text):
    import tkinter as tk
    from tkinter import ttk
    values = text.split("|")
    if kind == "Toggle":
        value = tk.BooleanVar(parent, False)
        widget = ttk.Checkbutton(parent, variable=value, style="Toolbutton")
        widget.value = value
        labels = (values[0], values[-1])
        value.trace_add("write", lambda *_: widget.configure(text=labels[int(value.get())]))
        widget.configure(text=labels[0])
    elif kind == "List":
        widget = tk.Listbox(parent, exportselection=False)
        widget.insert("end", *values)
    elif kind in ("Image", "Animation"):
        widget = ttk.Label(parent, anchor="center")
        if text:
            try:
                widget.picture = tk.PhotoImage(master=parent, file=text)
            except tk.TclError:
                widget.configure(text="Image unavailable: " + text)
                return widget
        else:
            widget.picture = tk.PhotoImage(master=parent, width=40, height=28)
            widget.picture.put("#294861", to=(0,0,40,28))
            widget.picture.put("#95c8e1", to=(28,4,33,9))
            for x in range(40):
                ridge = min(22, 10 + abs(x-12), 15 + abs(x-29))
                widget.picture.put("#81b0ba", to=(x,ridge,x+1,28))
        widget.configure(image=widget.picture)
        if kind == "Animation":
            frames = [widget.picture]
            if text:
                for index in range(1, 120):
                    try:
                        frames.append(tk.PhotoImage(master=parent, file=text, format=f"gif -index {index}"))
                    except tk.TclError:
                        break
            else:
                for index in range(1, 8):
                    frame = widget.picture.copy()
                    frame.put("#e2f4ff", to=(index*4,4,index*4+3,7))
                    frames.append(frame)
            if len(frames) > 1:
                # ------------------------=
                # FUNC: advance
                # DESC: Advances the animated image while its widget exists.
                # ------------------=
                def advance(index=0):
                    widget.configure(image=frames[index])
                    widget.timer = widget.after(150, advance, (index+1) % len(frames))
                advance()
                widget.bind("<Destroy>", lambda event: widget.after_cancel(widget.timer))
    elif kind == "Tabs":
        widget = ttk.Notebook(parent)
        for title in values:
            widget.add(ttk.Frame(widget), text=title)
    elif kind == "Table":
        widget = ttk.Treeview(parent, columns=tuple(range(len(values))), show="headings")
        for index, title in enumerate(values):
            widget.heading(str(index), text=title)
            widget.column(str(index), width=70, minwidth=20)
    elif kind in ("Progress", "Slider", "Spinbox"):
        value = min(100, max(0, float(text or 0)))
        if kind == "Progress":
            widget = ttk.Progressbar(parent, maximum=100, value=value)
        elif kind == "Slider":
            widget = ttk.Scale(parent, from_=0, to=100, value=value)
        else:
            widget = ttk.Spinbox(parent, from_=0, to=100)
            widget.set(str(value))
    elif kind == "Text":
        widget = tk.Text(parent, wrap="word", undo=True)
        widget.insert("1.0", text)
    elif kind == "Canvas" or kind == "BarChart":
        widget = tk.Canvas(parent, background="#132536", highlightthickness=0)
        if kind == "BarChart":
            data = [max(0, float(number)) for number in values]
            # ------------------------=
            # FUNC: draw
            # DESC: Reflows chart bars to fit the current canvas.
            # ------------------=
            def draw(event):
                widget.delete("bars")
                step = event.width / len(data)
                for index, value in enumerate(data):
                    height = (event.height-4) * value / (max(data) or 1)
                    widget.create_rectangle(index*step+2, event.height-height,
                        (index+1)*step-2, event.height, fill="#559ce3", outline="", tags="bars")
            widget.bind("<Configure>", draw)
    elif kind == "Group":
        widget = ttk.LabelFrame(parent, text=text)
    elif kind == "Frame":
        widget = ttk.Frame(parent, relief="groove", borderwidth=1)
    elif kind == "Sizegrip":
        widget = ttk.Sizegrip(parent)
    elif kind == "Separator":
        widget = ttk.Separator(parent, orient="horizontal")
    else:
        raise ValueError("Unknown toolbox control")
    return widget
'''
exec(FACTORY)

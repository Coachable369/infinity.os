"""Versioned InfinityCode projects and deterministic native Tk source export."""
import copy
import json
import keyword
from infinitycode_canvas_art import BACKGROUNDS
from infinitycode_style import validate_style, placement, style_control, STYLE_SOURCE, PALETTES, ICONS

from infinitycode_controls import GROUPS, DEFAULTS, TALL, FACTORY, build_control

CLASSIC_KINDS = ("Label", "Button", "Entry", "Checkbutton", "Radiobutton", "Combobox")
KINDS = tuple(kind for group in GROUPS.values() for kind in group)
WIDTH, HEIGHT = 640, 420
THEME = dict(background="#101B3A", foreground="#FFFFFF", font=("Inter", 11),
             fieldbackground="#090F26", bordercolor="#86C7FF", lightcolor="#1A2E63", darkcolor="#090F26")

# ------------------------=
# FUNC: form_size
# DESC: Resolves the shared design and runtime dimensions for the selected form.
# ------------------=
def form_size(project):
    default = (360, 200) if project.get("form_type") == "widget" else (WIDTH, HEIGHT)
    size = project.get("width", default[0]), project.get("height", default[1])
    if any(type(n) is not int or not 64 <= n <= 4096 for n in size):
        raise ValueError("Form dimensions must be between 64 and 4096 pixels")
    return size


# ------------------------=
# FUNC: counter_widget
# DESC: Supplies an editable widget with state and two connected Python event methods.
# ------------------=
def counter_widget():
    elements = [
        dict(id="title", kind="Label", text="Session counter", x=20, y=16, width=300, height=32),
        dict(id="count", kind="Label", text="0", x=20, y=58, width=300, height=42),
        dict(id="add", kind="Button", text="Add one", handler="increment", x=20, y=126, width=148, height=40),
        dict(id="reset", kind="Button", text="Reset", handler="reset_count", x=184, y=126, width=148, height=40),
    ]
    return {"version": 1, "form_type": "widget", "elements": elements, "source": "",
            "methods": """total = 0

# ------------------------=
# FUNC: increment
# DESC: Adds one to the displayed count.
# ------------------=
def increment():
    global total
    total += 1
    controls['count'].configure(text=str(total))

# ------------------------=
# FUNC: reset_count
# DESC: Resets the counter and its label together.
# ------------------=
def reset_count():
    global total
    total = 0
    controls['count'].configure(text='0')
"""}


DEFAULT_MENUS = [["File","Close","@close"],["Edit","Find","@search"],["Help","About","@about"]]

# ------------------------=
# FUNC: application_form
# DESC: Starts a blank application with the standard native workspace header.
# ------------------=
def application_form():
    return dict(version=1, title="My Application",material="sapphire-wave", menus=copy.deepcopy(DEFAULT_MENUS),
                search_label="Find in application",elements=[],source="",methods="")

# ------------------------=
# FUNC: background_data
# DESC: Resolves a project's embedded artwork independently of the original file path.
# ------------------=
def background_data(project):
    material = project.get("material")
    return project.get("background_image","") if material=="custom" else BACKGROUNDS.get(material,"")

# ------------------------=
# FUNC: configure_workspace_bounds
# DESC: Fits initial and minimum client bounds to the native window manager's available work area.
# ------------------=
def configure_workspace_bounds(root):
    maximum_width, maximum_height = root.maxsize()
    scale=2 if root.winfo_screenwidth()>=2560 and root.winfo_screenheight()>=1440 else 1
    width, height = min(1360*scale,maximum_width,root.winfo_screenwidth()-32), min(840*scale,maximum_height,root.winfo_screenheight()-108)
    root.minsize(min(800, width), min(560, height))
    root.geometry(f"{width}x{height}")

# ------------------------=
# FUNC: configure_theme
# DESC: Uses identical widget styling in the designer and exported native Tk application.
# ------------------=
def configure_theme(root):
    from tkinter import ttk
    style = ttk.Style(root)
    style.theme_use("clam")
    style.configure(".", **THEME)
    style.map("TButton", background=[("active", "#1A2E63"), ("pressed", "#3E6FFF")])
    return style

# ------------------------=
# FUNC: validate
# DESC: Validates bounded project data before it changes the designer or becomes Python.
# ------------------=
def validate(project):
    if not isinstance(project, dict) or project.get("version") != 1:
        raise ValueError("Unsupported project version")
    if project.get("form_type", "application") not in ("application", "widget"):
        raise ValueError("Unknown form type")
    width, height = form_size(project)
    if "title" in project and (not isinstance(project["title"],str) or not 1 <= len(project["title"].strip()) <= 96):
        raise ValueError("Choose a title of 1 to 96 characters")
    if project.get("material","plain") not in (*BACKGROUNDS,"custom","plain"):
        raise ValueError("Unknown background")
    if project.get("material")=="custom" and (not isinstance(project.get("background_image"),str) or not 1<=len(project["background_image"])<=1048576):
        raise ValueError("Choose a smaller background image")
    if "menus" in project:
        menus=project["menus"]
        if not isinstance(menus,list) or len(menus)>32:
            raise ValueError("Use up to 32 menu commands")
        for entry in menus:
            if not isinstance(entry,list) or len(entry)!=3 or any(not isinstance(part,str) or not 1<=len(part.strip())<=64 for part in entry):
                raise ValueError("Each menu item needs a menu, command label and handler")
            if entry[2] not in ("@close","@about","@search") and (not entry[2].isidentifier() or keyword.iskeyword(entry[2])):
                raise ValueError("Choose a valid menu handler")
        if not isinstance(project.get("search_label"),str) or not 1<=len(project["search_label"].strip())<=64:
            raise ValueError("Use a search label of 1 to 64 characters")
    items = project.get("elements")
    if not isinstance(items, list) or len(items) > 96:
        raise ValueError("A project supports at most 96 controls")
    identifiers = set()
    containers = {}
    for item in items:
        if not isinstance(item, dict) or item.get("kind") not in KINDS:
            raise ValueError("Unknown control type")
        identifier = item.get("id")
        if not isinstance(identifier, str) or not identifier.isidentifier() or keyword.iskeyword(identifier) or identifier in identifiers:
            raise ValueError("Control identifiers must be unique Python identifiers")
        identifiers.add(identifier)
        for key in ("x", "y", "width", "height"):
            if type(item.get(key)) is not int:
                raise ValueError("Geometry must use integer pixels")
        parent = item.get("parent")
        if parent is not None and (not isinstance(parent,str) or parent not in containers):
            raise ValueError("Choose an existing parent container")
        area_w, area_h = containers[parent] if parent else (width,height)
        if item["kind"] in ("Frame","Group"):
            containers[identifier] = (item["width"],item["height"])
        if not (0 <= item["x"] <= area_w - 20 and 0 <= item["y"] <= area_h - 20
                and 20 <= item["width"] <= area_w - item["x"]
                and 20 <= item["height"] <= area_h - item["y"]):
            raise ValueError("Controls must fit inside the design surface")
        if not isinstance(item.get("text"), str) or len(item["text"]) > 256:
            raise ValueError("Control text is limited to 256 characters")
        if item["kind"] in ("Progress", "Slider", "Spinbox", "BarChart"):
            import math
            parts = item["text"].split("|") if item["kind"] == "BarChart" else [item["text"] or "0"]
            try:
                numbers = [float(part) for part in parts]
            except ValueError:
                raise ValueError("Enter numeric values. Separate chart values with |.") from None
            if any(not math.isfinite(number) or number < 0 for number in numbers):
                raise ValueError("Use finite, nonnegative values")
        if "design" in item:
            validate_style(item)
        handler = item.get("handler", "")
        if not isinstance(handler, str) or (handler and
                (not handler.isidentifier() or keyword.iskeyword(handler) or item["kind"] == "Label")):
            raise ValueError("Choose a valid method name for an interactive control")
    if not isinstance(project.get("source", ""), str) or len(project.get("source", "")) > 1179648:
        raise ValueError("Python source is too large")
    methods = project.get("methods", "")
    if not isinstance(methods, str) or len(methods) > 131072:
        raise ValueError("Method source is too large")
    return copy.deepcopy(project)

# ------------------------=
# FUNC: make_widget
# DESC: Creates the same real native Tk control used in the designer and standalone export.
# ------------------=
def make_widget(parent, item):
    from tkinter import ttk
    if item["kind"] not in CLASSIC_KINDS:
        widget = build_control(parent, item["kind"], item["text"])
    elif item["kind"] == "Entry":
        widget = ttk.Entry(parent)
        widget.insert(0, item["text"])
    elif item["kind"] == "Combobox":
        widget = ttk.Combobox(parent, values=item["text"].split("|"), state="readonly")
        if item["text"]:
            widget.current(0)
    else:
        widget = getattr(ttk,item["kind"])(parent, text=item["text"])
    if "design" in item:
        spec=validate_style(item)
        style_control(widget,spec,spec["fill"] or PALETTES[spec["theme"]],ICONS[spec["icon"]])
    widget.place(**{key: item[key] for key in ("x", "y", "width", "height")})
    return widget

# ------------------------=
# FUNC: export_source
# DESC: Produces ordinary Python with safely quoted properties and stable named controls for user event handlers.
# ------------------=
def export_source(project):
    project = validate(project)
    elements = project["elements"]
    methods = project.get("methods", "")
    import ast
    tree = ast.parse(methods)
    functions = {node.name: node for node in tree.body if isinstance(node, ast.FunctionDef)}
    for item in elements:
        handler = item.get("handler")
        if handler:
            if handler not in functions:
                raise ValueError("Define the connected method: " + handler)
            arguments = functions[handler].args
            if len(arguments.posonlyargs) + len(arguments.args) > len(arguments.defaults) or any(
                    default is None for default in arguments.kw_defaults):
                raise ValueError("Connected methods must be callable without arguments: " + handler)
    width, height = form_size(project)
    title = project.get("title") or ("Infinity widget" if project.get("form_type") == "widget" else "My Infinity app")
    lines = ["import tkinter as tk", "from tkinter import ttk", "",
             "root = tk.Tk()", f"root.title({title!r})",
             f"root.geometry('{width}x{height}')", "root.configure(background='#090F26')",
             "style = ttk.Style(root)", "style.theme_use('clam')",
             f"style.configure('.', **{THEME!r})",
             "style.map('TButton', background=[('active', '#1A2E63'), ('pressed', '#3E6FFF')])", "controls = {}"]
    if project.get("form_type") == "widget":
        lines[3] = "root = tk.Tk(className='InfinityWidget')"
        lines.extend(["from infinity_widget import attach", "widget_host = attach(root, __file__)"])
    content = "root"
    if "menus" in project:
        for _,_,handler in project["menus"]:
            if not handler.startswith("@") and (handler not in functions or
                    len(functions[handler].args.posonlyargs)+len(functions[handler].args.args)>len(functions[handler].args.defaults)
                    or None in functions[handler].args.kw_defaults):
                raise ValueError("Define a no-argument menu method: "+handler)
        from infinitycode_form_header import HEADER_SOURCE
        lines.extend([HEADER_SOURCE, "actions = globals()",
                      f"header = form_header(root, {project['menus']!r}, {project['search_label']!r}, controls, actions)",
                      f"root.geometry('{width}x{height+84}')",
                      "content = tk.Frame(root, bg='#091522', borderwidth=0)",
                      "content.pack(fill='both',expand=True)"])
        content = "content"
    artwork=background_data(project)
    if artwork:
        from infinitycode_form_header import BACKGROUND_SOURCE
        lines.extend([BACKGROUND_SOURCE,f"background = form_background({content}, {artwork!r})"])
    if any(item["kind"] not in CLASSIC_KINDS for item in elements):
        lines.append(FACTORY)
    if any("design" in item for item in elements):
        lines.append(STYLE_SOURCE)
    for item in elements:
        name = repr(item["id"])
        kind = item["kind"]
        parent = f"controls[{item['parent']!r}]" if item.get("parent") else content
        args = ("values=" + repr(item["text"].split("|")) + ", state='readonly'") if kind == "Combobox" else (
            "" if kind == "Entry" else "text=" + repr(item["text"]))
        if kind not in CLASSIC_KINDS:
            lines.append(f"controls[{name}] = build_control({parent}, {kind!r}, {item['text']!r})")
        else:
            lines.append(f"controls[{name}] = ttk.{kind}({parent}{', ' if args else ''}{args})")
        if kind == "Entry":
            lines.append(f"controls[{name}].insert(0, {item['text']!r})")
        elif kind == "Combobox" and item["text"]:
            lines.append(f"controls[{name}].current(0)")
        geometry = ", ".join(f"{key}={item[key]}" for key in ("x", "y", "width", "height"))
        if item.get("parent"):
            geometry += ", bordermode='ignore'"
        elif project.get("form_type") == "widget":
            geometry = f"relx={item['x']/width!r}, relwidth={item['width']/width!r}, y={item['y']}, height={item['height']}"
        if "design" in item:
            spec=validate_style(item)
            lines.append(f"style_control(controls[{name}], {spec!r}, {(spec['fill'] or PALETTES[spec['theme']])!r}, {ICONS[spec['icon']]!r})")
            container=next((p for p in elements if p["id"]==item.get("parent")),None)
            size=(container["width"],container["height"]) if container else (width,height)
            placed=placement(item,size)
            if container:
                placed["bordermode"]="ignore"
            geometry="**"+repr(placed)
        lines.append(f"controls[{name}].place({geometry})")
    lines += ["", methods, ""]
    for item in elements:
        handler = item.get("handler")
        if not handler:
            continue
        name = repr(item["id"])
        if item["kind"] in ("Button", "Checkbutton", "Radiobutton", "Toggle"):
            lines.append(f"controls[{name}].configure(command={handler})")
        else:
            event = {"Entry":"<Return>", "Spinbox":"<Return>", "List":"<<ListboxSelect>>",
                     "Combobox":"<<ComboboxSelected>>", "Tabs":"<<NotebookTabChanged>>",
                     "Table":"<<TreeviewSelect>>"}.get(item["kind"], "<ButtonRelease-1>")
            lines.append(f"controls[{name}].bind({event!r}, lambda event: {handler}())")
    lines += ["root.mainloop()", ""]
    return "\n".join(lines)

class Project:
    # ------------------------=
    # FUNC: __init__
    # DESC: Starts an empty bounded project and undo history.
    # ------------------=
    def __init__(self):
        self.data = {"version": 1, "elements": [], "source": "", "methods": ""}
        self.undo_stack, self.redo_stack = [], []

    # ------------------------=
    # FUNC: replace
    # DESC: Commits one validated transaction and preserves undo without accepting malformed loaded data.
    # ------------------=
    def replace(self, value):
        value = validate(value)
        if value == self.data:
            return
        self.undo_stack = (self.undo_stack + [copy.deepcopy(self.data)])[-50:]
        self.redo_stack.clear()
        self.data = value

    # ------------------------=
    # FUNC: add
    # DESC: Adds a uniquely named native control within the visible design surface.
    # ------------------=
    def add(self, kind, x=20, y=20, parent=None):
        value = copy.deepcopy(self.data)
        names = {item["id"] for item in value["elements"]}
        number = 1
        while kind.lower() + str(number) in names:
            number += 1
        identifier = kind.lower() + str(number)
        width, height = form_size(value)
        if parent is not None:
            container = next(item for item in value["elements"] if item["id"] == parent)
            width,height = container["width"],container["height"]
        control_width = min(160, width)
        control_height = min(100 if kind in TALL else 40, height)
        value["elements"].append(dict(id=identifier, kind=kind, x=max(0,min(x,width-control_width)), y=max(0,min(y,height-control_height)),
            width=control_width, height=control_height, text=DEFAULTS.get(kind, kind)))
        if parent is not None:
            value["elements"][-1]["parent"] = parent
        self.replace(value)
        return identifier

    # ------------------------=
    # FUNC: history
    # DESC: Restores an undo or redo snapshot without discarding the opposite history.
    # ------------------=
    def history(self, redo=False):
        origin, target = (self.redo_stack, self.undo_stack) if redo else (self.undo_stack, self.redo_stack)
        if origin:
            target.append(copy.deepcopy(self.data))
            self.data = origin.pop()
            return True
        return False

    # ------------------------=
    # FUNC: load
    # DESC: Loads bounded UTF-8 JSON and validates it before replacing the current project.
    # ------------------=
    def load(self, path):
        with open(path, encoding="utf-8") as stream:
            body = stream.read(3145729)
        if len(body) > 3145728:
            raise ValueError("Project file is too large")
        if str(path).lower().endswith((".json", ".icproj")):
            value = json.loads(body)
        else:
            import yaml
            try:
                value = yaml.safe_load(body)
            except yaml.YAMLError as error:
                raise ValueError(f"Invalid project YAML: {error}") from error
        self.replace(value)

    # ------------------------=
    # FUNC: save
    # DESC: Atomically saves validated project data in the application's granted namespace.
    # ------------------=
    def save(self, path):
        import os
        value = validate(self.data)
        with open(path + ".tmp", "w", encoding="utf-8") as stream:
            if str(path).lower().endswith((".json", ".icproj")):
                json.dump(value, stream, ensure_ascii=False, indent=2)
            else:
                import yaml
                yaml.safe_dump(value, stream, allow_unicode=True, sort_keys=False)
        os.replace(path + ".tmp", path)

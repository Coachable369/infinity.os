"""Studio bindings for existing native Python application widgets.

The application owns widgets and callbacks. A scene never executes code or creates
controls. Invalid documents leave the application's factory layout untouched.
"""
import json

MAX_BYTES = 4 * 1024 * 1024


# ------------------------=
# FUNC: load
# DESC: Validates a bounded registered screen before any live widget is repositioned.
# ------------------=
def load(app_id, screen_id, bindings, path='/System/app-screens.json', migrate=None):
    with open(path, 'r') as stream:
        raw = stream.read(MAX_BYTES + 1)
    if len(raw.encode('utf-8')) > MAX_BYTES:
        raise ValueError('Screen document exceeds its size limit')
    document = json.loads(raw)
    if type(document) is not dict or document.get('version') != 1:
        raise ValueError('Unsupported screen document')
    catalog = document.get('apps')
    if type(catalog) is not list or any(type(app) is not dict for app in catalog):
        raise ValueError('Invalid application catalog')
    apps = [app for app in catalog if app.get('id') == app_id]
    if len(apps) != 1:
        raise ValueError('Application screen registration is missing or duplicated')
    catalog = apps[0].get('screens')
    if type(catalog) is not list or any(type(screen) is not dict for screen in catalog):
        raise ValueError('Invalid screen catalog')
    screens = [screen for screen in catalog if screen.get('id') == screen_id]
    if len(screens) != 1:
        raise ValueError('Screen registration is missing or duplicated')
    screen = screens[0]
    if migrate:
        migrate(screen)
    for key in ('width', 'height'):
        if type(screen.get(key)) is not int or not 1 <= screen[key] <= 16384:
            raise ValueError('Invalid screen dimensions')
    records = {}

    # ------------------------=
    # FUNC: visit
    # DESC: Validates hierarchy and geometry against the application's immutable widget registry.
    # ------------------=
    def visit(elements, parent, width, height, depth):
        if type(elements) is not list or depth > 8:
            raise ValueError('Invalid screen hierarchy')
        for item in elements:
            if type(item) is not dict:
                raise ValueError('Invalid screen element')
            key = item.get('id')
            if type(key) is not str or key in records or key not in bindings or len(records) >= 512:
                raise ValueError('Unknown or duplicate screen binding')
            expected_parent, expected_kind = bindings[key]
            if parent != expected_parent or item.get('kind') != expected_kind:
                raise ValueError('Screen binding hierarchy or type changed')
            frame = item.get('frame', {})
            if type(frame) is not dict or any(type(frame.get(k)) is not int for k in ('x', 'y', 'width', 'height')):
                raise ValueError('Invalid element geometry')
            x, y, w, h = (frame[k] for k in ('x', 'y', 'width', 'height'))
            if x < 0 or y < 0 or w < 1 or h < 1 or x + w > width or y + h > height:
                raise ValueError('Element exceeds its authored parent')
            anchors = item.get('anchors', [])
            if (type(anchors) is not list or any(type(a) is not str for a in anchors)
                    or len(set(anchors)) != len(anchors)
                    or not set(anchors).issubset({'left', 'right', 'top', 'bottom'})):
                raise ValueError('Invalid element anchors')
            appearance = item.get('appearance', {})
            if (type(appearance) is not dict or set(appearance) - {'caption', 'family', 'pixels', 'surface'}
                    or (appearance and expected_kind not in ('button', 'label', 'field'))
                    or ('caption' in appearance and (expected_kind == 'field' or type(appearance['caption']) is not str
                        or len(appearance['caption'].encode('utf-8')) > 512))
                    or ('family' in appearance and appearance['family'] not in ('Inter', 'IBM Plex Mono'))
                    or ('pixels' in appearance and (type(appearance['pixels']) is not int
                        or not 12 <= appearance['pixels'] <= 48))
                    or ('surface' in appearance and appearance['surface'] not in (('primary', 'secondary')
                        if expected_kind == 'button' or (expected_kind == 'field' and key != 'inspector.editor') else ('canvas', 'panel', 'raised')))):
                raise ValueError('Invalid control appearance')
            records[key] = (parent, width, height, frame.copy(), tuple(anchors), appearance)
            visit(item.get('children', []), key, w, h, depth + 1)

    visit(screen.get('elements'), None, screen['width'], screen['height'], 0)
    if set(records) != set(bindings):
        raise ValueError('Required screen bindings are missing')
    return records


# ------------------------=
# FUNC: resolve
# DESC: Resolves fixed-size and stretched anchors using the native ISC1 clipping contract.
# ------------------=
def resolve(record, width, height, scale=1):
    if width < 1 or height < 1:
        return None
    _, base_width, base_height, frame, anchors = record[:5]
    scale = max(.5, min(8, scale))
    x, y, w, h = (round(frame[k] * scale) for k in ('x', 'y', 'width', 'height'))
    if 'right' in anchors:
        if 'left' in anchors:
            w += width - round(base_width * scale)
        else:
            x += width - round(base_width * scale)
    if 'bottom' in anchors:
        if 'top' in anchors:
            h += height - round(base_height * scale)
        else:
            y += height - round(base_height * scale)
    x, y = max(0, min(x, width - 1)), max(0, min(y, height - 1))
    return dict(x=x, y=y, width=max(1, min(w, width-x)), height=max(1, min(h, height-y)))


class ScreenBindings:
    # ------------------------=
    # FUNC: __init__
    # DESC: Attaches a validated scene to real widgets without replacing actions, fonts or materials.
    # ------------------=
    def __init__(self, root, records, widgets, scale=1):
        if set(records) != set(widgets):
            raise ValueError('Live widgets do not match screen bindings')
        for key, record in records.items():
            parent = root if record[0] is None else widgets[record[0]]
            if widgets[key].master is not parent:
                raise ValueError('Live widget parent does not match screen binding')
            if widgets[key].winfo_manager() == 'notebook' and parent.winfo_class() == 'TNotebook':
                continue
            if widgets[key].winfo_manager() not in ('', 'place', 'pack', 'grid'):
                raise ValueError('Screen contains an unsupported geometry manager')
            if record[5]:
                widget = widgets[key]
                if widget.winfo_class() not in ('TButton', 'TMenubutton', 'Label', 'TLabel', 'TEntry', 'TCombobox', 'Text'):
                    raise ValueError('Unsupported control appearance')
                if 'caption' in record[5] and str(widget.cget('textvariable')):
                    raise ValueError('Cannot replace live application data with a caption')
        self.appearance_defaults = []
        for key, widget in widgets.items():
            appearance = records[key][5]
            if appearance:
                if widget.winfo_class() in ('TButton', 'TMenubutton'):
                    self.apply_button(widget, appearance)
                elif widget.winfo_class() in ('TEntry', 'TCombobox'):
                    self.apply_entry(widget, appearance)
                else:
                    self.apply_label(widget, appearance)
        self.root, self.records, self.widgets, self.scale = root, records, widgets, scale
        self.parent_scales = {}
        self.pending = None
        self.closed = False
        self.last = {}
        self.hidden = set()
        self.native_pages = {key for key, widget in widgets.items() if widget.winfo_manager() == 'notebook'}
        self.page_bindings = [(widgets[key], widgets[key].bind('<Configure>', self.schedule, add='+'))
                              for key in self.native_pages]
        self.configure_binding = root.bind('<Configure>', self.schedule, add='+')
        self.destroy_binding = root.bind('<Destroy>', self.destroy, add='+')
        for widget in widgets.values():
            manager = widget.winfo_manager()
            if manager == 'pack':
                widget.pack_forget()
            elif manager == 'grid':
                widget.grid_forget()
        self.schedule()

    # ------------------------=
    # FUNC: apply_button
    # DESC: Inherits the selected UIKit artwork and state maps while scoping typography to one button.
    # ------------------=
    def apply_button(self, widget, appearance):
        from tkinter import font, ttk
        style = ttk.Style(widget)
        original = str(widget.cget('style'))
        base = {'primary': 'Accent.TButton', 'secondary': 'TButton'}.get(
            appearance.get('surface'), original or 'TButton')
        if widget.winfo_class() == 'TMenubutton':
            menu_base = original or 'TMenubutton'
            if 'surface' in appearance:
                element, config = style.layout(base)[0]
                base = 'Scene' + appearance['surface'].capitalize() + '.' + menu_base
                style.layout(base, [(element, dict(config, children=style.layout(menu_base)))])
            else:
                base = menu_base
        self.appearance_defaults.append((widget, dict(style=original, text=str(widget.cget('text')))))
        if 'pixels' in appearance or 'family' in appearance:
            inherited = style.lookup(base, 'font') or 'TkDefaultFont'
            resolved = font.Font(root=widget, font=inherited)
            family = appearance.get('family', resolved.cget('family'))
            key = 'Scene%s_%s.%s' % (family.replace(' ', '_'), appearance.get('pixels', 0), base)
            resolved.configure(family=family)
            if 'pixels' in appearance:
                resolved.configure(size=-appearance['pixels'])
            style.configure(key, font=(family, resolved.cget('size'), resolved.cget('weight'), resolved.cget('slant')))
            base = key
        widget.configure(style=base)
        if 'caption' in appearance:
            widget.configure(text=appearance['caption'])

    # ------------------------=
    # FUNC: apply_entry
    # DESC: Changes the UIKit field skin and font while retaining the native editor, arrow and bound value.
    # ------------------=
    def apply_entry(self, widget, appearance):
        from tkinter import font, ttk
        style = ttk.Style(widget)
        original = str(widget.cget('style'))
        base = original or widget.winfo_class()
        options = {}
        if 'surface' in appearance:
            layout = style.layout(base)
            element, children = layout[0]
            if element.endswith('.Field'):
                skin = element.rsplit('.', 1)[0] + '.' + appearance['surface'].capitalize()
                name = 'Scene' + skin + '.' + base
                style.layout(name, [(skin, children)] + layout[1:])
                options['style'] = name
        if 'family' in appearance or 'pixels' in appearance:
            inherited = font.Font(root=widget, font=widget.cget('font') or 'TkTextFont')
            options['font'] = (appearance.get('family', inherited.cget('family')),
                               -appearance['pixels'] if 'pixels' in appearance else inherited.cget('size'),
                               inherited.cget('weight'), inherited.cget('slant'))
        self.appearance_defaults.append((widget, {key: widget.cget(key) for key in options}))
        widget.configure(**options)

    # ------------------------=
    # FUNC: apply_label
    # DESC: Applies UIKit typography and palette tokens without replacing a live label's variable.
    # ------------------=
    def apply_label(self, widget, appearance):
        from tkinter import font, ttk
        from infinity_uikit_artwork import COLORS
        options = {}
        if 'caption' in appearance:
            options['text'] = appearance['caption']
        if 'surface' in appearance:
            options['background'] = COLORS[appearance['surface']]
        if 'pixels' in appearance or 'family' in appearance:
            inherited = widget.cget('font') or ttk.Style(widget).lookup('TLabel', 'font') or 'TkDefaultFont'
            resolved = font.Font(root=widget, font=inherited)
            size = -appearance['pixels'] if 'pixels' in appearance else resolved.cget('size')
            options['font'] = (appearance.get('family', resolved.cget('family')), size,
                               resolved.cget('weight'), resolved.cget('slant'))
        self.appearance_defaults.append((widget, {key: widget.cget(key) for key in options}))
        widget.configure(**options)

    # ------------------------=
    # FUNC: schedule
    # DESC: Coalesces resize events so a scene has at most one pending layout operation.
    # ------------------=
    def schedule(self, event=None):
        if not self.closed and self.pending is None and (event is None or event.widget is self.root or any(
                event.widget is widget for widget, _ in self.page_bindings)):
            self.pending = self.root.after_idle(self.layout)

    # ------------------------=
    # FUNC: layout
    # DESC: Places parents before children and skips unchanged geometry to prevent configure loops.
    # ------------------=
    def layout(self):
        self.pending = None
        if self.closed:
            return
        dimensions = {None: (self.root.winfo_width(), self.root.winfo_height())}
        for key, record in self.records.items():
            if key in self.hidden:
                if key in self.last:
                    self.widgets[key].place_forget()
                    del self.last[key]
                dimensions[key] = (0, 0)
                continue
            if key in self.native_pages:
                page = self.widgets[key]
                dimensions[key] = (page.winfo_width(), page.winfo_height())
                continue
            size = dimensions[record[0]]
            rect = resolve(record, *size, self.parent_scales.get(record[0], self.scale))
            if rect is None:
                dimensions[key] = (0, 0)
                continue
            dimensions[key] = (rect['width'], rect['height'])
            if self.last.get(key) != rect:
                self.widgets[key].place(bordermode="ignore", **rect)
                self.last[key] = rect

    # ------------------------=
    # FUNC: destroy
    # DESC: Cancels outstanding layout work when the application's root is destroyed.
    # ------------------=
    def destroy(self, event):
        if event.widget is self.root:
            self.close()

    # ------------------------=
    # FUNC: close
    # DESC: Releases only this adapter's callbacks and leaves application event handlers intact.
    # ------------------=
    def close(self):
        if self.closed:
            return
        self.closed = True
        for widget, defaults in self.appearance_defaults:
            if widget.winfo_exists():
                widget.configure(**defaults)
        if self.pending is not None:
            self.root.after_cancel(self.pending)
            self.pending = None
        for page, binding in self.page_bindings:
            if page.winfo_exists():
                page.unbind('<Configure>', binding)
        self.root.unbind('<Configure>', self.configure_binding)
        self.root.unbind('<Destroy>', self.destroy_binding)

# ------------------------=
# FUNC: bind_document
# DESC: Applies Studio geometry inside a scrollable canvas document while retaining its native viewport and callbacks.
# ------------------=
def bind_document(app, screen, path, canvas, item, document, widgets):
    parents = {widget: key for key, widget in widgets.items()}
    kinds = {'TLabel': 'label', 'TEntry': 'field', 'TButton': 'button', 'TCheckbutton': 'button',
             'Listbox': 'table'}
    registry = {key: (parents.get(widget.master), kinds.get(widget.winfo_class(), 'panel'))
                for key, widget in widgets.items()}
    try:
        records = load(app, screen, registry, path)
    except (OSError, ValueError):
        return None
    height = next(record[2] for record in records.values() if record[0] is None)
    canvas.itemconfigure(item, height=height)
    scene = ScreenBindings(document, records, widgets)
    scene.document_item = item
    scene.document_height = height
    return scene

# ------------------------=
# FUNC: zoom_document
# DESC: Keeps authored document coordinates and its scrolling extent at the same zoom.
# ------------------=
def zoom_document(scene, scale):
    if scene is not None:
        scene.scale = scale
        scene.root.master.itemconfigure(scene.document_item, height=round(scene.document_height * scale))
        scene.schedule()

"""Behavioral project/export checks; optional actual Tk interaction checks."""
import copy
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch, MagicMock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "sdk/python"))
from infinitycode_model import Project, CLASSIC_KINDS, KINDS, WIDTH, validate, export_source, configure_workspace_bounds


class ProjectTests(unittest.TestCase):
    # ------------------------=
    # FUNC: test_sdk_projects
    # DESC: Loads every bundled form, compiles its generated application and checks a saved copy.
    # ------------------=
    def test_sdk_projects(self):
        paths = sorted((ROOT / "sdk/projects/examples").glob("*.icproj"))
        self.assertEqual(len(paths), 3)
        with tempfile.TemporaryDirectory() as directory:
            for path in paths:
                model = Project()
                model.load(path)
                compile(export_source(model.data), str(path), "exec")
                copy_path = str(Path(directory) / path.name)
                model.save(copy_path)
                restored = Project()
                restored.load(copy_path)
                self.assertEqual(model.data, restored.data)

    # ------------------------=
    # FUNC: test_shared_picker
    # DESC: Exercises filtered navigation, icon decoding, selection, and save confirmation.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "requires Tk")
    def test_shared_picker(self):
        import tkinter as tk
        from infinity_file_dialog import FilePanel
        from infinity_file_icons import ART
        root = tk.Tk()
        self.addCleanup(root.destroy)
        for icons in ART.values():
            for data in icons.values():
                image = tk.PhotoImage(master=root, data=data)
                self.assertEqual((image.width(), image.height()), (24, 24))
        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory) / "sample.icproj"
            target.touch()
            (Path(directory) / "other.txt").touch()
            options = dict(initialdir=directory, filetypes=[("Projects", "*.icproj")])
            panel = FilePanel(root, **options)
            self.assertEqual(panel.files.get_children(), (str(target),))
            panel.files.selection_set(str(target))
            panel.accept()
            self.assertEqual(panel.result, str(target))
            panel = FilePanel(root, True, defaultextension=".icproj", **options)
            panel.name.set("sample")
            with patch("tkinter.messagebox.askyesno", return_value=False):
                panel.accept()
            self.assertTrue(panel.window.winfo_exists())
            panel.name.set("saved")
            panel.accept()
            self.assertEqual(panel.result, str(Path(directory) / "saved.icproj"))

    # ------------------------=
    # FUNC: test_project_file_menu
    # DESC: Exercises the real File menu, independent saved copies, and cancellation.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "requires Tk")
    def test_project_file_menu(self):
        import tkinter as tk
        from infinitycode import Studio
        root = tk.Tk()
        self.addCleanup(root.destroy)
        studio = Studio(root, ROOT / "runtime/install/System/app-screens.json")
        menu = root.nametowidget(studio.controls["menu.file"].cget("menu"))
        with tempfile.TemporaryDirectory() as directory:
            first = str(Path(directory) / "First.icproj")
            second = str(Path(directory) / "Second.icproj")
            with patch("tkinter.filedialog.asksaveasfilename", return_value=first):
                menu.invoke(0)
            self.assertEqual(studio.path.get(), first)
            self.assertTrue(Path(first).is_file())
            studio.add("Button", 20, 20)
            with patch("tkinter.filedialog.asksaveasfilename", return_value=second):
                menu.invoke(5)
            self.assertEqual(studio.path.get(), second)
            self.assertEqual(len(studio.project.data["elements"]), 1)
            with patch("tkinter.filedialog.askopenfilename", return_value=first):
                menu.invoke(3)
            self.assertEqual(studio.path.get(), first)
            self.assertEqual(studio.project.data["elements"], [])
            with patch("tkinter.filedialog.askopenfilename", return_value=""):
                menu.invoke(3)
            self.assertEqual(studio.path.get(), first)

    # ------------------------=
    # FUNC: test_selection_inspector
    # DESC: Exercise inspector tabs, folded sections, atomic edits and portable form behavior.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST")=="1","requires Tk")
    def test_selection_inspector(self):
        import tkinter as tk
        from infinitycode import Studio
        app=Studio(tk.Tk(), ROOT/"runtime/install/System/app-screens.json")
        try:
            app.add("Button",60,50)
            panel=app.property_editor
            panel.toggle("Identity")
            self.assertFalse(panel.bodies["Identity"].winfo_manager())
            panel.toggle("Identity")
            panel.buttons["Style"].invoke()
            panel.vars["theme"].set("Lagoon")
            panel.vars["radius"].set("12")
            panel.vars["fill"].set("#207799")
            panel.vars["icon"].set("Play")
            panel.vars["anchor"].set("se")
            panel.margin[0].set("4")
            panel.vars["brief"].set("Explain the launch action.")
            panel.apply.invoke()
            selected=app.selected
            button=app.widgets[selected]
            self.assertEqual(button.skin[0].width(),29)
            self.assertEqual(int(button.winfo_reqheight())>0,True)
            self.assertEqual(float(button.place_info()["relx"]),1.)
            panel.buttons["Events"].invoke()
            app.fields["handler"].insert(0,"launch")
            panel.handler.invoke()
            self.assertEqual(app.item()["handler"],"launch")
            with tempfile.TemporaryDirectory() as directory:
                path=str(Path(directory)/"inspector.json")
                app.sync_source()
                app.project.save(path)
                restored=Project()
                restored.load(path)
                self.assertEqual(restored.data,app.project.data)
                with patch.object(tk.Tk,"mainloop"):
                    env={}
                    exec(export_source(restored.data),env)
                try:
                    exported=env["controls"][selected]
                    win=env["root"]
                    win.update()
                    start=exported.winfo_x()
                    win.geometry(f"{win.winfo_width()+100}x{win.winfo_height()}")
                    win.update()
                    self.assertEqual(exported.winfo_x(),start+100)
                    self.assertEqual(exported.skin[0].get(14,14),(32,119,153))
                    exported.invoke()
                finally:
                    env["root"].destroy()
            panel.show("AI")
            with patch.dict(sys.modules,{"_infinity_app":MagicMock()}) as modules:
                panel.open_prompt()
                context=json.loads(modules["_infinity_app"].inspector_prompt.call_args.args[0])
                self.assertEqual(context["control"]["id"],selected)
                self.assertEqual(context["request"],"Explain the launch action.")
            before=copy.deepcopy(app.project.data)
            panel.margin[0].set("900")
            with self.assertRaises(ValueError):
                app.apply()
            self.assertEqual(before,app.project.data)
        finally:
            app.root.destroy()

    # ------------------------=
    # FUNC: test_tab_caption_fit
    # DESC: Measure the live text against reachable tab hit areas on compact and full-width desktops.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST")=="1","requires Tk")
    def test_tab_caption_fit(self):
        import tkinter as tk
        from tkinter.font import Font
        from infinitycode import Studio
        root=tk.Tk()
        try:
            app=Studio(root,ROOT/"runtime/install/System/app-screens.json")
            for width in (992,1180):
                root.geometry(f"{width}x650")
                root.update()
                app.add("Button",50,50)
                root.update()
                status=app.controls["status_label"]
                label_font=Font(root=root,font=app.style.lookup("TLabel","font"))
                self.assertGreaterEqual(status.winfo_width(),label_font.measure(app.status.get()))
                notebook_font=Font(root=root,font=app.style.lookup("Workspace.TNotebook.Tab","font"))
                hits=[0,0,0]
                for x in range(app.tabs.winfo_width()):
                    try:
                        hits[app.tabs.index(f"@{x},16")]+=1
                    except tk.TclError:
                        pass
                for index,extent in enumerate(hits):
                    self.assertGreaterEqual(extent,notebook_font.measure(app.tabs.tab(index,"text"))+6)
                for button in app.property_editor.buttons.values():
                    font=Font(root=root,font=app.style.lookup(button.cget("style"),"font"))
                    self.assertGreaterEqual(button.winfo_width(),font.measure(button.cget("text"))+4)
                    self.assertGreaterEqual(button.winfo_height(),font.metrics("linespace")+4)
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_workspace_menu_actions
    # DESC: Exercise generation, diagnostics, file persistence and divider geometry through the production menu.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST")=="1","requires Tk")
    def test_workspace_menu_actions(self):
        import tkinter as tk
        from infinitycode import Studio
        root=tk.Tk()
        try:
            app=Studio(root,ROOT/"runtime/install/System/app-screens.json")
            root.update()
            for region in (app.header["menu"],app.header["search"]):
                lines=[child for child in region.winfo_children() if child.winfo_height()==1]
                self.assertEqual(len(lines),1)
                self.assertEqual(lines[0].winfo_width(),region.winfo_width())
                self.assertEqual(lines[0].winfo_y(),region.winfo_height()-1)
            self.assertEqual(app.controls["workspace"].winfo_y(),app.header["search"].winfo_y()+app.header["search"].winfo_height())
            self.assertEqual(app.menu_bar.winfo_height(), round(32 * app.scale))
            self.assertEqual(app.toolbar.winfo_height(), round(38 * app.scale))
            previous = None
            for name in ("file", "edit", "view", "build", "help"):
                item = app.header["menu." + name]
                if previous is not None:
                    self.assertEqual(item.winfo_x(), previous.winfo_x() + previous.winfo_width())
                previous = item
            field = app.header["search.field"]
            self.assertEqual(field.winfo_height(), round(28 * app.scale))
            self.assertEqual(app.toolbar.winfo_width() - field.winfo_x() - field.winfo_width(),
                             round(12 * app.scale))
            build=root.nametowidget(app.controls["menu.build"].cget("menu"))
            build.invoke(1)
            self.assertEqual(app.tabs.index("current"),1)
            compile(app.source.get("1.0","end-1c"),"<designer>","exec")
            app.source.insert("end","\nif :")
            build.invoke(0)
            self.assertTrue(app.source.tag_ranges("diagnostic"))
            with tempfile.TemporaryDirectory() as directory:
                path=Path(directory)/"menu.yaml"
                app.path.delete(0,"end")
                app.path.insert(0,str(path))
                file_menu=root.nametowidget(app.controls["menu.file"].cget("menu"))
                file_menu.invoke(4)
                saved=Project()
                saved.load(str(path))
                self.assertEqual(saved.data,app.project.data)
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_form_appearance_and_handles
    # DESC: Exercises each resize handle, empty forms, image persistence and the exported header actions.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_form_appearance_and_handles(self):
        import tkinter as tk
        from types import SimpleNamespace
        from infinitycode import Studio
        from infinitycode_canvas_art import BACKGROUNDS
        root=tk.Tk()
        studio=Studio(root)
        try:
            self.assertFalse(studio.widgets)
            studio.form_appearance()
            dialog=next(child for child in root.winfo_children() if isinstance(child,tk.Toplevel))
            body=dialog.winfo_children()[0]
            buttons=[child for group in body.winfo_children() for child in group.winfo_children()
                     if child.winfo_class() in ("TRadiobutton","TButton")]
            next(button for button in buttons if button.winfo_class()=="TRadiobutton"
                 and button.cget("value")=="amethyst").invoke()
            next(button for button in buttons if button.cget("text")=="Apply").invoke()
            self.assertEqual(studio.project.data["material"],"amethyst")
            self.assertFalse(studio.widgets)
            studio.form_appearance()
            dialog=next(child for child in root.winfo_children() if isinstance(child,tk.Toplevel))
            body=dialog.winfo_children()[0]
            importer=next(child for child in body.winfo_children() if child.winfo_class()=="TButton")
            with patch("tkinter.filedialog.askopenfilename",return_value=str(ROOT/"assets/ui-design-kit/default/infinitycode-canvas/aurora.png")):
                importer.invoke()
            next(button for group in body.winfo_children() for button in group.winfo_children()
                 if button.winfo_class()=="TButton" and button.cget("text")=="Apply").invoke()
            self.assertEqual(studio.project.data["material"],"custom")
            studio.add("Button",80,70)
            root.update()
            original=copy.deepcopy(studio.item())
            for axis in tuple(studio.object_grips):
                handle=studio.object_grips[axis]
                root.update()
                self.assertTrue(handle.winfo_ismapped(),axis)
                studio.resize_start(SimpleNamespace(x_root=0,y_root=0),axis)
                studio.motion(SimpleNamespace(x_root=10,y_root=10))
                studio.release(None)
                item=studio.item()
                self.assertEqual((item["x"],item["y"]), (80+10*("w" in axis),70+10*("n" in axis)))
                self.assertEqual((item["width"],item["height"]),(160+10*(("e" in axis)-("w" in axis)),40+10*(("s" in axis)-("n" in axis))))
                studio.undo()
                self.assertEqual(studio.item(),original)
            value=dict(studio.project.data,title="Field notes",material="custom",background_image=BACKGROUNDS["aurora"],
                       menus=[["Actions","Count","increment"]],search_label="Find notes",
                       methods="def increment():\n    controls['button1'].configure(text='2')\n")
            studio.project.replace(value)
            studio.restore()
            studio.generate()
            with tempfile.TemporaryDirectory(dir=ROOT/"build/tmp") as directory:
                path=str(Path(directory)/"notes.yaml")
                studio.project.save(path)
                saved=Project()
                saved.load(path)
                self.assertEqual(saved.data,studio.project.data)
                with patch("tkinter.Misc.mainloop"):
                    ns={}
                    exec(compile(saved.data["source"],path,"exec"),ns)
                try:
                    exported=ns["root"]
                    exported.update()
                    target=ns["controls"]["button1"]
                    self.assertEqual((target.winfo_x(),target.winfo_y()),(80,70))
                    self.assertEqual(ns["background"].original.get(315,346),studio.backdrop.original.get(315,346))
                    menu=ns["header"]["menu.actions"]
                    exported.nametowidget(menu.cget("menu")).invoke(0)
                    self.assertEqual(int(target.cget("text")),2)
                finally:
                    exported.destroy()
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_toolbox_sections_search_and_insert
    # DESC: Exercises native accordion state, cross-section search and real activation for every tool.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_toolbox_sections_search_and_insert(self):
        import tkinter as tk
        from infinitycode import Studio
        from infinitycode_controls import GROUPS
        root = tk.Tk()
        try:
            app = Studio(root, ROOT / "runtime/install/System/app-screens.json")
            tools = app.tools
            root.update()
            self.assertEqual(tools.open, {"Common"})
            self.assertTrue(tools.tiles["Toggle"].winfo_ismapped())
            self.assertFalse(tools.tiles["Tabs"].winfo_ismapped())
            tools.sections["Navigation"].invoke()
            app.toolbox_filter.set("chart")
            root.update()
            self.assertTrue(tools.tiles["BarChart"].winfo_ismapped())
            self.assertFalse(tools.tiles["Tabs"].winfo_ismapped())
            app.toolbox_filter.set("")
            tools.heading.invoke()
            root.update()
            self.assertFalse(tools.entry.winfo_ismapped())
            tools.heading.invoke()
            root.update()
            self.assertTrue(tools.tiles["Tabs"].winfo_ismapped())
            for group,kinds in GROUPS.items():
                if group not in tools.open:
                    tools.sections[group].invoke()
                root.update()
                for kind in kinds:
                    button = tools.tiles[kind]
                    self.assertTrue(button.winfo_ismapped())
                    button.invoke()
                    self.assertEqual(app.item()["kind"], kind)
                    self.assertTrue(app.widgets[app.selected].winfo_exists())
            parent = next(i["id"] for i in app.project.data["elements"] if i["kind"] == "Frame")
            app.add("Button", 6, 8, parent)
            child = app.selected
            self.assertIs(app.widgets[child].master, app.widgets[parent])
            app.generate()
            code = compile(app.source.get("1.0","end-1c"),"toolbox-export.py","exec")
            with patch("tkinter.Misc.mainloop"):
                namespace = {}
                exec(code, namespace)
            try:
                self.assertIs(namespace["controls"][child].master, namespace["controls"][parent])
                toggle = next(i["id"] for i in app.project.data["elements"] if i["kind"] == "Toggle")
                control = namespace["controls"][toggle]
                control.invoke()
                self.assertTrue(control.value.get())
            finally:
                namespace["root"].destroy()
            app.select(parent)
            app.delete()
            self.assertNotIn(child,app.widgets)
            app.undo()
            self.assertIs(app.widgets[child].master, app.widgets[parent])
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_design_history_respects_editor_buffers
    # DESC: Checks selection stability, search feedback and document-scoped undo on native controls.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_design_history_respects_editor_buffers(self):
        import tkinter as tk
        from types import SimpleNamespace
        from infinitycode import Studio
        root = tk.Tk()
        try:
            app = Studio(root)
            app.add("Button")
            key = app.selected
            widget = app.widgets[key]
            app.start(SimpleNamespace(x_root=10, y_root=10), key)
            app.release(None)
            self.assertIs(app.widgets[key], widget)
            app.source.insert("1.0", "print('hello')")
            app.methods.insert("1.0", "def greet(): pass")
            app.undo()
            self.assertFalse(app.widgets)
            app.redo()
            self.assertIn(key, app.widgets)
            self.assertEqual(app.source.get("1.0", "end-1c"), "print('hello')")
            self.assertEqual(app.methods.get("1.0", "end-1c"), "def greet(): pass")
            app.tabs.select(1)
            app.search_workspace("hello")
            app.search_workspace("missing")
            self.assertFalse(app.source.tag_ranges("sel"))
            with patch("tkinter.messagebox.askyesno", return_value=True):
                app.new_form()
            for editor in (app.source, app.methods):
                with self.assertRaises(tk.TclError):
                    editor.edit_undo()
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_authored_tabs_and_workspace_search
    # DESC: Reopens a modified Studio layout and exercises placement and search across real IDE tabs.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_authored_tabs_and_workspace_search(self):
        import tkinter as tk
        from infinitycode import Studio
        doc = json.loads((ROOT / "runtime/install/System/app-screens.json").read_text())
        screens = next(app["screens"] for app in doc["apps"] if app["id"] == "code")
        with tempfile.TemporaryDirectory() as directory:
            for index, screen_id in enumerate(("designer", "code", "methods")):
                screen = next(s for s in screens if s["id"] == screen_id)
                menu = next(element for element in screen["elements"] if element["id"] == "menu")
                button = next(element for element in menu["children"] if element["id"] == "menu.build")
                button["frame"]["x"] = 140 + 10 * index
                if index:
                    workspace = next(e for e in screen["elements"] if e["id"] == "workspace")
                    notebook = next(e for e in workspace["children"] if e["id"] == "tabs")
                    page = next(e for e in notebook["children"] if e["id"] == "page")
                    editor_id = "source" if index == 1 else "methods"
                    frame = next(e["frame"] for e in page["children"] if e["id"] == editor_id)
                    frame["x"] += 20 * index
                    frame["width"] -= 20 * index
            path = Path(directory) / "screens.json"
            path.write_text(json.dumps(doc))
            root = tk.Tk()
            try:
                app = Studio(root, scene_path=path)
                app.set_zoom(1.25)
                for index in (0, 1, 2, 0):
                    app.tabs.select(index)
                    root.update()
                    self.assertEqual(app.controls["menu.build"].winfo_x(), round((140 + 10 * index) * app.scale))
                    if index:
                        editor = app.source if index == 1 else app.methods
                        self.assertEqual(editor.winfo_x(), round(20 * index * app.scale))
                        self.assertEqual(app.tabs.select(), str(editor.master))
                        editor.insert("1.0", "needle ")
                        app.search_workspace("needle")
                        self.assertEqual(editor.index("sel.first"), "1.0")
                        self.assertEqual(editor.index("sel.last"), "1.6")
                    else:
                        app.search_workspace("Button")
                        self.assertEqual(app.toolbox_filter.get(), "Button")
                        for scene in (app.properties_scene, app.palette_scene):
                            heading = scene.widgets["heading"]
                            self.assertGreaterEqual(heading.winfo_width(), 70 * app.scale)
                        for left, right in (("x", "y"), ("width", "height")):
                            field = app.fields[left]
                            self.assertLess(field.winfo_rootx() + field.winfo_width(),
                                            app.fields[right].winfo_rootx())
            finally:
                root.destroy()

    # ------------------------=
    # FUNC: test_uikit_scrollbar_drag
    # DESC: Exercises the themed proportional thumb through real Tk pointer events and verifies content scrolling.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_uikit_scrollbar_drag(self):
        import tkinter as tk
        from tkinter import ttk
        from infinity_uikit import workspace_controls
        root=tk.Tk()
        try:
            root.geometry("400x300")
            images=workspace_controls(root,ttk.Style(root))
            text=tk.Text(root)
            bar=ttk.Scrollbar(root,orient="vertical",command=text.yview)
            text.configure(yscrollcommand=bar.set)
            bar.pack(side="right",fill="y")
            text.pack(fill="both",expand=True)
            text.insert("1.0","\n".join(str(i) for i in range(300)))
            root.update()
            self.assertLessEqual(bar.winfo_width(),16)
            x=bar.winfo_width()//2
            ys=[y for y in range(bar.winfo_height()) if bar.identify(x,y).endswith("thumb")]
            self.assertTrue(ys)
            start=sum(ys)//len(ys)
            bar.event_generate("<ButtonPress-1>",x=x,y=start)
            bar.event_generate("<B1-Motion>",x=x,y=180)
            bar.event_generate("<ButtonRelease-1>",x=x,y=180)
            root.update()
            self.assertGreater(text.yview()[0],0.1)
            text.yview_moveto(0)
            root.update()
            self.assertEqual(text.yview()[0],0)
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_widget_example_in_tk
    # DESC: Runs the packaged counter in Tk, dispatches its real buttons and restores the released drag on a second launch.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_widget_example_in_tk(self):
        import tkinter as tk
        from types import SimpleNamespace
        template = ROOT / "sdk/widgets/examples/counter.py"
        with tempfile.TemporaryDirectory() as folder, patch.object(tk.Misc, "mainloop", lambda self: None):
            filename = str(Path(folder) / template.name)
            code = compile(template.read_text(), filename, "exec")
            env = {"__file__": filename}
            exec(code, env)
            root = env["root"]
            try:
                root.update()
                controls = env["controls"]
                controls["add"].invoke()
                self.assertEqual(controls["count"].cget("text"), "1")
                controls["reset"].invoke()
                self.assertEqual(controls["count"].cget("text"), "0")
                host = env["widget_host"]
                event = SimpleNamespace(widget=root, x_root=root.winfo_x()+5, y_root=root.winfo_y()+5)
                host.press(event)
                event.x_root, event.y_root = 245, 205
                host.move(event)
                root.update()
                host.release(event)
                saved = json.loads(Path(host.path).read_text())
                self.assertEqual(saved, [root.winfo_x(), root.winfo_y()])
            finally:
                root.destroy()
            exec(code, env)
            root = env["root"]
            try:
                root.update()
                self.assertEqual([root.winfo_x(), root.winfo_y()], saved)
            finally:
                root.destroy()

    # ------------------------=
    # FUNC: test_packaged_widget_backend
    # DESC: Executes the installed template callbacks and compares its exported code with the editable form.
    # ------------------=
    def test_packaged_widget_backend(self):
        from infinitycode_model import counter_widget
        folder = ROOT / "sdk/widgets/examples"
        project = json.loads((folder / "counter.json").read_text())
        source = export_source(counter_widget())
        self.assertEqual(export_source(project), source)
        self.assertEqual((folder / "counter.py").read_text(), source)
        import types
        tk = MagicMock()
        ttk = types.SimpleNamespace(Style=MagicMock(), Label=lambda *a, **k: MagicMock(), Button=lambda *a, **k: MagicMock())
        tk.ttk = ttk
        with patch.dict(sys.modules, {"tkinter":tk,"tkinter.ttk":ttk,"infinity_widget":MagicMock()}):
            namespace = {"__file__":"counter.py"}
            exec(compile(source,"counter.py","exec"),namespace)
        controls = namespace["controls"]
        controls["add"].configure.call_args.kwargs["command"]()
        controls["count"].configure.assert_called_with(text="1")
        controls["reset"].configure.call_args.kwargs["command"]()
        controls["count"].configure.assert_called_with(text="0")

    # ------------------------=
    # FUNC: test_editor_diagnostics_and_handler_navigation
    # DESC: Exercises source validation and method navigation with widget doubles, including exact error selection and no execution.
    # ------------------=
    def test_editor_diagnostics_and_handler_navigation(self):
        import importlib.util
        from types import SimpleNamespace
        tk=SimpleNamespace(ttk=SimpleNamespace(),messagebox=SimpleNamespace())
        spec=importlib.util.spec_from_file_location("infinitycode_diagnostic_test",ROOT/"sdk/python/infinitycode.py")
        module=importlib.util.module_from_spec(spec)
        with patch.dict(sys.modules,{"tkinter":tk,"tkinter.ttk":tk.ttk,"tkinter.messagebox":tk.messagebox}):
            spec.loader.exec_module(module)
        editor=module.Studio.__new__(module.Studio)
        editor.source=MagicMock();editor.methods=MagicMock()
        editor.tabs=MagicMock();editor.status=MagicMock()
        editor.source.get.return_value="x = 1\ndef broken(:\n    pass\n"
        editor.methods.get.return_value="def activate():\n    pass\n"
        editor.check_python()
        editor.tabs.select.assert_called_with(1)
        editor.source.tag_add.assert_called_with("diagnostic","2.0","2.end")
        editor.source.get.return_value="raise RuntimeError('must not execute')\n"
        editor.check_python()
        editor.fields={"handler":MagicMock()}
        editor.fields["handler"].get.return_value="activate"
        editor.goto_handler()
        editor.tabs.select.assert_called_with(2)
        editor.methods.mark_set.assert_called_with("insert","1.0")
        editor.methods.focus_set.assert_called_once()

    # ------------------------=
    # FUNC: test_connected_methods_survive_regeneration
    # DESC: Executes exported callbacks against a widget adapter and verifies control events mutate application state.
    # ------------------=
    def test_connected_methods_survive_regeneration(self):
        from types import SimpleNamespace
        class Widget:
            # ------------------------=
            # FUNC: __init__
            # DESC: Records native widget configuration and event bindings without a display server.
            # ------------------=
            def __init__(self, *args, **kwargs):
                self.options, self.events = kwargs, {}
            # ------------------------=
            # FUNC: configure
            # DESC: Applies runtime property updates from a generated handler.
            # ------------------=
            def configure(self, *args, **kwargs):
                self.options.update(kwargs)
            # ------------------------=
            # FUNC: bind
            # DESC: Captures an event callback for dispatch by the behavioral harness.
            # ------------------=
            def bind(self, event, callback):
                self.events[event] = callback
            # ------------------------=
            # FUNC: noop
            # DESC: Accepts presentation calls irrelevant to event wiring.
            # ------------------=
            def noop(self, *args, **kwargs):
                pass
            title = geometry = theme_use = map = place = insert = current = mainloop = noop
        ttk = SimpleNamespace(Style=Widget, **{kind: Widget for kind in KINDS})
        tk = SimpleNamespace(Tk=Widget, ttk=ttk)
        project = Project()
        for kind in CLASSIC_KINDS:
            project.add(kind)
            if kind != "Label":
                project.data["elements"][-1]["handler"] = "activate"
        methods = "def activate():\n    controls['label1'].configure(text='Activated')\n"
        project.data["methods"] = methods
        with patch.dict(sys.modules, {"tkinter": tk, "tkinter.ttk": ttk}):
            namespace = {}
            exec(compile(export_source(project.data), "export.py", "exec"), namespace)
            controls = namespace["controls"]
            for item in project.data["elements"][1:]:
                widget = controls[item["id"]]
                controls["label1"].configure(text="Before")
                if widget.events:
                    next(iter(widget.events.values()))(None)
                else:
                    widget.options["command"]()
                self.assertEqual(controls["label1"].options["text"], "Activated")
        self.assertEqual(project.data["methods"], methods)
        project.data["methods"] = "def activate(required):\n    pass\n"
        with self.assertRaises(ValueError):
            export_source(project.data)
        project.data["methods"] = methods
        project.data["elements"][1]["handler"] = "missing_method"
        with self.assertRaises(ValueError):
            export_source(project.data)

    # ------------------------=
    # FUNC: test_workspace_bounds_respect_native_work_area
    # DESC: Exercises the startup window contract on small and large native displays without an illegal minimum size.
    # ------------------=
    def test_workspace_bounds_respect_native_work_area(self):
        class Window:
            # ------------------------=
            # FUNC: winfo_screenwidth
            # DESC: Supplies the complete display width.
            # ------------------=
            def winfo_screenwidth(self):
                return self.maximum[0]+32
            # ------------------------=
            # FUNC: winfo_screenheight
            # DESC: Supplies the complete simulated display including its reserved work-area margins.
            # ------------------=
            def winfo_screenheight(self):
                return self.maximum[1]+108
            # ------------------------=
            # FUNC: maxsize
            # DESC: Returns the native work-area constraint for this test case.
            # ------------------=
            def maxsize(self):
                return self.maximum
            # ------------------------=
            # FUNC: minsize
            # DESC: Records the applied minimum dimensions.
            # ------------------=
            def minsize(self, width, height):
                self.minimum = (width, height)
            # ------------------------=
            # FUNC: geometry
            # DESC: Records requested client dimensions as structured values.
            # ------------------=
            def geometry(self, value):
                self.size = tuple(map(int, value.split("x")))
        for maximum in ((640, 480), (1000, 650), (1920, 1080)):
            root = Window()
            root.maximum = maximum
            configure_workspace_bounds(root)
            minimum = root.minimum
            self.assertTrue(all(0 < size <= limit for size, limit in zip(minimum, maximum)))
            geometry = root.size
            self.assertTrue(all(low <= size <= limit for low, size, limit in zip(minimum, geometry, maximum)))

    # ------------------------=
    # FUNC: test_designer_interactions
    # DESC: Exercises actual selection, snapped move and resize, properties, undo, save, reload and Python export.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_designer_interactions(self):
        import tkinter as tk
        from types import SimpleNamespace
        from infinitycode import Studio
        root = tk.Tk()
        studio = Studio(root)
        try:
            studio.add("Button")
            root.update()
            studio.start(SimpleNamespace(x_root=100, y_root=100), studio.selected)
            studio.motion(SimpleNamespace(x_root=127, y_root=116))
            studio.release(None)
            self.assertEqual((studio.item()["x"], studio.item()["y"]), (50, 40))
            studio.resize_start(SimpleNamespace(x_root=100, y_root=100))
            studio.motion(SimpleNamespace(x_root=137, y_root=111))
            studio.release(None)
            self.assertEqual((studio.item()["width"], studio.item()["height"]), (200, 50))
            studio.undo()
            self.assertEqual(studio.item()["width"], 160)
            studio.redo()
            self.assertEqual(studio.item()["width"], 200)
            studio.fields["text"].delete(0, "end")
            studio.fields["text"].insert(0, "Calculate")
            studio.apply()
            self.assertEqual(studio.widgets[studio.selected].cget("text"), "Calculate")
            studio.generate()
            with tempfile.TemporaryDirectory(dir=ROOT / "build/tmp") as folder:
                path = str(Path(folder) / "design.json")
                studio.path.delete(0, "end")
                studio.path.insert(0, path)
                studio.save()
                destination = Path(folder, "renamed.py")
                with patch("tkinter.filedialog.asksaveasfilename", side_effect=["", str(destination)]):
                    studio.export()
                    self.assertFalse(destination.exists())
                    studio.export()
                self.assertFalse(Path(folder, "design.py").exists())
                exported = destination.read_text()
                self.assertEqual(exported, studio.source.get("1.0", "end-1c"))
                compile(exported, "design.py", "exec")
                studio.load()
                self.assertEqual(studio.project.data, studio.saved)
            root.update()
            self.assertGreaterEqual(studio.canvas.winfo_width(), WIDTH)
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_form_workspace_roundtrip
    # DESC: Exercises viewport anchoring, toolbox drops, form sizing and code behind through a YAML round trip.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_form_workspace_roundtrip(self):
        import tkinter as tk
        import yaml
        from types import SimpleNamespace
        from infinitycode import Studio
        root=tk.Tk()
        try:
            studio=Studio(root)
            for width,height in ((1200,780),(960,650),(1380,820)):
                root.geometry(f"{width}x{height}")
                root.update()
                vw=studio.viewport.winfo_width()
                x,y=studio.viewport.coords(studio.surface)
                self.assertEqual(x,max(16,(vw-WIDTH)//2))
                inspector=studio.fields["id"].winfo_rootx()-root.winfo_rootx()
                self.assertLess(width-inspector,280)
            self.assertEqual(studio.menu_bar.winfo_height(),32)
            self.assertEqual(studio.toolbar.winfo_height(),38)
            view=studio.menu_bar.winfo_children()[2]
            menu=root.nametowidget(view.cget("menu"))
            view.event_generate("<ButtonPress-1>",x=8,y=8)
            root.update()
            self.assertFalse(menu.winfo_viewable())
            with patch.object(menu,"tk_popup") as post:
                view.event_generate("<ButtonRelease-1>",x=8,y=8)
                root.update()
                post.assert_called_once_with(view.winfo_rootx(),view.winfo_rooty()+view.winfo_height())
                post.reset_mock()
                view.state(["disabled"])
                view.event_generate("<ButtonPress-1>",x=8,y=8)
                view.event_generate("<ButtonRelease-1>",x=8,y=8)
                root.update()
                post.assert_not_called()
                view.state(["!disabled"])
                view.event_generate("<ButtonPress-1>",x=8,y=8)
                view.event_generate("<ButtonRelease-1>",x=-4,y=8)
                root.update()
                post.assert_not_called()
            menu.invoke(0)
            self.assertEqual(studio.zoom,1.1)
            studio.set_zoom(1.0)
            before=copy.deepcopy(studio.project.data)
            studio.set_zoom(1.5)
            root.update()
            self.assertEqual(studio.canvas.winfo_width(),960)
            self.assertEqual(studio.project.data,before)
            fixed=(studio.menu_bar.winfo_height(),studio.toolbar.winfo_height())
            root.geometry("1500x940")
            root.update()
            self.assertEqual((studio.menu_bar.winfo_height(),studio.toolbar.winfo_height()),fixed)
            studio.set_zoom(1.0)
            root.update()
            root.focus_force()
            root.event_generate("<Control-KeyPress-equal>")
            root.update()
            self.assertEqual(studio.zoom,1.1)
            root.event_generate("<Control-KeyPress-0>")
            root.update()
            self.assertEqual(studio.zoom,1.0)
            studio.base_scale=2
            studio.set_zoom(1.0)
            root.update()
            self.assertEqual(studio.menu_bar.winfo_height(),64)
            self.assertEqual(studio.toolbar.winfo_height(),76)
            page=root.nametowidget(studio.tabs.select())
            self.assertLessEqual(page.winfo_y(),68)
            self.assertGreaterEqual(page.winfo_y(),64)
            self.assertEqual(studio.tab_images[0].height(),64)
            import runpy
            rasterize=runpy.run_path(str(ROOT / "tools/native-python/uikit-tabs.py"))["render"]
            for image,state in zip(studio.tab_images,("normal","selected","hover","focus")):
                reference=rasterize(ROOT / "assets/ui-design-kit/default/workspace-tabs" / (state+".svg"),2)
                self.assertEqual((image.width(),image.height()),reference.size)
                self.assertEqual([image.get(x,y) for y in range(image.height()) for x in range(image.width())],list(reference.getdata()))
            self.assertEqual(studio.project.data,before)
            # Compare decoded native image pixels with the production UIKit asset,
            # including borders, highlight and fill at both supported densities.
            import base64, zlib
            from infinity_uikit_artwork import SURFACES
            reference=zlib.decompress(base64.b64decode(SURFACES))
            for density in (1,2):
                for state,image in enumerate(root._infinity_control_images[density*100]):
                    for x,y in ((0,0),(7,7),(40,0),(40,8),(40,20),(79,39)):
                        offset=state*9600+(y*80+x)*3
                        self.assertEqual(image.get(x*density,y*density),tuple(reference[offset:offset+3]))
            studio.base_scale=1
            studio.set_zoom(1.0)
            root.update()
            tool=dict(studio.palette_items)["Button"]
            drop=SimpleNamespace(widget=tool,x_root=studio.canvas.winfo_rootx()+104,
                                 y_root=studio.canvas.winfo_rooty()+63)
            tool.grab_set()
            studio.drop_control(drop,"Button")
            self.assertEqual((studio.item()["x"],studio.item()["y"]),(100,60))
            grip=root.nametowidget(studio.viewport.itemcget(studio.form_grips[-1][1],"window"))
            drag=SimpleNamespace(widget=grip,x_root=300,y_root=200)
            studio.begin_form_resize(drag,"se")
            drag.x_root+=30
            studio.finish_form_resize(drag)
            self.assertEqual(studio.project.data["width"],700)
            studio.code_behind()
            self.assertEqual(studio.item()["handler"],"on_button1")
            studio.methods.insert("end","\nresult = 42\n")
            with tempfile.TemporaryDirectory(dir=ROOT/"build/tmp") as folder:
                path=str(Path(folder)/"form.yaml")
                with patch.object(studio,"choose_path",return_value=path):
                    studio.save_as()
                    studio.new_form()
                    studio.open_project()
                saved=yaml.safe_load(Path(path).read_text())
                self.assertEqual(studio.project.data,saved)
                self.assertEqual(saved["elements"][0]["handler"],"on_button1")
                self.assertEqual(saved["elements"][0]["x"],100)
                self.assertEqual(saved["methods"],studio.methods.get("1.0","end-1c"))
                self.assertEqual(compile(export_source(saved),path,"exec").co_name,"<module>")
        finally:
            root.destroy()

    # ------------------------=
    # FUNC: test_transactions
    # DESC: Verifies unique additions, undo/redo and invalid transactions leaving prior state intact.
    # ------------------=
    def test_transactions(self):
        project = Project()
        first = project.add("Button")
        second = project.add("Button")
        self.assertNotEqual(first, second)
        saved = copy.deepcopy(project.data)
        self.assertTrue(project.history())
        self.assertEqual(len(project.data["elements"]), 1)
        self.assertTrue(project.history(True))
        self.assertEqual(project.data, saved)
        bad = copy.deepcopy(saved)
        bad["elements"][0]["width"] = 9999
        with self.assertRaises(ValueError):
            project.replace(bad)
        self.assertEqual(project.data, saved)

    # ------------------------=
    # FUNC: test_save_load_and_source
    # DESC: Roundtrips real JSON bytes and editable source, rejecting malformed loads without losing state.
    # ------------------=
    def test_save_load_and_source(self):
        project = Project()
        for kind in KINDS:
            project.add(kind)
        project.data["elements"][0]["text"] = "Quoted ' \\\nvalue"
        project.data["source"] = export_source(project.data)
        compile(project.data["source"], "export.py", "exec")
        with tempfile.TemporaryDirectory(dir=ROOT / "build/tmp") as folder:
            path = str(Path(folder) / "project.json")
            project.save(path)
            loaded = Project()
            loaded.load(path)
            self.assertEqual(loaded.data, project.data)
            Path(path).write_text(json.dumps({"version": 999}))
            with self.assertRaises(ValueError):
                loaded.load(path)
            self.assertEqual(loaded.data, project.data)

    # ------------------------=
    # FUNC: test_export_actual_widgets
    # DESC: Runs exported Python against actual Tk and compares control geometry, values and kinds to the designer factory.
    # ------------------=
    @unittest.skipUnless(os.environ.get("INFINITYCODE_GUI_TEST") == "1", "explicit GUI session required")
    def test_export_actual_widgets(self):
        import tkinter as tk
        from infinitycode_model import make_widget
        project = Project()
        for index, kind in enumerate(KINDS):
            project.add(kind)
            project.data["elements"][-1]["y"] = (index % 4) * 75
        original = tk.Misc.mainloop
        tk.Misc.mainloop = lambda *args, **kwargs: None
        namespace = {}
        try:
            exec(compile(export_source(project.data), "export.py", "exec"), namespace)
        finally:
            tk.Misc.mainloop = original
        root = namespace["root"]
        root.update()
        designer = tk.Toplevel(root)
        designer.geometry("640x420")
        try:
            for item in project.data["elements"]:
                expected = make_widget(designer, item)
                designer.update()
                actual = namespace["controls"][item["id"]]
                self.assertEqual(actual.winfo_class(), expected.winfo_class())
                self.assertEqual(actual.place_info(), expected.place_info() | {"in": root})
                self.assertEqual((actual.winfo_x(), actual.winfo_y(), actual.winfo_width(), actual.winfo_height()),
                                 tuple(item[key] for key in ("x", "y", "width", "height")))
        finally:
            root.destroy()


if __name__ == "__main__":
    unittest.main()

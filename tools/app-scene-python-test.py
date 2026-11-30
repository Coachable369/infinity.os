"""Behavioral scene-adapter checks using live Tk widgets, not source assertions."""
import json
from pathlib import Path
import sys
import tempfile
import tkinter as tk
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'runtime/install/System'))
sys.path.insert(0, str(ROOT / 'sdk/python'))
from infinity_app_scene import load, resolve, ScreenBindings


class SceneTests(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Creates a bounded saved screen and real application widgets with a retained action.
    # ------------------=
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=ROOT / 'build/tmp')
        self.path = Path(self.temp.name) / 'screen.json'
        self.document = {'version': 1, 'apps': [{'id': 'fixture', 'screens': [{
            'id': 'workspace', 'width': 640, 'height': 480, 'elements': [{
                'id': 'panel', 'kind': 'panel', 'frame': dict(x=16, y=36, width=608, height=428),
                'anchors': ['left', 'right', 'top', 'bottom'], 'children': [{
                    'id': 'save', 'kind': 'button', 'frame': dict(x=492, y=380, width=100, height=32),
                    'anchors': ['right', 'bottom'], 'children': []}]}]}]}]}
        self.registry = {'panel': (None, 'panel'), 'save': ('panel', 'button')}
        self.root = tk.Tk()
        self.root.geometry('640x480')
        self.panel = tk.Frame(self.root)
        self.panel.pack(fill='both', expand=True)
        self.actions = []
        self.button = tk.Button(self.panel, command=lambda: self.actions.append(1))
        self.button.pack()
        self.root.update()
        self.adapter = None

    # ------------------------=
    # FUNC: tearDown
    # DESC: Releases callbacks, windows and temporary screen documents.
    # ------------------=
    def tearDown(self):
        if self.adapter is not None:
            self.adapter.close()
        self.root.destroy()
        self.temp.cleanup()

    # ------------------------=
    # FUNC: records
    # DESC: Exercises the actual disk loader for each edited scene revision.
    # ------------------=
    def records(self):
        self.path.write_text(json.dumps(self.document))
        return load('fixture', 'workspace', self.registry, str(self.path))

    # ------------------------=
    # FUNC: test_saved_edit_resize_and_action
    # DESC: Moves a saved control, resizes its live parent and invokes its original action.
    # ------------------=
    def test_saved_edit_resize_and_action(self):
        self.document['apps'][0]['screens'][0]['elements'][0]['children'][0]['frame']['x'] = 460
        records = self.records()
        self.adapter = ScreenBindings(self.root, records, {'panel': self.panel, 'save': self.button})
        self.root.update()
        self.assertEqual((self.button.winfo_x(), self.button.winfo_y()), (460, 380))
        self.root.geometry('800x600')
        self.root.update()
        self.assertEqual((self.panel.winfo_width(), self.panel.winfo_height()), (768, 548))
        self.assertEqual((self.button.winfo_x(), self.button.winfo_y()), (620, 500))
        self.assertEqual((self.button.winfo_width(), self.button.winfo_height()), (100, 32))
        self.button.invoke()
        self.assertEqual(self.actions, [1])
        for _ in range(100):
            self.adapter.schedule()
        pending = self.adapter.pending
        self.assertIsNotNone(pending)
        self.root.update()
        self.assertIsNone(self.adapter.pending)
        self.adapter.close()
        self.assertFalse(self.root.tk.call('after', 'info'))

    # ------------------------=
    # FUNC: test_per_button_appearance
    # DESC: Checks font metrics, inherited material layout, native action, and restoration after detaching.
    # ------------------=
    def test_per_button_appearance(self):
        from tkinter import ttk, font
        button = ttk.Button(self.panel, text='Default', command=lambda: self.actions.append(2))
        style = ttk.Style(self.root)
        style.layout('Accent.TButton', style.layout('TButton'))
        self.document['apps'][0]['screens'][0]['elements'][0]['children'][0]['appearance'] = {
            'family': 'IBM Plex Mono', 'pixels': 24, 'caption': 'Apply changes', 'surface': 'primary'}
        self.adapter = ScreenBindings(self.root, self.records(), {'panel': self.panel, 'save': button})
        assigned = button.cget('style')
        self.assertEqual(style.layout(assigned), style.layout('Accent.TButton'))
        actual = font.Font(root=self.root, font=style.lookup(assigned, 'font'))
        descriptor = self.root.tk.splitlist(style.lookup(assigned, 'font'))
        self.assertEqual((descriptor[0], int(descriptor[1])), ('IBM Plex Mono', -24))
        self.assertGreater(actual.metrics('linespace'), 16)
        self.assertEqual(button.cget('text'), 'Apply changes')
        button.invoke()
        self.assertEqual(self.actions, [2])
        self.adapter.close()
        self.assertEqual(str(button.cget('style')), '')
        self.assertEqual(button.cget('text'), 'Default')

    # ------------------------=
    # FUNC: test_live_label_keeps_data_binding
    # DESC: Exercises live updates and detachment with authored typography and a sapphire material.
    # ------------------=
    def test_live_label_keeps_data_binding(self):
        from infinity_uikit_artwork import COLORS
        state = tk.StringVar(value='Idle')
        label = tk.Label(self.panel, textvariable=state)
        original = label.cget('background')
        child = self.document['apps'][0]['screens'][0]['elements'][0]['children'][0]
        child.update(kind='label', appearance=dict(surface='raised', pixels=24))
        self.registry['save'] = ('panel', 'label')
        self.adapter = ScreenBindings(self.root, self.records(), {'panel': self.panel, 'save': label})
        self.assertEqual(label.cget('background'), COLORS['raised'])
        state.set('Busy')
        self.assertEqual(label.cget('text'), 'Busy')
        self.adapter.close()
        self.assertEqual(label.cget('background'), original)
        self.assertEqual(label.cget('text'), 'Busy')

    # ------------------------=
    # FUNC: test_field_skin_retains_native_value
    # DESC: Edits a bound field through its new skin and restores its original font and style.
    # ------------------=
    def test_field_skin_retains_native_value(self):
        from tkinter import ttk
        from infinity_uikit import workspace_controls
        style = ttk.Style(self.root)
        workspace_controls(self.root, style)
        item = self.document['apps'][0]['screens'][0]['elements'][0]['children'][0]
        item.update(kind='field', appearance=dict(surface='primary', family='IBM Plex Mono', pixels=22))
        self.registry['save'] = ('panel', 'field')
        value = tk.StringVar(value='A')
        entry = ttk.Entry(self.panel, textvariable=value)
        original = [str(entry.cget(key)) for key in ('style', 'font')]
        self.adapter = ScreenBindings(self.root, self.records(), {'panel': self.panel, 'save': entry})
        self.assertEqual(style.layout(entry.cget('style'))[0][0], style.layout('Accent.TButton')[0][0])
        entry.insert('end', 'B')
        self.assertEqual(value.get(), 'AB')
        self.adapter.close()
        self.assertEqual([str(entry.cget(key)) for key in ('style', 'font')], original)

    # ------------------------=
    # FUNC: test_invalid_binding_leaves_layout_intact
    # DESC: Rejects detached, missing, out-of-bounds and mistyped bindings before touching widgets.
    # ------------------=
    def test_invalid_binding_leaves_layout_intact(self):
        child = self.document['apps'][0]['screens'][0]['elements'][0]['children'][0]
        for key, value in [('id', 'unknown'), ('kind', 'field'), ('anchors', ['right', 'right'])]:
            original = child[key]
            child[key] = value
            with self.assertRaises(ValueError):
                self.records()
            child[key] = original
        child['frame']['width'] = 900
        with self.assertRaises(ValueError):
            self.records()
        self.assertEqual(self.button.winfo_manager(), 'pack')
        self.assertEqual(self.panel.winfo_manager(), 'pack')
        self.button.invoke()
        self.assertEqual(self.actions, [1])

    # ------------------------=
    # FUNC: test_density_and_small_window_clipping
    # DESC: Verifies odd physical dimensions and compact clipping follow the native resolver.
    # ------------------=
    def test_density_and_small_window_clipping(self):
        record = self.records()['save']
        self.assertEqual(resolve(record, 1217, 857, 2), dict(x=985, y=761, width=200, height=64))
        self.assertEqual(resolve(record, 20, 10), dict(x=0, y=0, width=20, height=10))
        self.assertIsNone(resolve(record, 0, 10))

    # ------------------------=
    # FUNC: test_adapter_preserves_application_events
    # DESC: Detaches its own resize callback while retaining the application's existing event handler.
    # ------------------=
    def test_adapter_preserves_application_events(self):
        events = []
        self.root.bind('<Configure>', lambda event: events.append(event.width), add='+')
        self.adapter = ScreenBindings(self.root, self.records(), {'panel': self.panel, 'save': self.button})
        self.root.update()
        self.adapter.schedule()
        self.adapter.close()
        self.assertIsNone(self.adapter.pending)
        events.clear()
        self.root.geometry('810x610')
        self.root.update()
        self.assertIn(810, events)

    # ------------------------=
    # FUNC: test_bad_live_hierarchy_is_atomic
    # DESC: Rejects an incorrectly parented live control without removing any existing geometry manager.
    # ------------------=
    def test_bad_live_hierarchy_is_atomic(self):
        unrelated = tk.Button(self.root)
        unrelated.pack()
        with self.assertRaises(ValueError):
            ScreenBindings(self.root, self.records(), {'panel': self.panel, 'save': unrelated})
        self.assertEqual(self.panel.winfo_manager(), 'pack')
        self.assertEqual(unrelated.winfo_manager(), 'pack')

    # ------------------------=
    # FUNC: test_parent_decoration_does_not_shift_scene
    # DESC: Keeps authored outer-box coordinates exact even when an existing panel has padding and borders.
    # ------------------=
    def test_parent_decoration_does_not_shift_scene(self):
        self.panel.configure(padx=13, pady=9, borderwidth=2, highlightthickness=1)
        self.adapter = ScreenBindings(self.root, self.records(), {'panel': self.panel, 'save': self.button})
        self.root.update()
        self.assertEqual((self.button.winfo_x(), self.button.winfo_y()), (492, 380))
        self.root.geometry('800x600')
        self.root.update()
        self.assertEqual((self.button.winfo_x(), self.button.winfo_y()), (652, 500))
        self.button.invoke()
        self.assertEqual(self.actions, [1])

    # ------------------------=
    # FUNC: test_malformed_catalogs
    # DESC: Reports corrupt schema as rejected input rather than an unhandled attribute error.
    # ------------------=
    def test_malformed_catalogs(self):
        for document in ([], {'version': 2}, {'version': 1, 'apps': None},
                         {'version': 1, 'apps': [None]},
                         {'version': 1, 'apps': [{'id': 'fixture', 'screens': [None]}]}):
            self.document = document
            with self.assertRaises(ValueError):
                self.records()


if __name__ == '__main__':
    unittest.main()

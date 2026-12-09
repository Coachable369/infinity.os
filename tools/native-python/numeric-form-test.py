#!/usr/bin/env python3
"""Behavioral native SDK form tests using the real Python handlers and publication calls."""
import importlib.util
import os
from pathlib import Path
import sys
import types

ROOT = Path(__file__).resolve().parents[2]

# ------------------------=
# FUNC: main
# DESC: Exercises reusable inputs, caller-owned functions, repeated arithmetic, error recovery, AI dispatch and bounds without treating generated text as proof.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE') == '1'
    spec = importlib.util.spec_from_file_location('controls', ROOT / 'tools/coder-update-behavior-test.py')
    probe = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(probe)
    controls = probe.Controls()
    native = types.ModuleType('_infinity_app')
    native.window, native.state, native.element = controls.window, controls.state, controls.element
    for name in ('choice', 'text_action', 'publish', 'event', 'done', 'yield_native'):
        setattr(native, name, lambda *args: True)
    sys.modules['_infinity_app'] = native
    sys.path.insert(0, str(ROOT / 'sdk/python'))
    import infinity as ui
    ui.run = controls.run
    calls = []
    # ------------------------=
    # FUNC: compute
    # DESC: Records actual application dispatch and returns an independent numeric operation.
    # ------------------=
    def compute(a, b):
        calls.append((a, b))
        return a * b
    assert ui._numeric_caption('x' * 32) == 'x' * 28 + '...'
    assert len(ui._numeric_caption('λ' * 32).encode('utf-8')) < 32
    ui.numeric_form('Product', ('A', 'B'), {'*': compute, '/': lambda a, b: a / b})
    for key in ('1', '.', '5', '*', '+/-', '6', '='):
        controls.click({key})
    assert controls.number() == -9 and calls == [(1.5, -6)]
    for key in ('Clear', '8', '/', '0', '='):
        controls.click({key.casefold()})
    assert controls.render.__self__.error and not controls.render.__self__.complete
    for key in ('Clear', '7', '*', '5', '='):
        controls.click({key.casefold()})
    assert controls.number() == 35 and calls[-1] == (7, 5)
    form = controls.render.__self__
    before = tuple(form.values)
    assert not form.handle({'kind': ui.CLOSE, 'id': 47}) and tuple(form.values) == before
    assert not form.handle({'kind': ui.CLICK, 'id': 999}) and tuple(form.values) == before
    assert form.handle({'kind': ui.AI, 'id': 47})  # same Clear handler
    form.render()
    assert controls.number() == 0 and form.values == ['0', '0']
    ui.numeric_form('Square', ('Value',), {'Square': lambda value: value * value})
    for key in ('9', 'Back', '4', '='):
        controls.click({key.casefold()})
    assert controls.number() == 16
    for fields, actions in (((), {'x': lambda: 1}), (('A',) * 5, {'x': lambda: 1}),
                            (('A',), {'Clear': lambda x: x}), (('A',), {'clear': lambda x: x}),
                            (('A',), {'X': lambda x: x, 'x': lambda x: x}), (('A',), {'x': None})):
        try:
            ui.numeric_form('Invalid', fields, actions)
        except ValueError:
            pass
        else:
            raise AssertionError('invalid form admitted')
    ui.numeric_form('Bounds', ('A', 'B', 'C', 'D'), {str(20 + n): lambda *args: sum(args) for n in range(8)})
    assert len(controls.elements) == 30  # disjoint native element identifiers
    ui.numeric_form('Unicode', ('Long field \u03bb' * 2,), {'Operation \u03bb' * 2: lambda value: value})
    assert all(len(text.encode('utf-8')) < 32 for _, text in controls.elements.values())
    for _ in range(40):
        controls.click({'9'})
    assert len(controls.render.__self__.values[0]) == 24
    controls.click({'+/-'})
    assert len(controls.render.__self__.values[0]) == 24
    print('Numeric form: callable dispatch, input, geometry, recovery and event bounds passed')

if __name__ == '__main__':
    main()

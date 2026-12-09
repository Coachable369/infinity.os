"""Execute generated Python handlers against native SDK-shaped controls.

This is host logic evidence only; installed pointer dispatch is a separate gate.
"""
import decimal
import pathlib
import runpy
import sys
import types


class Controls:
    # ------------------------=
    # FUNC: __init__
    # DESC: Records one generated application's controls and event callbacks.
    # ------------------=
    def __init__(self):
        self.elements = {}
        self.size = None
        self.render = self.handle = None

    # ------------------------=
    # FUNC: window
    # DESC: Records the actual generated window bounds.
    # ------------------=
    def window(self, title, width, height):
        self.size = (width, height)

    # ------------------------=
    # FUNC: state
    # DESC: Starts a native publication frame, retaining no stale controls.
    # ------------------=
    def state(self, *args):
        self.elements = {}

    # ------------------------=
    # FUNC: element
    # DESC: Rejects missing, overlapping identifiers and out-of-window controls.
    # ------------------=
    def element(self, kind, identifier, x, y, width, height, text):
        assert len(str(text).encode('utf-8')) < 32, ('native label capacity', identifier)
        assert identifier > 0 and identifier not in self.elements, ("duplicate ID", identifier)
        assert self.size and x >= 0 and y >= 0 and width > 0 and height > 0
        assert x + width <= self.size[0] and y + height <= self.size[1], ("outside window", identifier)
        self.elements[identifier] = (kind, str(text))
        return True

    # ------------------------=
    # FUNC: run
    # DESC: Retains generated callbacks for direct behavioral execution.
    # ------------------=
    def run(self, render, handle):
        self.render, self.handle = render, handle
        render()

    # ------------------------=
    # FUNC: click
    # DESC: Selects an actual exposed control and invokes its generated handler.
    # ------------------=
    def click(self, labels):
        matches = []
        for target in sorted(labels):
            matches = [key for key, (kind, label) in self.elements.items()
                       if kind == 3 and label.casefold() == target]
            if matches:
                break
        assert len(matches) == 1, ("missing or ambiguous control", labels, self.elements)
        if self.handle({"kind": 1, "id": matches[0], "token": 0}):
            self.render()

    # ------------------------=
    # FUNC: number
    # DESC: Reads the numeric result from the generated native display.
    # ------------------=
    def number(self):
        values = []
        for kind, label in self.elements.values():
            if kind == 2:
                try:
                    values.append(decimal.Decimal(label))
                except decimal.InvalidOperation:
                    pass
        assert len(values) == 1, ("missing or ambiguous numeric display", self.elements)
        return values[0]


# ------------------------=
# FUNC: main
# DESC: Exercises generated calculator input, arithmetic, recovery and repeated state changes.
# ------------------=
def main():
    controls = Controls()
    native = types.ModuleType("_infinity_app")
    native.window, native.state, native.element = controls.window, controls.state, controls.element
    for name in ("choice", "text_action", "publish", "event", "done", "yield_native"):
        setattr(native, name, lambda *args: True)
    sys.modules["_infinity_app"] = native
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "sdk/python"))
    import infinity
    infinity.run = controls.run
    runpy.run_path(sys.argv[1], run_name="__main__")
    assert controls.render and controls.handle
    operations = (("7", {"+", "add"}, "5", "12"),
                  ("9", {"-", "subtract", "−"}, "2", "7"),
                  ("6", {"*", "multiply", "×"}, "3", "18"),
                  ("8", {"/", "divide", "÷"}, "2", "4"),
                  ("1.5", {"+", "add"}, "2.25", "3.75"))
    for left, operation, right, expected in operations:
        controls.click({"c", "clear", "ac", "reset"})
        assert controls.number() == 0
        for character in left:
            controls.click({character})
        controls.click(operation)
        for character in right:
            controls.click({character})
        controls.click({"=", "equals"})
        assert controls.number() == decimal.Decimal(expected), (left, operation, right, controls.elements)
    controls.click({"c", "clear", "ac", "reset"})
    controls.click({"8"})
    controls.click({"/", "divide", "÷"})
    controls.click({"0"})
    controls.click({"=", "equals"})
    controls.click({"c", "clear", "ac", "reset"})
    assert controls.number() == 0
    print("Generated calculator handlers: input, arithmetic, decimals and error recovery passed")


if __name__ == "__main__":
    main()

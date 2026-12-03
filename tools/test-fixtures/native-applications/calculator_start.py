"""Working starter app for installed AI-update tests; contains no trigonometry."""
import infinity as ui

ROWS = (("7", "8", "9", "/"), ("4", "5", "6", "*"),
        ("1", "2", "3", "-"), ("C", "0", "=", "+"))
KEYS = tuple(key for row in ROWS for key in row)
value = "0"
left = None
operation = None
replace = True


# ------------------------=
# FUNC: calculate
# DESC: Applies the pending arithmetic operation and keeps errors visible until the next input.
# ------------------=
def calculate():
    global value, left, operation, replace
    try:
        right = float(value)
        if operation == "+":
            result = left + right
        elif operation == "-":
            result = left - right
        elif operation == "*":
            result = left * right
        elif operation == "/":
            result = left / right
        else:
            return
        value = format(result, ".12g")
    except (ValueError, ZeroDivisionError, OverflowError):
        value = "Error"
    left = None
    operation = None
    replace = True


# ------------------------=
# FUNC: render
# DESC: Renders the current number and the arithmetic keypad with native UIKit controls.
# ------------------=
def render():
    ui.state(True, False, value)
    ui.display(100, 20, 20, 280, 48, value)
    for row, keys in enumerate(ROWS):
        for column, key in enumerate(keys):
            ui.button(row * 4 + column + 1, 20 + column * 72,
                      84 + row * 62, 64, 50, key)
    ui.publish()


# ------------------------=
# FUNC: handle
# DESC: Updates the calculator from real native button events while retaining its current input between frames.
# ------------------=
def handle(event):
    global value, left, operation, replace
    if event["kind"] != ui.CLICK:
        return False
    index = event["id"] - 1
    if not 0 <= index < len(KEYS):
        return False
    key = KEYS[index]
    if key.isdigit():
        value = key if replace or value == "0" else value + key
        replace = False
    elif key == "C":
        value, left, operation, replace = "0", None, None, True
    elif key == "=":
        calculate()
    else:
        if left is not None and operation is not None and not replace:
            calculate()
        try:
            left = float(value)
        except ValueError:
            value, left = "0", 0.0
        operation = key
        replace = True
    return True


if __name__ == "__main__":
    ui.window("Calculator", 320, 100 + 62 * len(ROWS))
    ui.run(render, handle)

"""Native InfinityOS UIKit and capability-checked application control hooks.

Publish truthful state and legal actions; use the same handler for pointer and AI
events. Native services require an authenticated owner and explicit AI authority.
"""
from _infinity_app import window, state, choice, text_action, publish, event, done, yield_native
from _infinity_app import element as _element

CLICK, CLOSE, AI = 1, 2, 3

# ------------------------=
# FUNC: label
# DESC: Updates one native label with a stable positive element identifier.
# ------------------=
def label(identifier, x, y, width, height, text):
    return _element(1, identifier, x, y, width, height, text)

# ------------------------=
# FUNC: display
# DESC: Updates a themed inset UIKit display, not a host-rendered substitute.
# ------------------=
def display(identifier, x, y, width, height, text):
    return _element(2, identifier, x, y, width, height, text)

# ------------------------=
# FUNC: button
# DESC: Updates one real native button using shared pointer and theme behavior.
# ------------------=
def button(identifier, x, y, width, height, text):
    return _element(3, identifier, x, y, width, height, text)

# ------------------------=
# FUNC: run
# DESC: Shares pointer and AI handling and acknowledges actions only after publishing changed state.
# ------------------=
def run(render, handle):
    render()
    while True:
        message = event()
        if message is not None:
            if message["kind"] == CLOSE:
                return
            applied = bool(handle(message))
            if applied:
                render()
            if message["kind"] == AI:
                done(message["token"], applied)
        yield_native()


# ------------------------=
# FUNC: _numeric_caption
# DESC: Fits UTF-8 captions to native UIKit's byte-bounded labels without truncating stored values or computation inputs.
# ------------------=
def _numeric_caption(value, capacity=31):
    encoded = str(value).encode('utf-8')
    return str(value) if len(encoded) <= capacity else encoded[:capacity - 3].decode('utf-8', 'ignore') + '...'


class _NumericForm:
    # ------------------------=
    # FUNC: __init__
    # DESC: Binds bounded numeric fields to application-owned computations, without interpreting or inventing domain operations.
    # ------------------=
    def __init__(self, title, fields, actions):
        self.title, self.fields = str(title), tuple(fields)
        self.actions = tuple(actions.items())
        if not self.title or len(self.title.encode('utf-8')) > 47:
            raise ValueError('numeric_form title must contain 1-47 UTF-8 bytes')
        reserved = {'clear', 'reset', 'back', 'next', '=', '+/-', '.', *map(str, range(10))}
        if not 1 <= len(self.fields) <= 4 or not 1 <= len(self.actions) <= 8:
            raise ValueError('numeric_form requires 1-4 fields and 1-8 actions')
        if any(not isinstance(label, str) or not label or len(label) > 24 for label in self.fields):
            raise ValueError('numeric_form field labels must contain 1-24 characters')
        if any(not isinstance(label, str) or not label or len(label) > 24
               or label.casefold() in reserved or not callable(function) for label, function in self.actions):
            raise ValueError('numeric_form actions need distinct labels and callable computations; Clear and Equals are built in')
        if len({label.casefold() for label, _ in self.actions}) != len(self.actions):
            raise ValueError('numeric_form action labels must be distinct')
        self.keys = ('7', '8', '9', 'Back', '4', '5', '6', 'Clear',
                     '1', '2', '3', '+/-', '0', '.', 'Next', '=')
        self.height = 376 + ((len(self.actions) + 3) // 4) * 48
        self.reset()

    # ------------------------=
    # FUNC: reset
    # DESC: Clears operands, result and errors and selects the first application computation.
    # ------------------=
    def reset(self):
        self.values = ['0'] * len(self.fields)
        self.fresh = [True] * len(self.fields)
        self.active, self.selected = 0, 0
        self.output, self.error, self.complete = '0', '', False

    # ------------------------=
    # FUNC: render
    # DESC: Composes existing sapphire UIKit controls with disjoint identifiers and fixed spacing; pointer and AI share the same actions.
    # ------------------=
    def render(self):
        description = '; '.join(name + '=' + value for name, value in zip(self.fields, self.values))
        state(True, False, description + '; result=' + self.output)
        display(1, 16, 16, 416, 40, self.output)
        width = (416 - 8 * (len(self.fields) - 1)) // len(self.fields)
        for index, name in enumerate(self.fields):
            identifier = 20 + index
            text = ('> ' if index == self.active else '') + name + ': ' + self.values[index]
            button(identifier, 16 + index * (width + 8), 68, width, 40, _numeric_caption(text, min(31, width // 8)))
            choice(identifier, 'numeric.field.' + str(index), _numeric_caption('Edit ' + name))
        for index, text in enumerate(self.keys):
            identifier = 40 + index
            button(identifier, 16 + index % 4 * 106, 120 + index // 4 * 48, 98, 40, text)
            choice(identifier, 'numeric.key.' + str(index), text)
        for index, (text, _) in enumerate(self.actions):
            identifier = 80 + index
            button(identifier, 16 + index % 4 * 106, 324 + index // 4 * 48, 98, 40, _numeric_caption(text))
            choice(identifier, 'numeric.action.' + str(index), _numeric_caption(text))
        hint = self.error or (self.actions[self.selected][0] + ' selected. Enter values, then =')
        label(2, 16, self.height - 40, 416, 24, _numeric_caption(hint))
        publish()

    # ------------------------=
    # FUNC: handle
    # DESC: Applies bounded numeric editing and invokes only the supplied computation; arithmetic errors retain editable operands for recovery.
    # ------------------=
    def handle(self, message):
        if message.get('kind') not in (CLICK, AI):
            return False
        identifier = message.get('id', 0)
        if 20 <= identifier < 20 + len(self.fields):
            self.active = identifier - 20
            self.output, self.complete = self.values[self.active], False
            return True
        if 80 <= identifier < 80 + len(self.actions):
            if self.complete and not self.error:
                self.values[0] = self.output
            self.selected, self.active = identifier - 80, min(1, len(self.fields) - 1)
            self.fresh[self.active] = True
            self.complete, self.error = False, ''
            return True
        if not 40 <= identifier < 40 + len(self.keys):
            return False
        key = self.keys[identifier - 40]
        if key == 'Clear':
            self.reset()
        elif key == 'Next':
            self.active = (self.active + 1) % len(self.fields)
            self.output, self.complete = self.values[self.active], False
        elif key == '=':
            import math
            try:
                arguments = tuple(float(value) for value in self.values)
                if not all(math.isfinite(value) for value in arguments):
                    raise ValueError('Enter finite numbers')
                result = self.actions[self.selected][1](*arguments)
                if not isinstance(result, (int, float)) or not math.isfinite(result):
                    raise ValueError('The operation must return a finite number')
                self.output = format(result, '.12g')
                self.error, self.complete = '', True
            except (ArithmeticError, ValueError, TypeError) as error:
                self.output, self.error, self.complete = 'Error', str(error)[:80], False
        else:
            if self.complete:
                self.reset()
            value = '0' if self.fresh[self.active] else self.values[self.active]
            if key == 'Back':
                value = value[:-1] if len(value) > 1 else '0'
                if value in ('', '-'):
                    value = '0'
            elif key == '+/-':
                value = value[1:] if value.startswith('-') else '-' + value if len(value) < 24 else value
            elif key == '.':
                if '.' not in value and len(value) < 24:
                    value += '.'
            elif len(value) < 24:
                value = ('-' if value.startswith('-') else '') + key if value in ('0', '-0') else value + key
            self.values[self.active], self.fresh[self.active] = value, False
            self.output, self.error = value, ''
        return True


# ------------------------=
# FUNC: numeric_form
# DESC: Runs a native numeric utility using existing domain functions and reusable input, layout, arithmetic-error recovery and authorized event dispatch.
# ------------------=
def numeric_form(title, fields, actions):
    form = _NumericForm(title, fields, actions)
    window(form.title, 448, form.height)
    run(form.render, form.handle)

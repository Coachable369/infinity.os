"""Exact source transition for replaying pre-Ariaes releases. Never translate measured hashes."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
MANIFEST = ROOT/'ariaes-source-transition.json'
PIN = '52f38e418f5e4cd00e75c6f4e07890f126b637b8fc03dcc87a70fc7a5b2341a1'
RENAMED = {'src/orbit.rs':'src/ariaes.rs', 'src/bin/orbit.rs':'src/bin/ariaes.rs',
           'bench/replay_orbit.py':'bench/replay_ariaes.py'}


# ------------------------=
# FUNC: read_transition
# DESC: Authenticate the finite list of source-only changes before interpreting old manifests.
# ------------------=
def read_transition():
    raw = MANIFEST.read_bytes()
    if hashlib.sha256(raw).hexdigest() != PIN:
        raise ValueError('Ariaes source transition manifest mismatch')
    return json.loads(raw)


TRANSITION = read_transition()


# ------------------------=
# FUNC: current_pins
# DESC: Advance only exact historical source pins. Keep all data, executable and weight pins verbatim.
# ------------------=
def current_pins(original, prefix=''):
    expected = {}
    for key, pin in original.items():
        if key.startswith(prefix):
            relative = key[len(prefix):]
            change = TRANSITION.get(relative)
            key = prefix + RENAMED.get(relative, relative)
            if change and change[0] == pin:
                pin = change[1]
        if key in expected:
            raise ValueError('duplicate source identity')
        expected[key] = pin
    return expected


# ------------------------=
# FUNC: current_panel
# DESC: Apply the source transition to a copy of a historical ACF lock before comparing actual measurements.
# ------------------=
def current_panel(panel):
    return dict(panel, files_sha=current_pins(panel['files_sha'], 'LLM/'))

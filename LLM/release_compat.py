"""Exact source transition for replaying pre-Aries releases. Never translate measured hashes."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
MANIFEST = ROOT/'aries-source-transition.json'
PIN = '98fb357c7721c80b49c2791358fc16b2aecf5d3a610adfb552bc73c1a36eb35a'
RENAMED = {'src/orbit.rs':'src/aries.rs', 'src/bin/orbit.rs':'src/bin/aries.rs',
           'bench/replay_orbit.py':'bench/replay_aries.py'}


# ------------------------=
# FUNC: read_transition
# DESC: Authenticate the finite list of source-only changes before interpreting old manifests.
# ------------------=
def read_transition():
    raw = MANIFEST.read_bytes()
    if hashlib.sha256(raw).hexdigest() != PIN:
        raise ValueError('Aries source transition manifest mismatch')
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

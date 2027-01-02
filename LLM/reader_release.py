"""Versioned local inference layers. Never alter the native checkpoint registry."""
import hashlib
from release_compat import current_pins
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
PATCH_PIN = '4a2e9234641656689bb22db91e930f26949d350d3b3af6e31aee5bb848b456a9'
REGISTRY = ROOT/'artifacts/readers.json'
RELEASES = ROOT/'artifacts/readers'


# ------------------------=
# FUNC: security_pins
# DESC: Reconcile exact pre/post source identities without editing a release, model or assessment.
# ------------------=
def security_pins(original):
    changes = json.loads((ROOT/'dam-security-v2.json').read_bytes())
    if set(changes)!={'dam.py','dam_route.py','dam_learning.py','reader_release.py','bench/dam_study.py','bench/dam_guard.py'}:
        raise ValueError('unknown security update')
    # The loader is the trust root. Exclude only its own new digest to avoid a cycle.
    sealed = dict(changes)
    sealed['reader_release.py'] = sealed['reader_release.py'][:1]
    if hashlib.sha256(json.dumps(sealed,sort_keys=True).encode()).hexdigest()!=PATCH_PIN:
        raise ValueError('security update manifest mismatch')
    pins = original.copy()
    for name,(before,after) in changes.items():
        if name in pins:
            if pins[name]!=before:
                raise ValueError('security update base mismatch')
            pins[name] = after
    return pins


# ------------------------=
# FUNC: digest
# DESC: Check immutable assets without copying a complete specialist bank into memory.
# ------------------=
def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f,'sha256').hexdigest()


# ------------------------=
# FUNC: assets
# DESC: Bind the exact decision implementation, local training manifests, bridges and CPU workers.
# ------------------=
def assets():
    files = ['reader_release.py','guarded.py','adaptive.py','adaptive_cli.py','pathways.py','dam.py',
             'dam_route.py','dam_causal.py','dam_learning.py','experimental12.py','fabric_actions.py',
             'fabric_action_reader.py','verbal.py','activation.py','contextual.py','narrative.py',
             'bench/results/context12/activation.json','bench/results/context12/story.json',
             'bench/results/context12/fit.json','bench/results/dam/causal-0.1.0.json',
             'bench/results/dam/cpp-0.1.0.json']
    files += sorted(str(p.relative_to(ROOT)) for p in (ROOT/'acf').glob('*.py'))
    return {name:digest(ROOT/name) for name in files}


# ------------------------=
# FUNC: resolve
# DESC: Validate the selected reader release before loading code-dependent components.
# ------------------=
def resolve(version=None):
    from versions import read,semver
    data = read(REGISTRY)
    version = data['promoted'] if version is None else version
    semver(version)
    record = data['versions'][version]
    folder = RELEASES/version
    if digest(folder/'release.json')!=record['sha256']:
        raise ValueError('reader manifest mismatch')
    release = read(folder/'release.json')
    native = read()
    entry = native['versions'][release['base']]
    expected = security_pins(release['assets']) if version=='0.12.0' else release['assets']
    if (release['version']!=version or current_pins(expected)!=assets()
            or release['pair']!=[entry['model'],entry['bank']]
            or release['base']!=native['promoted'] or not release['passed']):
        raise ValueError('incompatible reasoning layer')
    return folder,release


# ------------------------=
# FUNC: load
# DESC: Rehydrate immutable aggregate training statistics with no personal or persistent write capability.
# ------------------=
def load(path,pin):
    from dam import Memory,PAIR,LIMIT,FORMAT,sketch
    from dam_route import Index
    from guarded import Guarded
    with path.open('rb') as f:
        raw = f.read(1048577)
    if len(raw)>1048576 or hashlib.sha256(raw).hexdigest()!=pin:
        raise ValueError('changed training profile')
    data = json.loads(raw)
    if data['format']!=FORMAT or data['pair']!=list(PAIR) or not 0<len(data['rows'])<=LIMIT:
        raise ValueError('incompatible profile')
    items = []
    for i,(at,to,domain,kind,terms,wins,losses,cost,confidence) in enumerate(data['rows']):
        if (kind not in ('procedural','causal','analogical') or
                (at!='r:compare' and not at.startswith('p:'))):
            raise ValueError('invalid starter pathway')
        m = Memory(at,to,domain,kind,tuple(terms),sketch(terms),'verified','training'+str(i),
                   wins,losses,confidence,cost,0)
        m.validate()
        items.append(m)
    if len({m.key for m in items})!=len(items):
        raise ValueError('repeated starter row')

    class Frozen(Index):
        # ------------------------=
        # FUNC: snapshot
        # DESC: Provide one in-memory generation with no credentials or access to a private journal.
        # ------------------=
        def snapshot(self):
            return 1,0,tuple(items)

        # ------------------------=
        # FUNC: check
        # DESC: Reject use after the immutable view is detached by its owner.
        # ------------------=
        def check(self):
            if self.store is not self or self.rev!=1:
                raise PermissionError('invalid training view')

    index = Frozen.__new__(Frozen)
    index.__init__(index)
    reader = Guarded()
    reader.index = index
    return reader

"""Bind the promoted host reader to the reviewed CPU build and its immutable parent."""
from release_compat import current_pins
from reader_release import ROOT, digest, resolve

VERSION = '0.13.0'
PARENT = '0.12.0'
BINARY = ROOT.parent/'build/ariaes/pose-review/release/ariaes-pose-review'


# ------------------------=
# FUNC: sources
# DESC: Identify runtime code and model inputs independently of local QA and training scripts.
# ------------------=
def sources():
    paths = [ROOT/name for name in ('reader_dispatch.py','pose_release.py','pose_reader.py','nsg.py',
                                    'semantics.json','amhr_binding.json','amhr_policy.json','cag16.json')]
    for prefix in ('semantic_', 'aca_', 'ali_', 'ard_', 'cag_', 'amhr_', 'nsg_'):
        paths.extend(ROOT.glob(prefix+'*.py'))
    paths.extend(p for p in (ROOT/'pose_review').iterdir() if p.suffix in ('.rs','.toml','.lock'))
    paths.extend(ROOT/'src'/name for name in ('structure.rs','perspective.rs','vision.rs','walk.rs','spatial_transfer.rs','ariaes.rs'))
    return {str(p.relative_to(ROOT)):digest(p) for p in sorted(set(paths))}


# ------------------------=
# FUNC: open_verified
# DESC: Verify both sides of the reader stack before executing the pinned geometry worker.
# ------------------=
def open_verified(release):
    _,base = resolve(PARENT)
    if (release['version']!=VERSION or release['parent']!=PARENT or release['profile']!=base['profile']
            or current_pins(release['sources'])!=sources() or release['worker']!=digest(BINARY)):
        raise ValueError('unverified pose reader, assets or CPU build')
    from nsg_reader import open_reader, models
    from pose_reader import PoseReader
    return PoseReader(open_reader(),models())

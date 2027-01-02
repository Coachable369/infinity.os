"""Exact paired release pins for the registered reader transition. No score or asset exceptions."""
from qa14_base import require
from reader_release import resolve
from release_compat import current_pins
from pose_release import sources, BINARY
from reader_release import digest

TRANSITION = {
    'LLM/artifacts/readers.json': ('83ecb561121cf0a2d3471dc14ff1aba3d7ff356f141541f49628593f8eeb4517',
                                  '6dabc39f5e86304d0a68c268bb9693fe87209244ca121b505ea967a4194b3bd2'),
    'LLM/reader_dispatch.py': ('c88de860e5949d19feb969762119a04c14f21f659133c9aaedf9c1ea630ad9c0',
                               'aa8456a2cd39b7a60c239303c3bbdc4dd170c60e03dd0f01cb39eff362877b5b'),
    'LLM/bench/qa14_base.py': ('93da7d0df351ac44e35669736ad06c3fa6ed03f395b2828a04e8dd10b7e3f6fa',
                               '248c8e27b84d1c473b370c268235ef4075dbfd1906153c043f9487f17d085aaa'),
}


# ------------------------=
# FUNC: verify_transition
# DESC: Check the whole transition, including old and new version identities, and all remaining assets.
# ------------------=
def verify_transition(before,after):
    expected = before.copy()
    for name,(old,new) in TRANSITION.items():
        require(expected[name]==old)
        expected[name]=new
    require(current_pins(expected,'LLM/')==after)
    _,active=resolve()
    _,previous=resolve('0.12.0')
    require(active['version']=='0.13.0' and active['parent']==previous['version'])
    require(active['profile']==previous['profile'] and current_pins(active['sources'])==sources())
    require(active['worker']==digest(BINARY))

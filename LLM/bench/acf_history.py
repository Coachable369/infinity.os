"""Run unchanged four-form assessment, transfer panels and +10 gate with the frozen research reader."""
import json
import os
from acf_replica import identity,panel,ROOT,read,digest
from acf_verify import RECHECK as LOCK
from acf.reader import Reader
from replay12 import run

from release_compat import current_panel

if __name__=='__main__':
    lock = read(LOCK)
    if identity(lock['seed'],panel(lock['seed']))!=current_panel(lock):
        raise ValueError('unlocked reader')
    engine = Reader()
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    try:
        run(engine,ROOT/'acf/reader.py')
        record = read(out/'scores.json')
        if len(record['forms'])!=4 or not all(r['gate']['passed'] for r in record['forms']):
            raise ValueError('missing qualification')
        summary = dict(build=out.name,lock=digest(LOCK),report=digest(out/'scores.json'),
                       requests=engine.requests,explored=engine.explored,cycles=engine.cycles,
                       promoted=False,native=False,human_iq=None,forms=[])
        for r in record['forms']:
            indices = {k:[r[arm][k]['human']['scores']['total']['norm_score'] for arm in ('before','after')]
                       for k in ('unassisted','assisted','augmented')}
            summary['forms'].append(dict(form=r['form'],index=indices,gate=r['gate']))
        (out/'history.json').write_text(json.dumps(summary,indent=2)+'\n')
    finally:
        engine.close()

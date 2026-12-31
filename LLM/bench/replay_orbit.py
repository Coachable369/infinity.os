"""Replay both cognitive forms after a native inference change, including the untouched default paths."""
import os
import json
from standard import ROOT, PARENT, OUT, assess, read, locked, score
from confirm import generate

# ------------------------=
# FUNC: replay
# DESC: Compare every old decision and metric while allowing only raw timing samples to vary.
# ------------------=
def replay():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    replication = read(OUT/'replication.json')
    bank = ROOT/'runs'/read(OUT/'core.json')['build']
    results = []
    for sheet,expected in [(locked(folder/'primary'),read(OUT/'augmented.json')),
                           (generate(folder,replication['seed']),replication['after'])]:
        fresh = assess(sheet,PARENT,bank,True)
        for key in ("build","hermes","hermes_build","human_iq","gate"):
            expected.pop(key,None)
        times = {}
        for mode in ('unassisted','assisted','augmented'):
            if score(sheet,fresh[mode]['raw'])!=expected[mode]['domains']:
                raise ValueError((sheet['policy'],mode))
            old,new = [record[mode]['raw']['speed'].pop('elapsed_ns') for record in (expected,fresh)]
            times[mode] = [old[-1],new[-1]]
        if expected!=fresh:
            raise ValueError([key for key in fresh if fresh[key]!=expected.get(key)])
        results.append(dict(form=fresh['form'],same_decisions=True,elapsed_ns=times))
    (folder/'replay.json').write_text(json.dumps(results,indent=2)+'\n')
    print(results)

if __name__=='__main__':
    replay()

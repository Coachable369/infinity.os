"""Guarded local experiments. The command has no credentials or access to personal profiles."""
import argparse
import json
import sys

from adaptive import inspect
from dam import point
from guarded import Guarded
from pathways import Problem


# ------------------------=
# FUNC: evolution
# DESC: Compare one authorized junction across retained generations without exporting associated terms or keys.
# ------------------=
def evolution(store,junction,earlier):
    point(junction)
    revision,_,current = store.snapshot()
    if type(earlier)!=int or not 0<earlier<revision:
        raise ValueError('invalid comparison')
    previous = store.snapshot(earlier)[2]
    before,after = ({m.key:m for m in rows if m.junction==junction} for rows in (previous,current))
    changes = []
    for key in sorted(before.keys() | after.keys()):
        old,new = before.get(key),after.get(key)
        if new==old:
            continue
        item = new or old
        changes.append(dict(to=item.decision,kind=item.kind,before=old.strength if old else None,
                            after=new.strength if new else None,contested=bool(new and new.contested)))
    return dict(at=junction,earlier=earlier,current=revision,changes=changes)


# ------------------------=
# FUNC: inspect_evolution
# DESC: Render a bounded terminal view of learned, weakened, quarantined and removed pathways.
# ------------------=
def inspect_evolution(store,junction,earlier):
    view = evolution(store,junction,earlier)
    lines = [f"{junction}   revisions {earlier} → {view['current']}   {len(view['changes'])} changes"]
    for change in view['changes'][:48]:
        values = ['—' if change[k] is None else f"{change[k]:+.3f}" for k in ('before','after')]
        flag = '  quarantined' if change['contested'] else ''
        lines.append(f"  ↳ {change['to']:24}  {values[0]:>6} → {values[1]:>6}   {change['kind']}{flag}")
    return '\n'.join(lines)


# ------------------------=
# FUNC: analyze
# DESC: Run a typed design or choice through the guarded reader and expose only local diagnostic data.
# ------------------=
def analyze(engine,payload,problem):
    if len(payload)>8192:
        raise ValueError('input quota')
    if not problem:
        v = engine.batch([payload])[0]
        return dict(choice=None if not v else int(v<0),reconsidered=engine.last is not None)
    d = json.loads(payload)
    task = Problem(d['domain'],tuple(d['cues']),tuple((tuple(x),tuple(y)) for x,y in d['examples']),
                   tuple(d['query']),d.get('depth',3))
    result = engine.reason(task)
    return dict(value=result.value,path=result.path,cycles=result.stats['cycles'],
                stop=result.stats['stop'],retry=result.stats.get('retry',False))


# ------------------------=
# FUNC: main
# DESC: Inspect actual pathways in a profile-free session, leaving personal learning to an authorized host.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('input')
    parser.add_argument('--inspect',action='store_true')
    parser.add_argument('--problem',action='store_true')
    args = parser.parse_args()
    engine = Guarded()
    try:
        try:
            answer = analyze(engine,args.input,args.problem)
        except (KeyError,ValueError,TypeError,RecursionError) as exc:
            parser.error(str(exc))
        if args.inspect:
            print(inspect(engine.last) or 'ACF retained the original decision.',file=sys.stderr)
        print(json.dumps(answer))
    finally:
        engine.close()

if __name__=='__main__':
    main()

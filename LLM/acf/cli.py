"""Opt-in terminal diagnostics. Read-only, with no identity or profile capabilities by default."""
import argparse
import json
import sys
from .engine import Fabric,Goal,MODES
from .native import Native
from .graph import Budget

# ------------------------=
# FUNC: view
# DESC: Format a bounded path as a terminal-native tree, omitting prompt content and private tensors.
# ------------------=
def view(result,selected=0):
    rows = result.trace
    lines = ['Ariaes   /   Cognitive Fabric      '+result.stats['strategy'],
             '  signal    pathway                                  source']
    for i,row in enumerate(rows):
        lead = '›' if i==selected else ' '
        lines.append(f'{lead} {row.signal:6.3f}    {" → ".join(row.path):<40} {row.origin}  {row.decision}')
    if rows:
        r = rows[selected]
        lines.append(f'Focus  {r.path[-1]}    support {r.usefulness:.4f}    depth {len(r.path)-1}')
    m = result.stats
    lines.append(f"{m['cycles']} rounds   {m['active_specialists']} experts   {m['bridges']} bridges   {m['wall_ms']:.2f} ms   {m['stop']}")
    lines.append('Bridge calls  '+', '.join(m.get('bridges_used',[])))
    return '\n'.join(lines)

# ------------------------=
# FUNC: main
# DESC: Inspect alternatives, navigate a live trace and compare strategies without a shell interpreter.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('intent')
    parser.add_argument('choices',nargs='*')
    parser.add_argument('--kind',choices=('analogy','cause','effect','solution','choice'),default='choice')
    parser.add_argument('--mode',choices=MODES,default='full')
    parser.add_argument('--avoid',action='append',default=[])
    parser.add_argument('--task',action='store_true')
    parser.add_argument('--reader',action='store_true')
    parser.add_argument('--inspect',action='store_true')
    parser.add_argument('--steps',type=int,default=8)
    args = parser.parse_args()
    if args.reader:
        if args.choices or args.inspect or args.task or args.avoid or args.mode!='full' or args.steps!=8:
            parser.error('reader expects one complete choice prompt')
        from .reader import Reader
        reader = Reader()
        try:
            v = reader.batch([args.intent])[0]
            print(json.dumps(dict(choice=None if not v else int(v<0),explored=reader.explored,cycles=reader.cycles)))
        finally:
            reader.close()
        return
    goal = Goal(args.intent,tuple(args.choices),args.kind if args.choices else 'explore',forbidden=tuple(args.avoid))
    context = None
    if args.task:
        from .tasks import parse_task
        goal,context = parse_task(args.intent)
    native = Native()
    try:
        fabric = Fabric(native)
        mode = args.mode
        result = fabric.decide(goal,mode=mode,context=context,budget=Budget(steps=args.steps))
        if not args.inspect:
            print(json.dumps(dict(response=result.response(),choice=result.index,scores=result.scores,stats=result.stats)))
            return
        focus = 0
        while True:
            print(view(result,focus))
            print(json.dumps(result.response(),ensure_ascii=True))
            if not sys.stdin.isatty():
                break
            cmd = input('n next   p previous   b parent   m compare mode   q exit > ').strip()
            if cmd=='q':
                break
            if cmd=='m':
                mode = MODES[(MODES.index(mode)+1)%len(MODES)]
                result = fabric.decide(goal,mode=mode,context=context,budget=Budget(steps=args.steps))
                focus = 0
            elif result.trace:
                if cmd=='b':
                    parent = result.trace[focus].path[:-1]
                    focus = next((i for i,s in enumerate(result.trace) if s.path==parent),focus)
                else:
                    focus = (focus+(1 if cmd=='n' else -1))%len(result.trace)
    finally:
        native.close()

if __name__=='__main__':
    main()

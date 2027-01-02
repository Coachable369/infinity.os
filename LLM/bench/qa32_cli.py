"""Exercise the actual host CLI in both modes and verify predictions and typed proofs."""
import subprocess
import sys
import json
from pathlib import Path
from qa32_eval import (output,require,folder,ROOT,digest,read,save,prompts,COMMITMENT,audit26,
                       PIN,QUANTITIES,EVIDENCE)


# ------------------------=
# FUNC: exercise
# DESC: Replay every changed historical item, both orders, and novel option-free controls.
# ------------------=
def exercise(out,closed):
    guard=audit26()
    model=folder(84835)/'language.bin'
    rules=folder(84857)/'projections.json'
    evidence=folder(85858)/'evidence.bin'
    quantities=folder(86532)/'quantity.bin'
    require(digest(evidence)==EVIDENCE and digest(quantities)==QUANTITIES)
    args=[sys.executable,'-Bu',str(ROOT/'reading_cli.py'),str(model),str(rules),'--evidence',str(evidence),
          '--quantities',str(quantities)]
    lines=[]
    old=[]
    new=[]
    for form,pin,prior,kind in [(folder(85572),COMMITMENT,folder(86686)/'preservation.json','old'),
                                (folder(86456),PIN,folder(86699)/'full.json','recent')]:
        q=prompts(form,pin)
        p=read(prior)['predictions']
        v=read(closed/(kind+'.json'))['predictions']
        for s,a,b in zip(q,p,v,strict=True):
            if a!=b:
                lines.append(s)
                old.append(a)
                new.append(b)
    require(len(lines)>=6)
    open_cases=['Arlo has 8 gems and 2 seeds. Sol owns 41 seeds and 18 gems. How many more seeds than gems does Sol have?',
                'A printer made 63 pages in total in 7 hours. How many pages per hour?',
                '6 bulbs died outside. We had 49 bulbs initially. How many bulbs remain?']
    stats={}
    for name,flags,expected in [('legacy',[],old),('verified',['--verify'],new)]:
        stream=lines+(open_cases if flags else [])
        p=subprocess.run(args+flags,input='\n'.join(stream)+'\n',capture_output=True,text=True,check=True,timeout=100)
        rows=[json.loads(s) for s in p.stdout.splitlines()]
        require(len(rows)==len(stream))
        require([row['margin'] for row in rows[:len(lines)]]==expected)
        if flags:
            require([row.get('value') for row in rows[len(lines):]]==[23,9,43])
        stats[name]=dict(n=len(rows),answered=sum(bool(r.get('margin')) for r in rows))
    require(audit26()==guard)
    save(out,'cli',stats)
    print(stats)


if __name__=='__main__':
    exercise(output(),Path(sys.argv[1]))

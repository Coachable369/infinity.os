"""Audit both opt-in reader modes on changed items and reversed answer choices."""
import json
import re
import subprocess
import sys
from qa33_eval import output,require,folder,ROOT,digest,read,save,audit26,BINARY
from matched import panel
from pose_reader import parse_views


# ------------------------=
# FUNC: exercise
# DESC: Compare cold CLI margins with sealed batch margins and check option symmetry and replay.
# ------------------=
def exercise(out,pin,history):
    guard=audit26()
    require(guard==read(folder(89402)/'baseline.json')['pins'] and digest(BINARY)==pin)
    questions=list(dict.fromkeys(q for t in panel()[0] for q in t.prompts))
    old,new=[read(folder(i)/'CAG.json')['margins'] for i in (88784,history)]
    require(len(old)==len(new)==6570)
    changes=[i for i,(x,y) in enumerate(zip(old,new)) if x!=y]
    require(len(changes)==3 and max(changes)<len(questions))
    lines=[questions[i] for i in changes]
    reversed_lines=[re.sub(r'A\) Yes B\) No','A) No B) Yes',q,flags=re.I) for q in lines]
    for q,s in zip(lines,reversed_lines):
        sign,v=parse_views(q)
        require(parse_views(s)==(-sign,v))
    args=[sys.executable,'-Bu',str(ROOT/'reading_cli.py'),str(folder(84835)/'language.bin'),
          str(folder(84857)/'projections.json'),'--evidence',str(folder(85858)/'evidence.bin'),
          '--quantities',str(folder(86532)/'quantity.bin'),'--verify']
    requests=lines+reversed_lines+lines[:1]
    for margins,flags in [(old,[]),(new,['--roll-sha256',pin])]:
        data=subprocess.check_output(args+flags,input='\n'.join(requests)+'\n',text=True)
        rows=[json.loads(x) for x in data.splitlines()]
        expected=[margins[i] for i in changes]
        expected+= [-x for x in expected]+expected[:1]
        require([x['margin'] for x in rows]==expected)
        require([x['choice'] for x in rows]==[int(x<0) for x in expected])
    require(audit26()==guard)
    save(out,'cli',dict(worker=pin,history=history,per_mode=len(requests),modes=2))


if __name__=='__main__':
    exercise(output(),sys.argv[1],int(sys.argv[2]))

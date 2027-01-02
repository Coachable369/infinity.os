"""End-to-end opt-in, independent process replay and isolation checks."""
import json
import subprocess
import sys
from qa34_eval import ROOT,BASE,output,require,folder,read,digest,save,audit26


# ------------------------=
# FUNC: exercise
# DESC: Verify exact typed values and positions through the user-facing CPU entry point.
# ------------------=
def exercise(out):
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    lock=read(path)
    require(audit26()==lock['before'])
    args=[sys.executable,'-Bu',str(ROOT/'reading_cli.py'),str(folder(84835)/'language.bin'),
          str(folder(84857)/'projections.json'),'--evidence',str(folder(85858)/'evidence.bin'),
          '--quantities',str(folder(86532)/'quantity.bin'),'--verify','--relations','--roll-sha256',lock['binary']]
    q='One Vim buys 5 Tes. Each Tes buys 13 Rus. How many Rus for 3 Vim?'
    lines=[q,q+' A) 195 B) 15 Answer A or B.',q+' A) 15 B) 195 Answer A or B.',
           q+' A) 15 B) 10 Answer A or B.','How many Rus for 3 Vim?',
           'Start with 18. Subtract 3, then triple it. Finally add 7. What value remains?']
    arms=[]
    for flags in ([],['--compose'],['--compose']):
        p=subprocess.run(args+flags,text=True,input='\n'.join(lines)+'\n',check=True,capture_output=True,timeout=90)
        arms.append([json.loads(s) for s in p.stdout.splitlines()])
    prior,new,replay=arms
    save(out,'cli',dict(prior=prior,new=new,replay=replay))
    require(new==replay and len(new)==len(lines))
    require(int(new[0]['value'])==195 and int(new[-1]['value'])==52)
    require([d['choice'] for d in new[1:4]]==[0,1,None] and new[4]['value'] is None)
    require(all(a['margin']==0 for a in prior[1:4]) and audit26()==lock['before'])


if __name__=='__main__':
    exercise(output())

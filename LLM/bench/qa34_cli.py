"""Exercise independent host processes, swapped alternatives and unsupported claims."""
import json
import subprocess
import sys
from qa34_eval import ROOT,BASE,output,require,folder,read,digest,save,audit26


# ------------------------=
# FUNC: exercise
# DESC: Verify order binding, proof orientation, pin compatibility, state isolation and restart.
# ------------------=
def exercise(out):
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    baseline=read(path)
    require(audit26()==baseline['before'])
    args=[sys.executable,'-Bu',str(ROOT/'reading_cli.py'),str(folder(84835)/'language.bin'),
          str(folder(84857)/'projections.json'),'--evidence',str(folder(85858)/'evidence.bin'),
          '--quantities',str(folder(86532)/'quantity.bin'),'--verify','--roll-sha256',baseline['binary']]
    stem='The dock is east of the mill. The inn is north of the dock. How can I travel from the mill to the inn?'
    q='Is Zoe a pilot?'
    cases=[stem+' A) e,n B) n,e Answer A or B.',stem+' A) n,e B) e,n Answer A or B.',
           stem+' A) s,w B) w,s Answer A or B.',stem,'Zoe is a scout. Every scout is a pilot. '+q,
           q,'A printer made 63 pages in total in 7 hours. How many pages per hour?']
    results=[]
    for flags in ([],['--relations'],['--relations']):
        run=subprocess.run(args+flags,text=True,input='\n'.join(cases)+'\n',timeout=90,check=True,capture_output=True)
        results.append([json.loads(s) for s in run.stdout.splitlines()])
    old,new,replay=results
    require(len(new)==len(old)==len(cases) and new==replay)
    require([x['choice'] for x in new[:3]]==[0,1,None])
    require(new[3]['support']==[0,1] and new[4]['support']==[0,1])
    require(new[5]['value'] is None and new[6]['value']==old[6]['value']==9)
    require(all(x['margin']==0 for x in old[:3]) and audit26()==baseline['before'])
    save(out,'cli',dict(processes=3,requests=len(cases),legacy=old,candidate=new))


if __name__=='__main__':
    exercise(output())

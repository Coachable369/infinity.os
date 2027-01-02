"""Exercise the local CPU command on independent, generated state transitions."""
import json
import subprocess
import sys
from qa34_eval import ROOT,BASE,output,require,folder,read,digest,save,audit26


# ------------------------=
# FUNC: exercise
# DESC: Compare direct values and reversed choices across clean process restarts.
# ------------------=
def exercise(out):
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    lock=read(path)
    require(audit26()==lock['before'])
    args=[sys.executable,'-Bu',str(ROOT/'reading_cli.py'),str(folder(84835)/'language.bin'),
          str(folder(84857)/'projections.json'),'--evidence',str(folder(85858)/'evidence.bin'),
          '--quantities',str(folder(86532)/'quantity.bin'),'--verify','--relations','--compose',
          '--roll-sha256',lock['binary'],'--reason']
    cases=[('12 * (14 - 20) =','-72','72'),
           ('Ola is honest. Juno says Ola lies. Is Juno honest?','no','yes'),
           ('Fin has a coin. Zia has a cup. Fin and Zia trade. What does Fin have?','cup','coin'),
           ('Today is 2032-03-01. What is the date yesterday?','2032-02-29','2032-02-28')]
    lines=[]
    for q,x,y in cases:
        lines.extend([q,q+f' A) {x} B) {y} Answer A or B.',q+f' A) {y} B) {x} Answer A or B.'])
    arms=[]
    for _ in range(2):
        p=subprocess.run(args,text=True,input='\n'.join(lines)+'\n',check=True,capture_output=True,timeout=90)
        arms.append([json.loads(s) for s in p.stdout.splitlines()])
    save(out,'results',arms)
    require(arms[0]==arms[1] and len(arms[0])==len(lines))
    for i,(q,x,y) in enumerate(cases):
        direct,left,right=arms[0][3*i:3*i+3]
        require(direct['value']==x and left['choice']==0 and right['choice']==1)
    require(audit26()==lock['before'])


if __name__=='__main__':
    exercise(output())

"""Exploratory after the main lock. Balance direction, use new subjects and equalize memory access."""
from qa19_eval import *
from qa17_eval import profile
from qa14_base import identities

# ------------------------=
# FUNC: examine19
# DESC: Reproduce declines on the primary tasks and isolate the effect of granting the controls experience.
# ------------------=
def examine19(out,db,base):
    pins=read(folder(55768)/'lock.json')['pins']
    require(identities()==pins)
    data=panel19()
    lines=[row['prompt'] for row in data['rows']]
    old=locked()
    pair=models()
    parent=previous(base)
    profile(db)
    course(db)
    rerun=folder(56358)
    allhits={}
    for name,c in [('full',None),('literal',literal),('overlap',overlap)]:
        r=Runtime(parent,pair,db,control=c)
        start=metrics()
        scores=r.batch(lines)
        score(out,name,data['rows'],scores,start)
        allhits[name]=read(out/(name+'.json'))['hits']
        if c is None:
            require(scores==read(rerun/'full.json')['values'])
            require(r.batch([row['prompt'] for row in old])==read(rerun/'integrated.json')['values'])
    contrasts=holm({name:delta(allhits['full'],allhits[name],8) for name in ('literal','overlap')})
    # A new, post-lock sensitivity check on nonce senses. No outcome appears in the training journal.
    events=[proposal(w,k,'paired'+str(i)) for i,(w,k,_) in enumerate(data['lex'])]
    probes=[]
    for w,k,_ in data['lex']:
        pred=k+' than' if k=='heavier' else k
        for left,right in [('Nova','Rune'),('Rune','Nova')]:
            probes.append(f'Nova {w}s Myra. Myra is {pred} Rune. Is {left} {pred} {right}? A) Yes B) No Answer A or B.')
    intervention={}
    key=secrets.token_bytes(32)
    for stage in ('without','with','disputed','recovered'):
        if stage=='with':
            trainer=teach(db,key,events)
            rev=db.snapshot()[0]
        if stage=='disputed':
            teach(db,key,[proposal(w,'before' if k!='before' else 'above','counter'+str(i)) for i,(w,k,_) in enumerate(data['lex'])])
        if stage=='recovered':
            trainer.rollback(rev+1,rev)
        r=Runtime(parent,pair,db)
        vals=r.batch(probes)
        intervention[stage]=dict(yes=sum(v>0 for v in vals[::2]),no=sum(v<0 for v in vals[1::2]),
             changed=sum(t['final']!=t['prior'] for t in r.traces),active=sum(bool(t['specialists']) for t in r.traces),
             abstentions=vals.count(0),errors=sum(v<0 for v in vals[::2])+sum(v>0 for v in vals[1::2]))
        save(out,stage+'-events',r.traces)
    save(out,'posthoc',dict(contrasts=contrasts,intervention=intervention))
    print(contrasts,intervention)
    require(identities()==pins and intervention['with']==intervention['recovered'])
    require(not intervention['disputed']['changed'])

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as root:
        db=Store(root,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            examine19(out,db,base)
        finally:
            base.close()
            db.close()

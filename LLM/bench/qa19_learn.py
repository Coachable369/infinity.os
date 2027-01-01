"""R0019 sealed interventions. Verifier supplies word senses only, never inference answers."""
import secrets,tempfile,time
from pathlib import Path
from qa18_base import *
from qa17_eval import Store,RIGHTS
from ali_reader import Runtime,models
from ali_vocab import Vocabulary,proposal
from dam_learning import Learner,attest

# ------------------------=
# FUNC: panel19
# DESC: Check the pre-fit digest before opening any confirmation material.
# ------------------=
def panel19():
    p=folder(55768)
    require(digest(p/'lock.json')=='9998b8f206023c2c26a29153a0025865e0c03f4eb6f18b0692c84197757837f0')
    records=read(p/'panel.json')
    require(seal(records)==read(p/'lock.json')['panel'])
    return records

# ------------------------=
# FUNC: teach
# DESC: Deliver independently labeled, signed curriculum batches into an isolated test store.
# ------------------=
def teach(db,key,events):
    rev=db.snapshot()[0]
    trainer=Learner(db,{'verified':key},lambda a,b:len(b)<=2048 and all(m.origin=='verified' for m in b))
    for i in range(0,len(events),256):
        part=events[i:i+256]
        trainer.learn(rev,part,attest(key,db.user,rev,part))
        rev+=1
    return trainer

# ------------------------=
# FUNC: course
# DESC: Use a development lexicon for inference arms, with no access to evaluation terms.
# ------------------=
def course(db):
    from qa19_train import EXTRA
    terms=[(k,s) for k,v in EXTRA.items() for s in v.split('|') if k!="unknown" and s.replace(" ","").isalpha()]
    teach(db,secrets.token_bytes(32),[proposal(s,k,'course'+str(i)) for i,(k,s) in enumerate(terms)])

# ------------------------=
# FUNC: run
# DESC: Measure retention and two-step transfer separately at each exposure count.
# ------------------=
def run(out,root,base):
    lex=panel19()['lex']
    secret,key,transport=[secrets.token_bytes(32) for _ in range(3)]
    parent=previous(base)
    pair=models()
    history={}
    prior=0
    db=Store(root,'learner',secret,RIGHTS)
    try:
        for n in [0,10,100,1000,10000]:
            t=time.process_time()
            events=[proposal(*lex[i%len(lex)][:2],'ref'+str(i)) for i in range(prior,n)]
            trainer=teach(db,key,events)
            db.close()
            db=Store(root,'learner',secret,RIGHTS)
            cost=time.process_time()-t
            r=Runtime(parent,pair,db)
            results=[]
            for w,k,q in lex:
                meaning=r.lang.lex.inspect(w+'s')
                d,v,tr=r.decide(q)
                results.append([int(meaning.verified and meaning.concept==k),int(tr['route']=='answer' and v.value is True),tr])
            stats=dict(cpu=cost,known=sum(x for x,_,_ in results),transfer=sum(y for _,y,_ in results),
                       hits=sum(bool(t['retrieved']) for _,_,t in results),bytes=sum(p.stat().st_size for p in Path(root).rglob('*') if p.is_file()),
                       records=len(db.snapshot()[2]),rows=results)
            history[n]=stats
            save(out,'checkpoint'+str(n),stats)
            print(n,{k:v for k,v in stats.items() if k!='rows'},flush=True)
            require(stats['known']==min(n,128))
            prior=n
        save(out,'learning',history)
        rev,_,items=db.snapshot()
        trainer=teach(db,key,[])
        other=Store(root,'receiver',secrets.token_bytes(32),RIGHTS)
        try:
            packet=trainer.export({items[0].evidence},other.user,0,transport)
            recv=teach(other,key,[])
            try:
                recv.receive(packet,'learner',secrets.token_bytes(32))
                raise AssertionError('untrusted transport')
            except PermissionError:
                require(other.snapshot()[0]==0)
            recv.receive(packet,'learner',transport)
            require(Vocabulary(other).resolve(items[0].terms[0]).verified)
        finally:
            other.close()
        w,k,q=lex[0]
        trainer=teach(db,key,[proposal(w,'before','challenge')])
        require(not Vocabulary(db).resolve(w).verified)
        trainer.rollback(rev+1,rev)
        require(Vocabulary(db).resolve(w).concept==k)
        save(out,'challenge',dict(package=True,conflict=True,rollback=True))
    finally:
        db.close()

if __name__=='__main__':
    out=output()
    base=instance()
    try:
        with tempfile.TemporaryDirectory(dir=out) as root:
            run(out,root,base)
    finally:
        base.close()

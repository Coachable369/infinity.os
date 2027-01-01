"""Repeat verified word-sense training with fresh compositions at the ordinary reader boundary."""
from qa23_history import *
from qa19_learn import teach
from ali_vocab import proposal
from qa14_statistics import wilson
from pathlib import Path
import random,subprocess,json,sys

# ------------------------=
# FUNC: restart
# DESC: Reopen the ephemeral private profile in a separate interpreter with a read-only handle.
# ------------------=
def restart():
    from nsg_reader import open_reader
    root,secret,queries=json.load(sys.stdin)
    db=Store(root,'transfer',bytes.fromhex(secret))
    try:
        r=Reconsider(open_reader(),models(),db)
        try:
            print(json.dumps(r.batch(queries)))
        finally:
            r.close()
    finally:
        db.close()

# ------------------------=
# FUNC: transfer
# DESC: Compare admission, reversal and retention across real profile restarts.
# ------------------=
def transfer(out,root,base):
    labels=['above','before','faster','heavier','inside','left']
    surface=['is above','comes before','is faster than','is heavier than','is inside','is left of']
    rng=random.Random(311871)
    words=['zu'+''.join(rng.choices('abcdefgjkmnpqruvwxyz',k=8)) for _ in range(128)]
    require(len(set(words))==len(words))
    # The teacher sees only a nonce lexeme and its verified directional sense.
    senses=[rng.randrange(len(labels)) for w in words]
    teacher=list(zip(words,[labels[i] for i in senses]))
    prompts=[]
    for j,k in enumerate(senses):
        a,b,c=rng.sample(['Plen','Imri','Shin','Lenox','Vima','Sari','Kir','Ojo'],3)
        x,y=(a,c) if j%2==0 else (c,a)
        prompts.append(f'{a} {words[j]} {b}. {b} {surface[k]} {c}. Can we conclude that {x} {surface[k]} {y}? A) Yes B) No Answer A or B.')
    queries=prompts+[flip(q) for q in prompts]
    save(out,'experiment',dict(words=seal(teacher),inputs=seal(queries),seed=311871))
    parent=Discovery(Reader(base,load(),structure='full',semantic=True,cpp=True,bridges=True),
                     trained(folder(48914)/'projection.bin'),composition=bridge(folder(48978)/'bridge.bin'))
    pair=models()
    secret,key=secrets.token_bytes(32),secrets.token_bytes(32)
    prev=0
    stats={}
    for n in (0,10,100,1000,10000):
        t=time.process_time()
        db=Store(root,'transfer',secret,RIGHTS)
        try:
            if n:
                teach(db,key,[proposal(*teacher[i%len(teacher)],'term'+str(i)) for i in range(prev,n)])
        finally:
            db.close()
        cost=time.process_time()-t
        db=Store(root,'transfer',secret,RIGHTS)
        try:
            r=Reconsider(parent,pair,db)
            vals=r.batch(queries)
            accepted=[int(bool(t['revision'].get('claim'))) for t in r.traces]
            correct=[int((1-2*(i%2))*v>0 and v*w<0) for i,(v,w) in enumerate(zip(vals[:128],vals[128:],strict=True))]
            bound=sum(accepted[:128])
            exact=sum(c*h for c,h in zip(accepted,correct))
            require(bound==min(n,len(words)) and exact==bound and accepted[:128]==accepted[128:])
            stats[n]=dict(correct_both=sum(correct),verified=bound,verified_correct=exact,
                ci=wilson(sum(correct),128),cpu_training=cost,records=len(db.snapshot()[2]),
                bytes=sum(f.stat().st_size for f in Path(root).rglob('*') if f.is_file()))
            save(out,'events'+str(n),dict(stats=stats[n],margins=vals,admitted=accepted))
            print(n,stats[n],flush=True)
        finally:
            db.close()
        if n==10000:
            result=subprocess.run([sys.executable,'-B',__file__,'child'],text=True,
                input=json.dumps([root,secret.hex(),queries]),capture_output=True,check=True,timeout=90)
            require(json.loads(result.stdout)==vals)
            save(out,'restart',dict(identical=len(vals),digest=seal(vals)))
        prev=n
    save(out,'transfer',stats)

if __name__=='__main__' and sys.argv[1:]==['child']:
    restart()
elif __name__=='__main__':
    out=output()
    base=instance()
    try:
        with tempfile.TemporaryDirectory(dir=out) as d:
            transfer(out,d,base)
    finally:
        base.close()

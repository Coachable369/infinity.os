"""Prospective tests only. Separate answer generation, CPU measurements and candidate code."""
import random
import secrets
import tempfile
import time
from pathlib import Path
from zipfile import ZipFile
import numpy as np
from qa14_base import ROOT,output,save,read,require,digest,canonical,identities,instance,resource,sys
from qa14_extra import extra,seal
from qa14_battery import questions
from qa15_lexical import ARCHIVE,SOURCE_SHA
from dam_learning import Learner,attest,observation
from dam import Store,RIGHTS
from dam_route import Index

SEED = 193708405
# Each row describes a distinct pair of domains. The scorer knows the law, never the reader.
PAIRS = [
 ('wheelbarrow','door hinge','product'),('antenna gain','portfolio growth','product'),
 ('gear train','camera exposure','ratio'),('river current','electric current','ratio'),
 ('food bank','uplink allocation','cap'),('reservoir','battery capacity','cap'),
 ('orbital flux','sound intensity','square'),('illumination','radiation','square'),
 ('crop margin','memory headroom','difference'),('buoyancy','supply surplus','difference'),
 ('thermal expansion','wage adjustment','affine'),('sensor calibration','rental charge','affine')]
FORMS = {
 'product':('x*y','y*x','x*y','x+y'),
 'ratio':('x/y','x*(1/y)','x/y','y/x'),
 'cap':('min(x,y)','min(y,x)','min(x,y)','max(x,y)'),
 'square':('x/(y*y)','x/y/y','x/(y*y)','x/y'),
 'difference':('x-y','x+(-y)','x-y','y-x'),
 'affine':('x*y+z','z+y*x','z+x*y','x*(y+z)')}


# ------------------------=
# FUNC: fresh
# DESC: Counterbalance position, domain distractors, boundary failures and symbolic rewrites.
# ------------------=
def fresh():
    rng = random.Random(SEED)
    for block,(a,b,kind) in enumerate(PAIRS):
        left,right,alt,bad = FORMS[kind]
        for group in ('structure','transfer'):
            keys = [0,1]*4
            rng.shuffle(keys)
            for j,key in enumerate(keys):
                variables = rng.sample('abcdefhjkmnpqrstuvw',6)
                source = str.maketrans('xyz',''.join(variables[:3]))
                target = str.maketrans('xyz',''.join(variables[3:]))
                width = 3 if kind=='affine' else 2
                u,v = variables[:width],variables[3:3+width]
                x = rng.randint(3,40)
                good,foil = (right if j%2==0 else alt),bad
                # On the transfer split, vocabulary of the wrong option often matches the source.
                names = ([b,a] if j%4<2 else [a,b]) if group=='transfer' else ['unit','unit']
                title = a if group=='transfer' else 'unit'
                choices = [f'{d}: {rule.translate(target)}' for d,rule in zip(names,(good,foil))]
                if key==0:
                    choices.reverse()
                prompt = (f'{title}: {left.translate(source)}. Positive inputs. Roles '+', '.join(
                    f'{p} to {q}' for p,q in zip(u,v))+f'. Test input {u[0]}={x}. Which law is equivalent for all inputs? '
                    f'A) {choices[0]} B) {choices[1]} Answer A or B.')
                yield (group,block,prompt,key)
    # Directed isomorphism, all vertices renamed and edges permuted. Different degree
    # sequences certify the negative cases without using the candidate algorithm.
    for block in range(12):
        size = 5+block%3
        edges = [(i,i+1) for i in range(size-1)]
        more = [(i,j) for i in range(size) for j in range(i+2,size)]
        edges += rng.sample(more,1+block%4)
        for j in range(4):
            src = rng.sample('abcdefghijklmnpqrstuvwxyz',size)
            dst = rng.sample(range(10,99),size)
            true = [(dst[a],dst[b]) for a,b in edges]
            false = true[:]
            for k,(a,b) in enumerate(false):
                old = sorted(sum(i==x for i,_ in true) for x in dst)
                false[k] = b,a
                if old!=sorted(sum(i==x for i,_ in false) for x in dst):
                    break
                false[k] = a,b
            require(false!=true)
            key = (j+block)%2
            left = [(src[a],src[b]) for a,b in edges]
            parts = [','.join(f'{u}>{v}' for u,v in rng.sample(row,len(row)))
                     for row in [left,*([true,false] if key else [false,true])]]
            yield ('topology',block,f'Connections {parts[0]}. Which graph preserves every directed edge under relabeling? A) {parts[1]} B) {parts[2]} Answer A or B.',key)
    letters = list('abcdefghijklmnpqrstuvwxyz')
    rng.shuffle(letters)
    for block in range(12):
        nodes = letters[block:block+5]
        a,b,c,d,e = nodes
        for j in range(4):
            key = (j+block)%2
            cases = [
              (f'{a} causes {b} if {c}. {c} is absent.', 'unknown',f'{a} causes {b}'),
              (f'{a} correlates with {b}.', 'unknown',f'{a} causes {b}'),
              (f'{a} causes {b} if {c}. {c} is present.',f'{a} causes {b}',f'{b} causes {a}'),
              (f'{d} causes {e}. {d} does not cause {e}.','conflict',f'{d} causes {e}')]
            stem,yes,no = cases[j]
            one,two = (yes,no) if key else (no,yes)
            yield ('validity',block,f'{stem} What is established? A) {one} B) {two} Answer A or B.',key)


# ------------------------=
# FUNC: lexical
# DESC: Evaluate the original 16-way protocol with full top-one confusion, cost and storage accounting.
# ------------------=
def lexical(out,factory=Index):
    require(digest(ARCHIVE)==SOURCE_SHA)
    with ZipFile(ARCHIVE) as z:
        rows = [s.split() for s in z.read('data/SimVerb-3000-test.txt').decode().splitlines()]
    results = {}
    for label in ('SYNONYMS','ANTONYMS'):
        pairs = [(a,b) for a,b,_,_,rel in rows if rel==label]
        correct,wrong,empty,latency,cpu,storage = [],[],[],[],[],[]
        for side in range(2):
            with tempfile.TemporaryDirectory(dir=out) as root:
                db = Store(root,'audit',secrets.token_bytes(32),RIGHTS)
                try:
                    k = secrets.token_bytes(32)
                    learner = Learner(db,{'verified':k},lambda a,b:len(b)<=len(pairs))
                    events = [observation('r:group'+str(i//16),'s:'+str(i),'language','semantic',
                                (p[side],),True,'term'+str(i)) for i,p in enumerate(pairs)]
                    for rev,start in enumerate(range(0,len(events),128)):
                        batch = events[start:start+128]
                        learner.learn(rev,batch,attest(k,'audit',rev,batch))
                    idx = factory(db)
                    for i,p in enumerate(pairs):
                        t,c = time.perf_counter_ns(),time.process_time_ns()
                        s = idx.query('language',(p[1-side],)).biases('r:group'+str(i//16))
                        cpu.append(time.process_time_ns()-c)
                        latency.append((time.perf_counter_ns()-t)/1e6)
                        wanted = 's:'+str(i)
                        best = max(s,key=s.get,default=None)
                        correct.append(int(best==wanted if label=='SYNONYMS' else wanted not in s))
                        wrong.append(int(best is not None and best!=wanted))
                        empty.append(int(not s))
                    storage.append(sum(p.stat().st_size for p in Path(root).iterdir()))
                finally:
                    db.close()
        results[label] = dict(hits=correct,other=wrong,empty=empty,cpu_ns=sum(cpu),storage=storage,
                              latency_ms=np.quantile(latency,[.5,.95]).tolist())
    return results


# ------------------------=
# FUNC: generate
# DESC: Freeze external controls, blinded question IDs and source exclusions before fitting.
# ------------------=
def generate(out):
    rows = list(fresh())
    require(len(set(q for _,_,q,_ in rows))==len(rows))
    more = extra()
    historical = questions(out)
    selected = [(g,0,q,y) for g,q,y in more if g in ('simverb','lock/analogy','replication/analogy')]
    require(seal(more)==read(next((ROOT/'runs').glob('*-30190/lock.json')))['binary'])
    lock = read(next((ROOT/'runs').glob('*-45573/lock.json')))
    require(seal(historical[0])==lock['keys'])
    spec = dict(seed=SEED,novel=seal(rows),selected=seal(selected),history=lock['keys'],
                lexical=SOURCE_SHA,pins=identities(),protocol=digest(Path(__file__)))
    save(out,'panel',dict(novel=rows,selected=selected))
    save(out,'lock',spec)
    return rows,selected


# ------------------------=
# FUNC: baseline
# DESC: Require bitwise agreement with the historical lexical audit before any training.
# ------------------=
def baseline(out):
    rows,selected = generate(out)
    data = lexical(out)
    old = read(next((ROOT/'runs').glob('*-45549/lexical.json')))
    for name,v in data.items():
        require(v['hits']==old[name]['hits'] and sum(v['other'])==old[name]['other'])
        print(name,sum(v['hits']),sum(v['other']),sum(v['empty']),v['latency_ms'],v['cpu_ns'],v['storage'])
    save(out,'lexical',data)
    reader = instance()
    try:
        for name,items in [('novel',rows),('selected',selected)]:
            t = time.process_time()
            margins = reader.batch([q for _,_,q,_ in items])
            hits = [int(v*(2*y-1)>0) for v,(*_,y) in zip(margins,items,strict=True)]
            save(out,name,dict(hits=hits,margins=margins,cpu=time.process_time()-t))
            print(name,len(hits),sum(hits))
    finally:
        reader.close()


if __name__=='__main__':
    baseline(output())

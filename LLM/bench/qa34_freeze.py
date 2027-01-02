"""Freeze unseen public stories and synthetic relational generalization probes before inference."""
import random
import tarfile
from qa29_freeze import DATA,SOURCE,digest,normalized,folder,read,output,save,require


# ------------------------=
# FUNC: stories
# DESC: Exclude earlier forms and all normalized training stems, then sample every English task.
# ------------------=
def stories(rng,exclude=()):
    seen=set()
    for form in (folder(76537)/'external',folder(81411),folder(82345),*exclude):
        seen.update(normalized(q.split(' A) ')[0]) for q,n in read(form/'inputs.json'))
    source=DATA/'r26/corpus.tar.gz'
    require(digest(source)==SOURCE)
    with tarfile.open(source) as arc:
        for split in ('train','test'):
            for i in range(1,21):
                member,=[m for m in arc if f'/en/qa{i}_' in m.name and m.name.endswith('_'+split+'.txt')]
                pool={}
                for line in arc.extractfile(member):
                    index,s=line.decode().strip().split(' ',1)
                    if index=='1':
                        facts=[]
                    if '\t' not in s:
                        facts.append(s)
                        continue
                    q,answer,_=s.split('\t')
                    stem=' '.join(facts+[q.strip()])
                    key=normalized(stem)
                    if split=='train':
                        seen.add(key)
                    elif key not in seen and len(stem)<=460:
                        pool[key]=(stem,answer)
                if split=='test':
                    options=sorted({v for q,v in pool.values()})
                    for key in rng.sample(sorted(pool),6):
                        stem,y=pool[key]
                        seen.add(key)
                        yield 'stories',str(i),stem,y,rng.choice([v for v in options if v!=y])


# ------------------------=
# FUNC: transfer
# DESC: Sample latent orders and sets independently of how premises are expressed.
# ------------------=
def transfer(rng):
    for domain in ('order','time','membership','exceptions'):
        for i in range(24):
            names=[''.join(rng.choices('abcdefghiklmnoprstuv',k=6)) for _ in range(6)]
            require(len(set(names))==6)
            a,b,c,d,x,y=names
            yes=i%2==0
            if domain in ('order','time'):
                axis=rng.choice([('faster','slower'),('heavier','lighter'),('taller','shorter')])
                clauses=[]
                for l,r in [(a,b),(b,c),(c,d),(x,y)]:
                    rev=rng.randrange(2)
                    u,v=(r,l) if rev else (l,r)
                    if domain=='time':
                        clauses.append(f"{u} happened {('before','after')[rev]} {v}")
                    else:
                        clauses.append(f"{u} is {axis[rev]} than {v}")
                s,t=(a,d) if yes else (d,a)
                q=f'Did {s} happen before {t}?' if domain=='time' else f'Is {s} {axis[0]} than {t}?'
            else:
                clauses=[f'{a} is a {b}',f'Every {b} is a {c}',f'All {x}s are {y}s']
                if domain=='membership':
                    clauses.append(f'Each {c} is a {d}' if yes else f'No {c} is a {d}')
                    q=f'Is {a} a {d}?'
                else:
                    clauses.append(f'Only {d}s are {c}s' if yes else f'Only {c}s are {d}s')
                    q=f'Must {a} be a {d}?'
            rng.shuffle(clauses)
            yield 'transfer',domain,'. '.join(clauses+[q]),*(['Yes','No'] if yes else ['No','Yes'])


# ------------------------=
# FUNC: freeze
# DESC: Isolate truth, order, source identities and paired index from the model inputs.
# ------------------=
def freeze(out,replication=False):
    rng=random.Random(340989 if replication else 340927)
    exclude=(folder(92274),) if replication else ()
    rows=[]
    for j,(group,family,q,y,n) in enumerate([*stories(rng,exclude),*transfer(rng)]):
        for side in range(2):
            a,b=(n,y) if side else (y,n)
            rows.append(([f'{q} A) {a} B) {b} Answer A or B.',0],[group,family,j,side]))
    rng.shuffle(rows)
    require(len({q for (q,_),_ in rows})==len(rows)==432)
    save(out,'inputs',[q for q,k in rows])
    save(out,'keys',[k for q,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ('inputs','keys')})
    print(digest(out/'lock.json'))


if __name__=='__main__':
    import sys
    freeze(output(),sys.argv[1:]==['--replicate'])

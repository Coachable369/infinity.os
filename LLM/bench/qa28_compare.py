"""Paired story comparison. Never pass task numbers, keys, or evidence indices into inference."""
import argparse
import random
import sys
import tarfile
from pathlib import Path
from qa28_story import SOURCE,train
from qa26_history import ROOT,read,save,output,require,digest,metrics,audit26,seal
from reader_release import resolve
from pose_release import open_verified
from story_induction import StoryReader
sys.path.insert(0,str(ROOT.parent/'tools/ogci'))
from score import contrast

PIN='df81ed5603eecb28d2538d6e7686666ca41151d6cc58f5f42627145a5a2593fe'
PRIOR='8e80d2ad798a32cd5eb17c653fde538087ca82ca057998a3d64e2f99791e1dfa'


# ------------------------=
# FUNC: prepare
# DESC: Remove train and earlier exact stems, sample per family and shuffle both orders.
# ------------------=
def prepare(out,prior):
    corpus=ROOT.parent/'build/ariaes/r26/corpus.tar.gz'
    require(digest(corpus)==SOURCE and digest(prior)==PRIOR)
    rng=random.Random(482315)
    seen={q.split(' A) ')[0].strip() for q,n in read(prior)}
    forms=[]
    with tarfile.open(corpus) as arc:
        for split in ('train','test'):
            for t in range(1,21):
                member,=[m for m in arc if '/en/qa'+str(t)+'_' in m.name and m.name.endswith('_'+split+'.txt')]
                data={}
                for raw in arc.extractfile(member):
                    i,s=raw.decode().strip().split(' ',1)
                    if i=='1':
                        facts=[]
                    if '\t' not in s:
                        facts.append(s)
                        continue
                    q,y,_=s.split('\t')
                    stem=' '.join(facts+[q.strip()])
                    if split=='train':
                        seen.add(stem)
                    elif len(stem)<=460 and stem not in seen:
                        data[stem]=y
                if split=='test':
                    values=sorted(set(data.values()))
                    for stem in rng.sample(sorted(data),20):
                        value=data[stem]
                        other=rng.choice([z for z in values if z!=value])
                        forms.append([t,stem,value,other])
                        seen.add(stem)
    rng=random.Random(813770)
    rows=[]
    for i,(_,stem,a,b) in enumerate(forms):
        for side in range(2):
            x,y=(b,a) if side else (a,b)
            rows.append([i,side,f'{stem} A) {x} B) {y} Answer A or B.'])
    rng.shuffle(rows)
    save(out,'inputs',[[q,0] for i,side,q in rows])
    save(out,'order',[[i,side] for i,side,q in rows])
    require(digest(out/'inputs.json')==PIN)


# ------------------------=
# FUNC: summarize
# DESC: Give no credit for a wrong answer, a tie, or declining either presentation.
# ------------------=
def summarize(margins,order):
    import math
    require(len(margins)==800 and sorted(order)==[[i,b] for i in range(400) for b in (0,1)])
    hits=[0]*400
    for v,(i,side) in zip(margins,order,strict=True):
        require(type(v) in (float,int) and math.isfinite(v))
        hits[i]+=int(v*(1-2*side)>0)
    both=[int(h==2) for h in hits]
    return dict(raw=sum(hits),both=sum(both),answered=sum(v!=0 for v in margins),
                families=[sum(both[i:i+20])/20 for i in range(0,400,20)])


# ------------------------=
# FUNC: compare
# DESC: Measure fresh isolated readers with identical input, then join anonymous predictions with keys.
# ------------------=
def compare(out,form,hermes):
    guard=audit26()
    require(digest(form/'inputs.json')==PIN)
    lines=[q for q,n in read(form/'inputs.json') if not n]
    require(len(lines)==800)
    rules=train(out)
    _,release=resolve('0.13.0')
    arms={}
    timings={}
    for name,variants in [('baseline',()),('single',tuple(r for r in rules if len(r.clauses)==2)),('full',rules)]:
        start=metrics()
        active=open_verified(release)
        try:
            engine=StoryReader(active,variants) if variants else active
            arms[name]=engine.batch(lines)
        finally:
            active.close()
        end=metrics()
        timings[name]=dict(wall=end[0]-start[0],cpu=end[1]-start[1],parent_peak=end[2],child_peak=end[3])
        save(out,name,dict(predictions=arms[name],resources=timings[name]))
        require(all(not x or x==y for x,y in zip(arms['baseline'],arms[name],strict=True)))
    ref=read(hermes)
    require(ref['model']=='Hermes' and ref['inputs']==PIN and
            ref['resources']['sha256']=='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2' and
            ref['resources']['executable_sha256']=='237f4bdd72bf8b52fede6e413c31706ea0f05f386098dd874c0509f26ebba7ed')
    arms['Hermes']=ref['predictions']
    order=read(form/'order.json')
    require(seal([[i,side,q] for (i,side),q in zip(order,lines,strict=True)])==
            'ab2a4db569b5373f62721d803eb95e4135d9ccdcf7a9b8db5fc3f0e20ae0c873')
    results={k:summarize(v,order) for k,v in arms.items()}
    tests={k:contrast(results['full']['families'],v['families']) for k,v in results.items() if k!='full'}
    peak=0
    for i,test in enumerate(sorted(tests.values(),key=lambda t:t['p'])):
        peak=max(peak,min(1.,(len(tests)-i)*test['p']))
        test['holm']=peak
    print(results,tests,timings)
    save(out,'comparison',dict(scores=results,tests=tests,inputs=PIN,hermes=digest(hermes),resources=ref['resources']))
    require(guard==audit26())


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('form',type=Path,help='Previously used external inputs.json when freezing, otherwise frozen directory')
    p.add_argument('--hermes',type=Path)
    args=p.parse_args()
    if args.hermes:
        compare(output(),args.form,args.hermes)
    else:
        prepare(output(),args.form)

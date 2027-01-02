"""Independent premise draw using alternate discourse constructions and frozen reader paths."""
import argparse
from collections import Counter
import random
import re
from pathlib import Path

from qa32_language import table,normalized,inference,DATA,SNLI,pq
from qa32_eval import (SPEECH,prompts,folder,save,require,output,digest,read,contrast,metrics,audit26,
                       check_workers,resolve,open_verified,Verified,Exploratory,Quantitative,load_rules,
                       Entailment,LANGUAGE,Taxonomy,ROOT,Evidence,EVIDENCE,Quantities,QUANTITIES,transitions)


# ------------------------=
# FUNC: freeze
# DESC: Hold out new source premises and substitute constructions distinct from the first probe.
# ------------------=
def freeze(out):
    require(digest(DATA/'snli-test.parquet')==SNLI)
    seen={normalized(p) for split in ['train','validation'] for p in table('snli-'+split)['premise'].to_pylist()}
    for s in prompts(folder(88192),SPEECH)+[q for _,q,_,_ in inference()]:
        seen.update(normalized(x) for x in re.findall(r'"([^"]+)"',s))
    rng=random.Random(320527)
    pool=pq.read_table(DATA/'snli-test.parquet').to_pylist()
    rng.shuffle(pool)
    counts=[0,0,0]
    rows=[]
    for row in pool:
        y=row['label']
        a,b=row['premise'],row['hypothesis']
        if y<0 or counts[y]>=(48,24,24)[y] or normalized(a) in seen:
            continue
        if max(len(a),len(b))>180 or not (a+b).isascii() or re.search(r'[\r\n?"]',a+b):
            continue
        seen.add(normalized(a))
        idx=counts[y]%4
        counts[y]+=1
        stem=(f'Knowing "{a}", could you establish that "{b}"?',f'Would "{a}" necessarily mean "{b}"?',
              f'Is "{b}" supported by "{a}"?',f'Evidence: {a} Conclusion: {b} Does it follow?')[idx]
        i=len(rows)//2
        for side in [0,1]:
            options='A) Yes B) No' if (side==0)==(y==0) else 'A) No B) Yes'
            rows.append(([f'{stem} {options} Answer A or B.',0],['replication',idx,i,side]))
        if sum(counts)==96:
            break
    require(counts==[48,24,24] and len({q for (q,_),k in rows})==192)
    rng.shuffle(rows)
    save(out,'inputs',[q for q,k in rows])
    save(out,'keys',[k for q,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ['inputs','keys']})
    print(counts,digest(out/'lock.json'))


# ------------------------=
# FUNC: summary
# DESC: Compute true two-order decisions, rate of omission and position-cancelled accuracy.
# ------------------=
def summary(keys,votes):
    cells={}
    for (_,frame,i,side),v in zip(keys,votes,strict=True):
        require((i,side) not in cells)
        cells[i,side]=v*(1-2*side)
    require(len(cells)==192)
    diff=[(cells[i,0],cells[i,1]) for i in range(96)]
    rates=[int(min(x,y)>0) for x,y in diff]
    return dict(rates=rates,both=sum(rates),cancelled=sum(x+y>0 for x,y in diff),
                answered=sum(x!=0 for x in votes),correct=sum(x>0 for x in cells.values()))


# ------------------------=
# FUNC: check
# DESC: Replay all three CPU reader variants with one input budget and verify no new errors.
# ------------------=
def check(out,src,pin):
    lines=prompts(src,pin)
    guard=audit26()
    check_workers()
    _,release=resolve('0.13.0')
    engine=open_verified(release)
    arms={}
    try:
        args=(engine,load_rules(folder(84857)/'projections.json'),Entailment(folder(84835)/'language.bin',LANGUAGE),
              Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip'),Evidence(folder(85858)/'evidence.bin',EVIDENCE),
              Quantities(folder(86532)/'quantity.bin',QUANTITIES))
        for name,cls in [('prior',Quantitative),('experimental',Exploratory),('verified',Verified)]:
            reader=cls(*args)
            t=metrics()
            arms[name]=reader.batch(lines)
            end=metrics()
            save(out,name,dict(predictions=arms[name],cpu=end[1]-t[1],wall=end[0]-t[0],peak=end[2:]))
    finally:
        engine.close()
        require(audit26()==guard)
    h=read(src/'Hermes.json')
    require(h['inputs']==digest(src/'inputs.json') and h['model']=='Hermes')
    reference=read(folder(88192)/'Hermes.json')['resources']
    for k in ['sha256','executable_sha256','threads','width']:
        require(h['resources'][k]==reference[k])
    arms['Hermes']=h['predictions']
    keys=read(src/'keys.json')
    stats={k:summary(keys,v) for k,v in arms.items()}
    tests={k:contrast(stats['verified']['rates'],stats[k]['rates']) for k in ('prior','Hermes')}
    low,high=sorted(tests.values(),key=lambda t:t['p'])
    low['holm']=min(1.,low['p']*2)
    high['holm']=max(low['holm'],high['p'])
    changes=transitions(keys,arms['prior'],arms['verified'])
    print({k:{a:b for a,b in v.items() if a!='rates'} for k,v in stats.items()},tests,changes)
    save(out,'results',dict(summary=stats,comparisons=tests,changes=changes,lock=pin))
    require(not any(t['lost'] or t['wrong'] for t in changes.values()))


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--form',type=Path)
    p.add_argument('--pin')
    args=p.parse_args()
    if args.form:
        check(output(),args.form,args.pin)
    else:
        freeze(output())

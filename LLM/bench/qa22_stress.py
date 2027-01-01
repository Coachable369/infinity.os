"""Diagnostic only. Evaluate unchanged earlier paraphrases, answer ablations and alternative budgets."""
from qa22_eval import *
from qa21_tasks import recode
from acf.graph import canonical

# ------------------------=
# FUNC: stress
# DESC: Replay paraphrases without training and remove or duplicate distractors independently.
# ------------------=
def stress(out,engine):
    rows,lines,pins=locked22()
    prompts=[recode(q) for _,q,_ in rows[:144]]
    old=read(folder(62795)/'recode.json')
    values=engine.batch(prompts+[flip(q) for q in prompts])
    traces=engine.traces
    require(len(values)==288 and len(old)==144)
    hits=[int(a*(2*r[2]-1)>0) for a,r in zip(values[:144],rows[:144],strict=True)]
    robust=[int(h and a*(2*r[2]-1)<0) for h,a,r in zip(hits,values[144:],rows[:144],strict=True)]
    info=dict(before=sum(t['correct'] for t in old),after=sum(hits),both=sum(robust),
              plans=sum('op' in t['amhr'] for t in traces[:144]),
              losses=sum(t['correct'] and not h for t,h in zip(old,hits)),
              by_form=[sum(hits[i:i+24]) for i in range(0,144,24)])
    save(out,'paraphrases',dict(scores=info,values=values,traces=traces))
    print(info,flush=True)
    originals=read(folder(66128)/'traces.json')
    unmatched=[q.split(' A) ')[0]+' A) outofscope B) unsupported Answer A or B.' for _,q,_ in rows]
    abstain=engine.batch(unmatched)
    keys=('goal','premises','hypotheses','result','proof','verified','context')
    identical=[all(canonical(a['amhr'].get(k))==canonical(b['amhr'].get(k)) for k in keys)
               for a,b in zip(engine.traces,originals[:len(rows)],strict=True)]
    info.update(no_match=sum(v==0 for v in abstain),same_proof=sum(identical))
    save(out,'option_check',dict(info=info,identical=identical,margins=abstain))
    require(all(identical) and not any(abstain))
    records={}
    for strategy in ('adaptive','rule'):
        engine.strategy=strategy
        answers=engine.batch(lines)
        base=read(folder(66128)/(strategy+'.json'))
        require(answers==base['values'])
        t=[x['amhr'] for x in engine.traces]
        records[strategy]=dict(alternatives=sum(len(x['hypotheses'])>1 for x in t),
           participants=sum(bool(x['specialists']) for x in t),reused=sum(x.get('review_reused',False) for x in t),
           same=sum(all(a[k]==b[k] for k in keys) for a,b in zip(t[:264],t[264:],strict=True)))
        require(records[strategy]['same']==264)
    save(out,'stress',dict(info=info,review=records))
    print(info,records,flush=True)

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            stress(out,Reflection(reader(db,base).parent,models(),db))
        finally:
            base.close()
            db.close()

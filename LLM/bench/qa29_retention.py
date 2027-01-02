"""Unmodified prior panels. Enforce per-answer preservation against both earlier readers."""
from pathlib import Path
from qa29_run import train,audit26,Reading,Entailment,Taxonomy,resolve,open_verified,ROOT,output,require,save,folder,digest,read
from qa28_compare import PIN,summarize
from score import load,profile
from run import grouped

OGCI='dc22aaa78abfe0ac501e09c6074abefc7e1b890c9166eaa1841e07b2851f36ab'


# ------------------------=
# FUNC: preserve
# DESC: Reject any lost vote or newly wrong answer, with a closed gate for unscored additions.
# ------------------=
def preserve(refs,answers,hits=None):
    for ref in refs:
        require(all(not a or a==b for a,b in zip(ref,answers,strict=True)))
    changed=[i for i,(a,b) in enumerate(zip(refs[-1],answers,strict=True)) if a!=b]
    require(not changed or (hits is not None and len(hits)==len(answers) and all(hits[i] for i in changed)))
    return len(changed)


# ------------------------=
# FUNC: check
# DESC: Run the previous 5,309 prompts with no access to keys until after prediction.
# ------------------=
def check(out,weights,pin):
    guard=audit26()
    rules=train(out)
    language=Entailment(weights,pin)
    taxonomy=Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip')
    _,release=resolve('0.13.0')
    summary={}
    for tag in ('ogci','transfer','external','paired'):
        src=folder(81411) if tag=='paired' else folder(76537)/tag
        expected=PIN if tag=='paired' else read(folder(81032)/(tag+'.json'))['inputs']
        require(digest(src/'inputs.json')==expected)
        engine=open_verified(release)
        model=Reading(engine,rules,language,taxonomy)
        answers=[]
        try:
            for g in grouped(read(src/'inputs.json'),16384):
                if g[0][1]:
                    engine.respond('/reset')
                    answers.append(str(engine.respond(g[0][0]).get('reply','')))
                else:
                    answers.extend(model.batch([q for q,n in g]))
        finally:
            engine.close()
        save(out,tag,dict(predictions=answers))
        if tag=='paired':
            refs=[read(folder(81745)/(name+'.json'))['predictions'] for name in ('baseline','full')]
        else:
            refs=[read(folder(81032)/(tag+'.json'))['current']['predictions'],read(folder(81793)/(tag+'.json'))['predictions']]
        stats=dict(n=len(answers))
        hits=None
        if tag=='ogci':
            _,keys=load(src,OGCI)
            scores=profile(keys,dict(predictions=answers,resources={}))
            stats.update(correct=scores['correct'],answered=scores['answered'],both=scores['orders']['both'])
        elif tag=='paired':
            order=read(src/'order.json')
            stats.update(summarize(answers,order))
            hits=[v*(1-2*side)>0 for v,(_,side) in zip(answers,order,strict=True)]
        else:
            keys=read(src/'keys.json')
            require(digest(src/'keys.json')==read(src/'lock.json')['keys.json'])
            hits=[int(v*(1-2*k[2 if tag=='transfer' else 1])>0) for k,v in zip(keys,answers,strict=True)]
            stats.update(correct=sum(hits))
            if tag=='transfer':
                stats.update(both=sum(x*y for x,y in zip(hits[::2],hits[1::2],strict=True)))
        stats['additions']=preserve(refs,answers,hits)
        print(tag,stats,flush=True)
        summary[tag]=stats
    save(out,'retention',summary)
    require(guard==audit26())


if __name__=='__main__':
    import sys
    check(output(),Path(sys.argv[1]),sys.argv[2])

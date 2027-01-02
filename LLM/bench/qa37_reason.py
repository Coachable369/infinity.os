"""Reproducible CPU comparison of the anchored, compositional and proof-checking readers."""
from collections import Counter
from pathlib import Path
import sys
from qa34_eval import (output, folder, require, digest, read, save, audit26, check_workers, resolve,
    open_verified, load_rules, Entailment, LANGUAGE, Taxonomy, ROOT, Evidence, EVIDENCE, Quantities,
    QUANTITIES, RollReader, BINARY, BASE, Verified, predict, run as replay)
from qa35_eval import retained, FORMS, Composed
from verified_state import Reasoned

LOCK='848dd1ac4d7447d70dbb7917f23cce3e111eee5b24184dead0830516305d2aae'


# ------------------------=
# FUNC: protected
# DESC: Verify outcomes against sealed archived choices without exposing keys during inference.
# ------------------=
def protected(out,reader):
    report={}
    for form,prior in [(94111,94820),(94215,94849),(94605,94682)]:
        src=folder(form)
        require(digest(src/'lock.json')==FORMS[form])
        lock=read(src/'lock.json')
        require(digest(src/'inputs.json')==lock['inputs'])
        lines=[q for q,n in read(src/'inputs.json') if not n]
        new=predict(out,str(form),reader,lines)
        old=read(folder(prior)/'full.json')['predictions']
        require(reader.before_reasoning==old and digest(src/'keys.json')==lock['keys'])
        stats=Counter()
        pairs={}
        for a,b,(fam,i,side) in zip(old,new,read(src/'keys.json'),strict=True):
            x,y=a*(1-2*side),b*(1-2*side)
            stats['previous']+=int(x>0)
            stats['current']+=int(y>0)
            stats['lost']+=int(x>0>=y)
            stats['new_wrong']+=int(x>=0>y)
            pairs.setdefault((fam,i),[]).append((x>0,y>0))
        require(all(len(pair)==2 for pair in pairs.values()))
        for k,label in enumerate(('before_both','after_both')):
            stats[label]=sum(all(row[k] for row in pair) for pair in pairs.values())
        report[str(form)]=dict(stats)
    save(out,'preservation',report)
    print(report,flush=True)
    require(not any(v['lost'] or v['new_wrong'] for v in report.values()))


# ------------------------=
# FUNC: outside
# DESC: Seal all predictions on equal inputs before the scorer reads either order's labels.
# ------------------=
def outside(out,src,engine,config):
    require(digest(src/'lock.json')==LOCK)
    lock=read(src/'lock.json')
    require(digest(src/'inputs.json')==lock['inputs'])
    lines=[q for q,n in read(src/'inputs.json') if not n]
    require(len(lines)==640)
    readers=[('anchor',Verified),('parent',Composed),('candidate',Reasoned)]
    for label,cls in readers:
        reader=cls(engine,*config)
        votes=predict(out,label,reader,lines)
        if label=='candidate':
            require(reader.before_reasoning==prior)
            save(out,'trace',[dict(row=i,delta=prior[i]!=votes[i],decision=t.get('adjudication'))
                              for i,t in enumerate(reader.traces) if 'adjudication' in t])
        prior=votes
    require(digest(src/'inputs.json')==lock['inputs'])
    save(out,'identity',dict(lock=LOCK,inputs=lock['inputs'],code=digest(ROOT/'verified_state.py')))


# ------------------------=
# FUNC: run
# DESC: Enforce historical exact margins, release integrity and model identity after every run.
# ------------------=
def run(out,mode):
    if mode in ('history','closed','rotation'):
        return replay(out,mode,candidate=Reasoned,pass_reference=read(folder(96145)/'CAG.json'))
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    lock=read(path)
    guard=audit26()
    require(guard==lock['before'] and digest(BINARY)==lock['binary'])
    check_workers()
    save(out,'before',guard)
    engine=open_verified(resolve('0.13.0')[1])
    try:
        config=(load_rules(folder(84857)/'projections.json'),Entailment(folder(84835)/'language.bin',LANGUAGE),
                Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip'),Evidence(folder(85858)/'evidence.bin',EVIDENCE),
                Quantities(folder(86532)/'quantity.bin',QUANTITIES))
        parent=RollReader(engine,lock['binary'])
        reader=Reasoned(parent,*config)
        if mode=='protected':
            protected(out,reader)
        elif mode in ('ogci','wide'):
            retained(out,reader,engine,lock,mode)
            for tag in read(out/'retained.json'):
                name=tag+'.json'
                expected=folder(95110 if tag=='ogci' else 94862)/name
                require(read(out/name)['predictions']==read(expected)['predictions'])
        elif mode=='repeat':
            for i,j in ((92274,93262),(92967,93278)):
                require(digest(folder(i)/'inputs.json')==read(folder(i)/'lock.json')['inputs'])
                votes=predict(out,str(i),reader,[q for q,n in read(folder(i)/'inputs.json') if not n])
                require(votes==read(folder(j)/'full.json')['predictions'])
        else:
            outside(out,Path(mode),parent,config)
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(guard==after and digest(BINARY)==lock['binary'])


if __name__=='__main__':
    run(output(),sys.argv[1])

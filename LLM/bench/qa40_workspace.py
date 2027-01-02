"""CPU-only workspace comparisons using the original input locks and unchanged scoring functions."""
import sys
import math
from collections import Counter
from qa37_reason import (output, folder, require, digest, read, save, audit26, check_workers, resolve,
    open_verified, load_rules, Entailment, LANGUAGE, Taxonomy, ROOT, Evidence, EVIDENCE, Quantities,
    QUANTITIES, RollReader, BINARY, BASE, Verified, predict, replay, Reasoned, LOCK, protected, retained)
from qa37_score import score, panel, paired
from understanding import Integrated
from qa34_eval import FORM, REPLICATION


# ------------------------=
# FUNC: recoveries
# DESC: Preserve all commitments and admit only independently correct responses to omitted questions.
# ------------------=
def recoveries(prior,actual,keys):
    require(len(prior)==len(actual)==len(keys)>0)
    gains=0
    for a,b,k in zip(prior,actual,keys,strict=True):
        require(type(a) in (int,float) and type(b) in (int,float) and math.isfinite(a) and math.isfinite(b))
        require(type(k[-1]) is int and k[-1] in (0,1))
        if a!=b:
            require(a==0 and b*(1-2*k[-1])>0)
            gains+=1
    return gains


# ------------------------=
# FUNC: exercise
# DESC: Check actions through a real local topic, including the effect of withholding learned roles.
# ------------------=
def exercise(out,reader):
    statement='Kito outpaces Sol. Sol outpaces Pip.'
    query='Who is fastest?'
    question=statement+' '+query
    reader.respond('/reset')
    reader.respond(statement)
    reply=reader.respond(query)
    require(reply['route']=='answer' and reply['value']=='kito')
    require(reply['workspace']['review']['cycles']>0)
    reader.respond('/reset')
    require(reader.respond(query).get('value')!='kito')
    direct=reader.infer(question)
    require(direct and direct.value==reply['value'])
    lines=[question+' A) '+a+' B) '+b+' Answer A or B.' for a,b in
           [('Kito','Sol'),('Sol','Kito'),('Sol','Pip')]]
    values=reader.batch(lines)
    require(values[0]>0 and values[1]<0 and values[2]==0)
    save(out,'integration',dict(reply=reply,values=values,previous=reader.before_workspace))
    print(reply,values,reader.before_workspace,flush=True)


# ------------------------=
# FUNC: comparison
# DESC: Save blind predictions first, then run the locked scorer and reject any incorrect additions.
# ------------------=
def comparison(out,parent,config):
    src=folder(97853)
    require(digest(src/'lock.json')==LOCK)
    lock=read(src/'lock.json')
    require(digest(src/'inputs.json')==lock['inputs'])
    lines=[q for q,n in read(src/'inputs.json') if not n]
    require(len(lines)==640)
    prior=predict(out,'parent',Reasoned(parent,*config),lines)
    require(prior==read(folder(98547)/'candidate.json')['predictions'])
    anchor=predict(out,'anchor',Verified(parent,*config),lines)
    require(anchor==read(folder(98547)/'anchor.json')['predictions'])
    for name,settings in [('literal',dict(literal=True,review=False)),('no_review',dict(review=False)),('candidate',{})]:
        reader=Integrated(parent,*config,**settings)
        votes=predict(out,name,reader,lines)
        require(reader.before_workspace==prior)
        observations=[t['workspace'] for t in reader.traces if 'workspace' in t]
        save(out,name+'-audit',dict(attempts=len(observations),reasons=dict(Counter(
            t.get('operation',t.get('issue')) for t in observations)),
            proofs=[(i,t['workspace']) for i,t in enumerate(reader.traces) if t.get('workspace',{}).get('operation')]))
    save(out,'identity',dict(lock=LOCK,inputs=lock['inputs'],code=digest(ROOT/'understanding.py')))


# ------------------------=
# FUNC: evaluate
# DESC: Preserve the prespecified family test and report a separate comparison for each intervention.
# ------------------=
def evaluate(out):
    src=folder(97853)
    score(src,out,out)
    keys=read(src/'keys.json')
    arms={}
    for name in ('parent','literal','no_review','candidate'):
        values=read(out/(name+'.json'))['predictions']
        arms[name]=panel(keys,values,'new')
    deltas={k:paired(arms['candidate'],v) for k,v in arms.items() if k!='candidate'}
    save(out,'ablation',dict(results=arms,deltas=deltas))
    print({k:v['both'] for k,v in arms.items()},flush=True)
    prior=read(out/'parent.json')['predictions']
    new=read(out/'candidate.json')['predictions']
    require(all(a==b or (not a and b*(1-2*k[-1])>0) for a,b,k in zip(prior,new,keys,strict=True)))


# ------------------------=
# FUNC: run
# DESC: Check the release, worker and frozen controls before opening and after closing the real reader.
# ------------------=
def run(out,mode,candidate=Integrated):
    if mode in ('history','closed','rotation'):
        return replay(out,mode,candidate=candidate,pass_reference=read(folder(96145)/'CAG.json'))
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
        reader=candidate(parent,*config)
        if mode=='external':
            require(candidate is Integrated)
            comparison(out,parent,config)
        elif mode=='integration':
            exercise(out,reader)
        elif mode in ('wide','ogci'):
            retained(out,reader,engine,lock,mode)
            for tag in read(out/'retained.json'):
                name=tag+'.json'
                previous=read(folder(98606 if tag=='ogci' else 98638)/name)['predictions']
                actual=read(out/name)['predictions']
                require(all(not a or a==b for a,b in zip(previous,actual,strict=True)))
        elif mode=='protected':
            protected(out,reader)
            for form in (94111,94215,94605):
                name=str(form)+'.json'
                old=read(folder(98365)/name)['predictions']
                new=read(out/name)['predictions']
                require(all(not a or a==b for a,b in zip(old,new,strict=True)))
        elif mode=='repeat':
            summary={}
            for i,j,pin in ((92274,93262,FORM),(92967,93278,REPLICATION)):
                require(digest(folder(i)/'lock.json')==pin)
                frozen=read(folder(i)/'lock.json')
                require(digest(folder(i)/'inputs.json')==frozen['inputs'])
                lines=[q for q,n in read(folder(i)/'inputs.json') if not n]
                require(len(lines)==432)
                base=predict(out,str(i)+'_baseline',Integrated(parent,*config),lines)
                require(base==read(folder(j)/'full.json')['predictions'])
                votes=predict(out,str(i),reader,lines)
                require(votes==predict(out,str(i)+'_replay',candidate(parent,*config),lines))
                require(digest(folder(i)/'keys.json')==frozen['keys'])
                keys=read(folder(i)/'keys.json')
                total=recoveries(base,votes,keys)
                summary[str(i)]=dict(recovered=total,n=len(votes))
            save(out,'replay',summary)
            print(summary,flush=True)
        else:
            raise ValueError('unsupported mode')
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(guard==after and digest(BINARY)==lock['binary'])
    if mode=='external':
        evaluate(out)


if __name__=='__main__':
    run(output(),sys.argv[1])

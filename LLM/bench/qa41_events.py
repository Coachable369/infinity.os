"""CPU-only paired tests of the event reader and its unmodified workspace parent."""
import random
import sys
from qa40_workspace import (output, folder, require, digest, read, save, audit26, check_workers,
    resolve, open_verified, load_rules, Entailment, LANGUAGE, Taxonomy, ROOT, Evidence, EVIDENCE,
    Quantities, QUANTITIES, RollReader, BINARY, BASE, predict, LOCK, panel, paired, Integrated,
    exercise, run as workspace_run)
from qa37_score import PINS, holm
from qa34_eval import contrast, changes, FORM, REPLICATION
from event_binding import EventReader

FRESH='61227aacd159465c24681c7d9e2b1dcc1e6c5e6661a1f02539d1af17b40de9a6'
STORIES='3d3ac80260f85b8f745a77d5d0917167bd635203d98359931a3e494b602c928c'
FORMS={'external':(97853,LOCK),'fresh':(10419,FRESH),'stories':(10211,STORIES)}


# ------------------------=
# FUNC: development
# DESC: Probe recombination of known constructions without presenting any answer choices.
# ------------------=
def development(out,parent,config):
    rng=random.Random(410174)
    rows=[]
    for i in range(32):
        a,b,c,d=rng.sample(('Oxo','Lem','Xal','Tiv','Rin','Uvo','Sen','Kaz'),4)
        item=rng.choice(('agate','quartz','opal','jasper'))+' '+rng.choice(('key','disc','tile'))
        intro=f'{a} holds a {item}. {d} holds a parcel. '
        first=[f'{a} passed the {item} to {b}',f'{b} received the {item} from {a}',
               f'The {item} was handed to {b} by {a}',f'{a} gave {b} the {item}'][i%4]
        second=[f'{b} handed it to {c}',f'{c} was given the {item} by {b}'][i//4%2]
        prefix=intro+first+'. '+second+'. '
        rows.append(('past',prefix+f'Who held the {item} immediately before {c}?',b.lower()))
        rows.append(('current',prefix+f'Who holds the {item}?',c.lower()))
        rows.append(('ambiguous',prefix+f'Who received the {item}?',None))
        axis='left to right' if i%2 else 'right to left'
        order=[a,b,c,d] if i%2 else [d,c,b,a]
        scene=f'From {axis}: '+', '.join(order)+'. '
        rows.append(('position',scene+f'Who is immediately to the right of {b}?',c.lower()))
    save(out,'probes',rows)
    report={}
    for label,cls in [('previous',Integrated),('no_alias',EventReader),('candidate',EventReader)]:
        reader=cls(parent,*config)
        if label=='no_alias':
            reader.verbs=frozenset()
        results=[]
        for family,stem,_ in rows:
            proof=reader.infer(stem)
            results.append(proof.value if proof else None)
        save(out,label,results)
        report[label]={f:sum(value==truth for (kind,_,truth),value in zip(rows,results,strict=True)
                             if f==kind) for f in sorted({r[0] for r in rows})}
    save(out,'development',report)
    print(report,flush=True)


# ------------------------=
# FUNC: dialogue_checks
# DESC: Exercise an unseen handoff through dialogue, reset, free response and shuffled choices.
# ------------------=
def dialogue_checks(out,reader):
    exercise(out,reader)
    reader.respond('/reset')
    context=['Niko holds a brass token.','The brass token was handed to Zed by Niko.',
             'Zed passed it to Aro.']
    question='Who held the brass token immediately before Aro?'
    for sentence in context:
        require(reader.respond(sentence)['route']=='context')
    result=reader.respond(question)
    require(result.get('value')=='zed' and len(result['workspace']['events'])==2)
    ambiguous=reader.respond('Who received the brass token?')
    require(ambiguous['route']=='clarify' and ambiguous['reason']=='ambiguous_handoff')
    require(reader.respond('After the first transfer, who holds the brass token?').get('value')=='zed')
    reader.respond('/reset')
    require(reader.respond(question).get('value')!='zed')
    stem=' '.join(context+[question])
    require(reader.infer(stem).value=='zed')
    values=reader.batch([stem+f' A) {a} B) {b} Answer A or B.'
                         for a,b in [('Zed','Niko'),('Niko','Zed'),('Niko','Aro')]])
    require(values==[1.,-1.,0.])
    save(out,'hand_off',dict(result=result,margins=values,previous=reader.before_workspace))


# ------------------------=
# FUNC: trial
# DESC: Seal predictions before reading labels and require exact reproduction of the prior model.
# ------------------=
def trial(out,src,pin,parent,config):
    require(digest(src/'lock.json')==pin)
    lock=read(src/'lock.json')
    require(digest(src/'inputs.json')==lock['inputs'])
    lines=[q for q,n in read(src/'inputs.json') if not n]
    require(len(lines)=={LOCK:640,FRESH:480,STORIES:240}[pin])
    predictions={}
    for label,model in [('previous',Integrated(parent,*config)),('no_alias',EventReader(parent,*config)),
                        ('candidate',EventReader(parent,*config))]:
        if label=='no_alias':
            model.verbs=frozenset()
        predictions[label]=predict(out,label,model,lines)
        if label=='previous' and pin==LOCK:
            require(predictions[label]==read(folder(9727)/'candidate.json')['predictions'])
    save(out,'identity',dict(lock=pin,inputs=lock['inputs'],code=digest(ROOT/'event_binding.py')))


# ------------------------=
# FUNC: evaluate
# DESC: Use original two-order family scores and reject any changed commitment or wrong addition.
# ------------------=
def evaluate(out,src,pin):
    lock=read(src/'lock.json')
    require(digest(src/'lock.json')==pin and digest(src/'keys.json')==lock['keys'])
    require(read(out/'before.json')==read(out/'after.json'))
    keys=read(src/'keys.json')
    arms={name:read(out/(name+'.json'))['predictions'] for name in ('previous','candidate','no_alias')}
    for name in (('Hermes','Qwen') if pin==LOCK else ('Hermes',)):
        ref=read(src/(name+'.json'))
        require(ref['inputs']==lock['inputs'] and ref['resources']['sha256']==PINS[name] and ref['model']==name)
        arms[name]=ref['predictions']
    report={}
    for tag in (('new','replication') if pin==LOCK else ('new',)):
        results={k:panel(keys,v,tag) for k,v in arms.items()}
        size=120 if pin==STORIES else 240 if tag=='new' else 80
        require(all(r['n']==size for r in results.values()))
        if pin==STORIES:
            # The earlier exact sign-flip implementation caps families at 16.
            # Use the established seeded paired family comparison for all 20.
            families=sorted(results['candidate']['families'])
            require(len(families)==20)
            means={k:[v['families'][f] for f in families] for k,v in results.items()}
            stats={k:contrast(means['candidate'],v) for k,v in means.items() if k!='candidate'}
        else:
            stats={k:paired(results['candidate'],v) for k,v in results.items() if k!='candidate'}
        report[tag]=dict(results=results,tests=stats)
        print(tag,{k:r['both'] for k,r in results.items()},stats['previous'],flush=True)
    corrections=holm(dict(composite=1.,replication=report.get('replication',{}).get('tests',{}).get('Hermes',{}).get('p',1.),
                          new=report['new']['tests']['Hermes']['p']))
    save(out,'comparison',dict(studies=report,adjusted=corrections))
    require(all(a==b or (not a and b*(1-2*k[-1])>0)
                for a,b,k in zip(arms['previous'],arms['candidate'],keys,strict=True)))


# ------------------------=
# FUNC: replay_diagnostic
# DESC: Classify both locked forms independently of the strict repeat gate, including losses.
# ------------------=
def replay_diagnostic(out,parent,config):
    report={}
    for number,expected,pin in [(92274,93262,FORM),(92967,93278,REPLICATION)]:
        src=folder(number)
        require(digest(src/'lock.json')==pin)
        lock=read(src/'lock.json')
        require(digest(src/'inputs.json')==lock['inputs'])
        rows=read(src/'inputs.json')
        require(len(rows)==432 and not any(n for q,n in rows))
        lines=[q for q,n in rows]
        before=predict(out,str(number)+'_prior',Integrated(parent,*config),lines)
        require(before==read(folder(expected)/'full.json')['predictions'])
        after=predict(out,str(number),EventReader(parent,*config),lines)
        require(digest(src/'keys.json')==lock['keys'])
        keys=read(src/'keys.json')
        hits=[v*(1-2*k[-1])>0 for k,v in zip(keys,after,strict=True)]
        report[str(number)]=dict(changes=changes(before,after,hits),
                                 identical=before==after,correct=sum(hits))
    print(report,flush=True)
    save(out,'differences',report)


# ------------------------=
# FUNC: run
# DESC: Reuse historical gates, locked controls and the authenticated production runtime.
# ------------------=
def run(out,mode):
    if mode not in FORMS and mode not in ('integration','development','diagnose'):
        return workspace_run(out,mode,candidate=EventReader)
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    lock=read(path)
    before=audit26()
    require(before==lock['before'] and digest(BINARY)==lock['binary'])
    check_workers()
    save(out,'before',before)
    engine=open_verified(resolve('0.13.0')[1])
    try:
        config=(load_rules(folder(84857)/'projections.json'),Entailment(folder(84835)/'language.bin',LANGUAGE),
                Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip'),Evidence(folder(85858)/'evidence.bin',EVIDENCE),
                Quantities(folder(86532)/'quantity.bin',QUANTITIES))
        parent=RollReader(engine,lock['binary'])
        if mode=='diagnose':
            replay_diagnostic(out,parent,config)
        elif mode=='development':
            development(out,parent,config)
        elif mode=='integration':
            dialogue_checks(out,EventReader(parent,*config))
        else:
            source,pin=FORMS[mode]
            trial(out,folder(source),pin,parent,config)
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(before==after and digest(BINARY)==lock['binary'])
    if mode in FORMS:
        evaluate(out,folder(source),pin)


if __name__=='__main__':
    run(output(),sys.argv[1])

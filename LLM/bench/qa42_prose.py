"""Compare frozen EventReader, experimental prose reasoning and CPU Hermes, with no rescoring."""
from collections import Counter
import sys

from qa40_workspace import (output, folder, require, digest, read, save, audit26, check_workers,
    resolve, open_verified, load_rules, Entailment, LANGUAGE, Taxonomy, ROOT, Evidence, EVIDENCE,
    Quantities, QUANTITIES, RollReader, BINARY, BASE, predict, LOCK, panel, paired, recoveries,
    run as workspace_run)
from qa41_events import EventReader, FORMS, dialogue_checks, STORIES
from qa37_score import PINS, holm
from qa34_eval import contrast
from prose_reader import ProseReader

NEW='d3a802a1ec831587e73216e59a7d156f37999dcc32a2750fda7833d70ea447e7'
FORMS={**FORMS,'confirm':(16119,NEW)}
CONTROL={'external':11842,'fresh':11946,'stories':11596}


# ------------------------=
# FUNC: test_panel
# DESC: Seal full reader outputs and diagnostic counts without loading the scoring keys.
# ------------------=
def test_panel(out,mode,parent,config):
    number,pin=FORMS[mode]
    form=folder(number)
    require(digest(form/'lock.json')==pin)
    lock=read(form/'lock.json')
    require(digest(form/'inputs.json')==lock['inputs'])
    lines=[q for q,n in read(form/'inputs.json') if not n]
    require(len(lines)=={'external':640,'stories':240}.get(mode,480))
    for tag,cls in [('baseline',EventReader),('candidate',ProseReader)]:
        reader=cls(parent,*config)
        votes=predict(out,tag,reader,lines)
        if tag=='baseline' and mode in CONTROL:
            require(votes==read(folder(CONTROL[mode])/'candidate.json')['predictions'])
        audit=Counter()
        for v,t in zip(votes,reader.traces,strict=True):
            w=t.get('workspace',{})
            reason=w.get('operation') or w.get('issue') or t.get('semantic',{}).get('reason','other')
            audit[('answered/' if v else 'omitted/')+reason]+=1
        save(out,tag+'_coverage',dict(audit))


# ------------------------=
# FUNC: score
# DESC: Compare paired correctness, raw coverage, family effects and every prior commitment.
# ------------------=
def score(out,mode):
    number,pin=FORMS[mode]
    form=folder(number)
    lock=read(form/'lock.json')
    require(digest(form/'lock.json')==pin and digest(form/'keys.json')==lock['keys'])
    keys=read(form/'keys.json')
    arms={k:read(out/(k+'.json'))['predictions'] for k in ('baseline','candidate')}
    ref=read(form/'Hermes.json')
    require(ref['inputs']==lock['inputs'] and ref['resources']['sha256']==PINS['Hermes'] and ref['model']=='Hermes')
    arms['Hermes']=ref['predictions']
    report={}
    for name in (('new','replication') if pin==LOCK else ('new',)):
        results={k:panel(keys,v,name) for k,v in arms.items()}
        require(all(r['n']==(120 if pin==STORIES else 80 if name=='replication' else 240) for r in results.values()))
        if pin==STORIES:
            means={k:[v['families'][f] for f in sorted(v['families'])] for k,v in results.items()}
            tests={k:contrast(means['candidate'],means[k]) for k in ('baseline','Hermes')}
        else:
            tests={k:paired(results['candidate'],results[k]) for k in ('baseline','Hermes')}
        adjusted=holm({k:v['p'] for k,v in tests.items()})
        report[name]=dict(results=results,tests=tests,adjusted=adjusted)
        print(name,{k:(v['both'],v['individual'],v['answered']) for k,v in results.items()},tests,adjusted)
    save(out,'comparison',report)
    print('recovered',recoveries(arms['baseline'],arms['candidate'],keys))


# ------------------------=
# FUNC: run
# DESC: Require authenticated production artifacts and exact R0041 controls around every study.
# ------------------=
def run(out,mode):
    if mode not in FORMS and mode!='integration':
        workspace_run(out,mode,candidate=ProseReader)
        if mode=='repeat':
            for i in (92274,92967):
                src=folder(i)
                previous=read(folder(12977)/(str(i)+'.json'))['predictions']
                recoveries(previous,read(out/(str(i)+'.json'))['predictions'],read(src/'keys.json'))
        if mode in ('wide','ogci'):
            for name in read(out/'retained.json'):
                file=name+'.json'
                old=read(folder(12861 if mode=='ogci' else 11476)/file)['predictions']
                actual=read(out/file)['predictions']
                require(all(not a or a==b for a,b in zip(old,actual,strict=True)))
        return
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
        if mode=='integration':
            reader=ProseReader(parent,*config)
            dialogue_checks(out,reader)
            reader.respond('/reset')
            reader.respond('Three racers: Nix, Sal and Jun.')
            reader.respond('Nix finished above Sal.')
            reader.respond('Jun finished last.')
            require(reader.respond('Who finished second?').get('value')=='sal')
            reader.respond('/reset')
            require(reader.respond('Who finished second?').get('value')!='sal')
        else:
            test_panel(out,mode,parent,config)
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(before==after and digest(BINARY)==lock['binary'])
    if mode in FORMS:
        score(out,mode)


if __name__=='__main__':
    run(output(),sys.argv[1])

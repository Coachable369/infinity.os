"""Common anonymous questions for every local checkpoint, ACF, the reader and live Hermes."""
from archive_paths import run_file
import random
import itertools
from collections import defaultdict
from unittest.mock import patch
from qa14_base import ROOT,paths,read,digest,output,save,instance,require,time,resource,sys,os,DEST
from standard import probe,pick,timed,score,BIN,panel,evaluate,SUFFIX,contrasts,fresh
from cognitive import cases
import replay12 as r
from dam_panel import causal,normalized
from acf.tasks import parse_task
from fabric_action_reader import ActionReader
from conversation_review import CASES
from chat import run

SEED = 91852741907


# ------------------------=
# FUNC: hard
# DESC: Balance position within each entirely new family and compute gold independently of Ariaes.
# ------------------=
def hard():
    rng = random.Random(SEED)
    for family in ('conditional','schedule','analogy','spatial','algebra','switch'):
        keys = [0,1]*12
        rng.shuffle(keys)
        for key,n in zip(keys,rng.sample(range(11,49),len(keys))):
            a,b,c,d,e = rng.sample('abcdefghjklmnopqrtuvwxyz',5)
            m,h = rng.sample([j for j in range(11,49) if j!=n],2)
            if family=='conditional':
                q = f'Every {a} is a {b}. Only a {c} can be a {b}. Item {n} is not a {c}. What follows?'
                yes,no = f'It is not an {a}.',f'It is an {a}.'
            elif family=='schedule':
                q = f'Process {a} before {b} and {c} after {d}. {b} is last. {d} must follow {a}. Which schedule works?'
                yes,no = a+d+c+b,a+c+d+b
            elif family=='analogy':
                q = f'Tank {a} feeds {b} and {c}. Only {c} feeds {d}. In a matching network {n} feeds {h} and {m}, and only {m} feeds {m+h}. Which node corresponds to {c}?'
                yes,no = m,h
            elif family=='spatial':
                q = f'A marker starts at ({n},{m}). Reflect across the horizontal axis then rotate 90 degrees counterclockwise around the origin. Where is it?'
                yes,no = (m,n),(-m,-n)
            elif family=='algebra':
                q = f'A press maps x to {n} minus twice x. It is used twice on {m}. What remains?'
                yes,no = 4*m-n,4*m+n
            else:
                s = [rng.randrange(2) for _ in range(6)]
                q = f'Lamp {n} starts off. Toggle once for each adjacent change in {"".join(map(str,s))}. Final state?'
                yes,no = ('on','off') if s[0]!=s[-1] else ('off','on')
            options = (no,yes) if key else (yes,no)
            yield 'hard/'+family,f'{q} A) {options[0]} B) {options[1]} Answer A or B.',1-key


# ------------------------=
# FUNC: questions
# DESC: Rebuild and validate the historical forms, excluding earlier e-CARE premises on the new slice.
# ------------------=
def questions(out):
    tasks,norms = panel()
    human = [p for t in tasks for p in t.prompts]
    old = read(ROOT/'bench/results/releases/0.11.0/assessment.json')
    sheets = [r.locked(out/'images'),r.generate(out,read(r.OUT/'replication.json')['seed']),
              r.challenge(out,15800028201764375040),r.challenge(out,old['seed'])]
    rows = list(hard())
    require(len({q for _,q,_ in rows})==len(rows))
    premise = lambda q:normalized(parse_task(q)[0].intent)
    seen = {premise(q) for _,q,_ in causal(read(DEST/'panel.json')['seed'])}
    for k,q,y in causal(SEED):
        if premise(q) not in seen:
            rows.append(('fresh/'+k,q,1-y))
    for src in (r.trials(),r.sample(),r.physical()):
        rows.extend(('transfer/'+g,q,int(y)) for g,q,y in src)
    for name,module in [('depth',r.depth),('induction',r.induction),('geometry',r.geometry_transfer),
           ('composition',r.reason_transfer),('concepts',r.concept_transfer),('fluid_transfer',r.fluid_transfer),
           ('structure_transfer',r.structure_transfer),('path_transfer',r.path_transfer)]:
        for i,form in enumerate(module.locked_forms()):
            require(r.seal(form)==old[name]['forms'][i]['form'])
            rows.extend((name+'/'+k,q,int(y)) for k,q,y,_ in form)
    for i,s in enumerate(sheets):
        require(r.seal(s)==old['forms'][i]['after']['form'])
        rows.extend(('standard/'+k,q,int(y)) for k,q,y in s['items'])
    for k,q,y in itertools.chain(cases(),contrasts(),fresh()):
        rows.append(('legacy/'+k,q+SUFFIX,int(y)))
    require(all(y in (0,1) for _,_,y in rows))
    return rows,human,tasks,norms,sheets


# ------------------------=
# FUNC: metrics
# DESC: Include worker CPU charges when the native process has exited.
# ------------------=
def metrics():
    u = resource.getrusage(resource.RUSAGE_CHILDREN)
    return [time.monotonic(),time.process_time()+u.ru_utime+u.ru_stime,
            resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,u.ru_maxrss]


# ------------------------=
# FUNC: checkpoint
# DESC: Retain individual choices for paired comparisons and keep index decisions separate.
# ------------------=
def checkpoint(out,name,unique,battery,values,start):
    rows,human,tasks,norms,_ = battery
    lookup = dict(zip(unique,values,strict=True))
    count = defaultdict(lambda:[0,0,0])
    hits = []
    for k,q,y in rows:
        v = lookup[q]
        hits.append(int(v*(2*y-1)>0))
        count[k][0] += hits[-1]
        count[k][1] += 1
        count[k][2] += int(v!=0)
    end = metrics()
    result = evaluate(tasks,norms,[lookup[q] for q in human])
    save(out,name,dict(scores=count,hits=hits,human=result,elapsed=end[0]-start[0],
                       cpu=end[1]-start[1],rss=end[2:],margins=values))
    print(name,sum(hits),len(hits),result['scores']['total']['norm_score'],round(end[0]-start[0],2),flush=True)


# ------------------------=
# FUNC: journal
# DESC: Run ordered recall behind the original delay mask plus original paced coding trials.
# ------------------=
def journal(out,name,command,sheets):
    results = []
    for sheet in sheets:
        if name=='Hermes':
            from memory_cpu import recall
            memory = recall([(s,d,qs) for s,d,qs,_ in sheet['memory']])
        else:
            lines = ['\t'.join((s,d,q)) for s,d,qs,_ in sheet['memory'] for q in qs]
            logits = probe(command,'memory',lines,10)
            guesses = iter(pick(logits[i:i+10]) for i in range(0,len(logits),10))
            memory = [[next(guesses) for q in qs] for _,_,qs,_ in sheet['memory']]
        speed = timed(command+['coding'],sheet)
        data = dict(form=r.seal(sheet),items=[-1]*len(sheet['items']),memory=memory,speed=speed)
        results.append({k:v for k,v in score(sheet,data).items() if k in ('ordered','digits','attempted','coding')})
        save(out,name+'-recall'+str(len(results)),dict(metrics=results[-1],speed=speed,memory=memory))
        print(name,results[-1],flush=True)


# ------------------------=
# FUNC: test
# DESC: Freeze all labels before measuring any arm and preserve partial Hermes batches for audit.
# ------------------=
def test(out,mode):
    battery = questions(out)
    rows,human,_,_,sheets = battery
    unique = list(dict.fromkeys(human+[q for _,q,_ in rows]))
    lock = dict(seed=SEED,keys=r.seal(rows),questions=r.seal(unique),forms=[r.seal(s) for s in sheets],
                size=len(unique),groups=[k for k,_,_ in rows],human=len(human))
    save(out,'lock',lock)
    print('locked',len(unique),lock['keys'],len(human),flush=True)
    if mode=='hermes':
        from hermes_matrix import forward,NATIVE,MODEL
        require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
        start = metrics()
        values = []
        for offset in range(0,len(unique),1024):
            qs = unique[offset:offset+1024]
            raw = forward(qs)
            save(out,'chunk'+str(offset),dict(keys=r.seal(qs),logits=raw))
            values.extend(a-b for a,b,*_ in raw)
        checkpoint(out,'Hermes',unique,battery,values,start)
        journal(out,'Hermes',[NATIVE],sheets)
        save(out,'chat-Hermes',run('hermes',[[[q] for q in turns] for turns in CASES],quiet=True))
        return
    if mode=='check':
        return
    if mode=='native':
        for name,entry in read()['versions'].items():
            bank,model = paths(entry)
            require(digest(bank/'core.bin')==entry['bank'] and digest(run_file(model))==entry['model'])
            cmd = [BIN/'assess',run_file(model),bank/'core.bin',entry['bank']]
            start = metrics()
            values = probe(cmd,'binary',unique,1)
            checkpoint(out,name,unique,battery,values,start)
            journal(out,name,cmd,sheets)
        return
    e = instance()
    try:
        index,head = e.index,e.causal
        for name in ('ACF','release','DAM','CPP'):
            e.index = index if name in ('release','DAM') else None
            e.causal = head if name in ('release','CPP') else None
            start = metrics()
            with patch.object(index,'query',wraps=index.query) as calls:
                values = ActionReader.batch(e,unique) if name=='ACF' else e.batch(unique)
                save(out,name+'-lookup',dict(queries=calls.call_count))
            checkpoint(out,name,unique,battery,values,start)
        bank,model = paths(read()['versions']['0.11.0'])
        with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(run_file(model)),
                        ARIAES_RECALL_BANK=str(bank/'core.bin'),ARIAES_RECALL_SHA256=read()['versions']['0.11.0']['bank']):
            for mode in ('recall','recall-chat'):
                save(out,'chat-'+mode,run(mode,[[[q] for q in turns] for turns in CASES],quiet=True))
    finally:
        e.close()


if __name__=='__main__':
    test(output(),sys.argv[1])

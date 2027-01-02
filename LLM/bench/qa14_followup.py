"""Supplemental historical protocols, blinded cue intervention and bridge necessity probes."""
from archive_paths import run_file
from collections import Counter
from unittest.mock import patch
from dataclasses import asdict,replace
import subprocess
import selectors
import struct
import random
import numpy as np
from qa14_base import ROOT,save,output,read,instance,identities,require,paths,json,time,os,sys
from qa14_statistics import delta,holm
from qa14_curve import panel,events,Store,RIGHTS,guard,advance,Learner,Index,LIMITS,recover,execute,secrets,SEED
from qa14_extra import run,seal
from qa14_experience import identity,RECHECK
from acf_replica import panel as replicate
from acf.tasks import parse_task
from quality import groups,challenge
from novel import probes
from battery import prompt
from expanded import collect
from qa14_functional import TASK
from qa14_battery import metrics
from human_data import load_study,load_vocabulary
from matched import panel as matched_panel,lexical,evaluate
from standard import BIN,probe
from qa14_battery import hard,SEED as TEXT_SEED
from dam_panel import causal,normalized,DEST
from fabric_action_reader import ActionReader


# ------------------------=
# FUNC: latency
# DESC: Measure resident synchronous round trips, including IPC, with a fixed balanced mix and startup excluded.
# ------------------=
def latency(folder,e):
    source = list(hard())
    rows = [source[24*i+j] for i in range(6) for j in (0,1,2)]
    seen = {normalized(parse_task(q)[0].intent) for _,q,_ in causal(read(DEST/'panel.json')['seed'])}
    rows.extend([(g,q,1-y) for g,q,y in causal(TEXT_SEED) if normalized(parse_task(q)[0].intent) not in seen][:18])
    random.Random(365712).shuffle(rows)
    save(folder,'timing-lock',dict(n=len(rows),items=seal(rows)))
    for name in ('0.11.0','ACF','release','Hermes'):
        proc = None
        if name=='0.11.0':
            entry = read()['versions'][name]
            bank,model = paths(entry)
            cmd = [BIN/'assess',run_file(model),bank/'core.bin',entry['bank'],'binary']
        elif name=='Hermes':
            cmd = [BIN/'ariaes-compare','choices']
        if name in ('0.11.0','Hermes'):
            proc = subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
        times,guesses = [],[]
        try:
            for g,q,y in [rows[-1],*rows]:
                start = time.monotonic_ns()
                if proc:
                    proc.stdin.write((q+'\n').encode())
                    proc.stdin.flush()
                    with selectors.DefaultSelector() as selector:
                        selector.register(proc.stdout,selectors.EVENT_READ)
                        require(selector.select(60))
                    if name=='Hermes':
                        a,b,*_ = json.loads(proc.stdout.readline())
                        v = a-b
                    else:
                        v, = struct.unpack('<f',proc.stdout.read(4))
                else:
                    v = (ActionReader.batch(e,[q]) if name=='ACF' else e.batch([q]))[0]
                times.append((time.monotonic_ns()-start)/1e6)
                guesses.append(int(v*(2*y-1)>0))
            if proc:
                proc.stdin.close()
                require(proc.wait(timeout=60)==0)
        finally:
            if proc and proc.poll() is None:
                proc.kill()
                proc.wait()
        save(folder,'timing-'+name,dict(ms=times[1:],hits=guesses[1:],cold=times[0],
             correct=sum(guesses[1:]),latency=np.quantile(times[1:],[.5,.95]).tolist()))


# ------------------------=
# FUNC: reference
# DESC: Reconstruct the older full panel and retain the current exclusions for the primary assessment.
# ------------------=
def reference(folder,e):
    tasks,norms = load_study()
    extra,norms['pairs'] = load_vocabulary()
    tasks += extra
    selected,reduced = matched_panel()
    all_q = [q for item in tasks for q in item.prompts]
    current = [q for item in selected for q in item.prompts]
    missing = list(dict.fromkeys(q for q in all_q if q not in current))
    old = ROOT/'runs'/sys.argv[2] if len(sys.argv)>2 else ROOT/'runs/20261231T172333110019Z-27746'
    require(read(old/'lock.json')['human']==len(current))
    values = read(old/'Hermes.json')['margins']
    unique = list(dict.fromkeys(current))
    scores = dict(zip(unique,values[:len(unique)],strict=True))
    from hermes_matrix import forward
    if missing:
        scores.update({q:a-b for q,(a,b,*_) in zip(missing,forward(missing),strict=True)})
    reports = {}
    support = lexical(all_q)
    arms = {'Hermes':[scores[q] for q in all_q],'release':e.batch(all_q)}
    for name,entry in read()['versions'].items():
        bank,model = paths(entry)
        arms[name] = probe([BIN/'assess',run_file(model),bank/'core.bin',entry['bank']],'binary',all_q,1)
    for name,v in arms.items():
        assisted = [a or b for a,b in zip(support,v,strict=True)]
        by_q = dict(zip(all_q,v,strict=True))
        require(len(all_q)==602 and len(current)==576)
        reports[name] = dict(original=evaluate(tasks,norms,v),matched=evaluate(selected,reduced,[by_q[q] for q in current]))
        if name!='Hermes':
            pairs = dict(zip(all_q,assisted,strict=True))
            reports[name].update(original_assisted=evaluate(tasks,norms,assisted),
                                 matched_assisted=evaluate(selected,reduced,[pairs[q] for q in current]))
    save(folder,'original',dict(scores=reports,extra=len(missing),keys=seal(all_q)))


# ------------------------=
# FUNC: grouped
# DESC: Compare the correct cue, a wrong known cue and no familiar cue for the identical unseen input.
# ------------------=
def grouped(e,items):
    report = {}
    variants = ('none','right','permuted','unfamiliar','misleading','shuffled','prior')
    hits = {k:[] for k in variants}
    latency = {k:[] for k in variants}
    rng = random.Random(SEED+11001)
    for i,(g,task,x,y) in enumerate(items):
        code = 'code'+str(i//4)
        for mode in rng.sample(variants,len(variants)):
            cue = {'permuted':'code'+str((i//4+13)%32),'unfamiliar':'uncued'+str(i//4),
                   'misleading':code}.get(mode,task.cues[0])
            idx = None if mode in ('none','prior') else e.index
            prior = None if mode=='none' else e.prior
            if mode=='shuffled':
                idx = e.shuffled
            started = time.perf_counter_ns()
            result = recover(replace(task,cues=(cue,)),idx,prior,LIMITS)
            latency[mode].append((time.perf_counter_ns()-started)/1e6)
            hits[mode].append(int(result.value==y[0] and [execute(result.path,v) for v in x]==y))
    for group,select in [('cue',[0,1]),('novel',[2,3])]:
        v = {m:[n for j,n in enumerate(values) if j%4 in select] for m,values in hits.items()}
        report[group] = {m:sum(values) for m,values in v.items()}
        report[group+'_effects'] = holm({m:delta(v['right'],a,2) for m,a in v.items() if m!='right'})
    report['hits'] = hits
    report['latency'] = {k:np.quantile(v,[.5,.95]).tolist() for k,v in latency.items()}
    return report


# ------------------------=
# FUNC: bridges
# DESC: Knock out one map at a time in the inference harness without mutating model parameters.
# ------------------=
def bridges(e,mixed):
    project = e.fabric.maps.project
    report = {}
    for name in ('intact','analogy','causal','representation','all'):
        calls = Counter()

        # ------------------------=
        # FUNC: intervene
        # DESC: Count projections and return no signal only for the selected intervention.
        # ------------------=
        def intervene(kind,*args,**kwargs):
            calls[kind] += 1
            return None if name in ('all',kind) else project(kind,*args,**kwargs)

        hits,ids,latency = [],[],[]
        start = metrics()
        with patch.object(e.fabric.maps,'project',intervene):
            for kind,q,key in mixed:
                goal,context = parse_task(q)
                t = time.perf_counter_ns()
                result = e.activate(goal,context)
                latency.append((time.perf_counter_ns()-t)/1e6)
                ids.append(result.index)
                hits.append(int(result.index==key))
        stop = metrics()
        report[name] = dict(correct=sum(hits),counts=calls,ids=ids,hits=hits,cpu=stop[1]-start[1],
                            latency=np.quantile(latency,[.5,.95]).tolist())
    report['effects'] = holm({k:delta(report['intact']['hits'],v['hits']) for k,v in report.items() if k!='intact'})
    return report


# ------------------------=
# FUNC: earlier
# DESC: Replay early language probes with the registered native checkpoints and their own numeric vocabulary IDs.
# ------------------=
def earlier(folder):
    from conversation_review import CASES
    source = probes()
    require([prompt(row) for row in source]==[prompt(row) for row in read(ROOT/'bench/results/relations/novel.json')['trials']])
    items = dict(list(groups())+list(challenge()))
    cases = [[pair if type(pair[1])==int else pair[:1]] for part in items.values() for pair in part]
    chain = [[[f'What is {a} * {a+3}?',a*(a+3)],[f'Subtract {a+1} from that.',a*(a+3)-a-1],
              ['Double it.',2*(a*(a+3)-a-1)],[f'Add {a} to it.',2*(a*(a+3)-a-1)+a]] for a in range(31,95)]
    saved = {}
    for name,entry in read()['versions'].items():
        bank,model = paths(entry)
        data = (run_file(model)).read_bytes()
        # Later ORBR layers wrap the primary ORBIT01 model and auxiliary vocabularies.
        base = data.index(b'ORBIT01\0')
        require(base==0 or data[base-20:base-12]==b'ORBR02\0\0')
        pos,ids = base+32,{}
        for i in range(struct.unpack_from('<I',data,base+8)[0]):
            n = data[pos]
            pos += 1
            ids[data[pos:pos+n].decode('ascii')] = i
            pos += n
        cfg = dict(ARIAES_RECALL_MODEL=str(run_file(model)),ARIAES_RECALL_BANK=str(bank/'core.bin'),
                   ARIAES_RECALL_SHA256=entry['bank'])
        with patch.dict(os.environ,**cfg):
            rows = iter(run('recall-chat',cases,quiet=True)['rows'])
            values = {}
            for g,pairs in items.items():
                hit = []
                for q,y in pairs:
                    row = next(rows)
                    hit.append(int(row['numeric_pass'] if type(y)==int else row['complete'] and row['class_id']==ids.get(y,-1)))
                values[g] = [sum(hit),len(hit)]
            old = run('recall-chat',chain,quiet=True)['rows']
            values['chains'] = [sum(all(t['numeric_pass'] for t in old[j:j+4]) for j in range(0,len(old),4)),len(chain)]
            collect(source,'recall-chat')
            for g in {r['group'] for r in source}:
                part = [r for r in source if r['group']==g]
                values['novel/'+g] = [sum(r['recall-chat']==r['key'] for r in part),len(part)]
            chat = run('recall-chat',[[[q] for q in turns] for turns in CASES],quiet=True)
            save(folder,'dialogue-'+name,chat)
            saved[name] = values
    save(folder,'earlier',saved)


# ------------------------=
# FUNC: run_cli
# DESC: Validate actual structured launcher responses at process boundaries against numerical expectations.
# ------------------=
def run_cli(folder):
    problem = json.dumps(asdict(TASK))
    question = 'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) c42 B) d42 Answer A or B.'
    observations = {}
    for option,payload in [('--problem',problem),('--choice',question)]:
        t = time.monotonic()
        result = json.loads(subprocess.check_output([ROOT/'ariaes','--adaptive',option,payload]))
        observations[option] = dict(result=result,seconds=time.monotonic()-t)
    save(folder,'cli',observations)


# ------------------------=
# FUNC: interventions
# DESC: Preserve completed interventions separately when replaying an older vocabulary or timing protocol.
# ------------------=
def interventions(folder):
    from qa14_curve import control,canonical,hashlib
    held = list(panel(11001))
    spec = read(RECHECK)
    mixed = replicate(spec['seed'])
    require(identity(spec['seed'],mixed)==spec)
    save(folder,'lock',dict(cues=hashlib.sha256(canonical([(g,asdict(t),x,y) for g,t,x,y in held])).hexdigest(),
                            graph=seal(mixed),versions=read()['promoted']))
    run_cli(folder)
    e = instance()
    try:
        save(folder,'ablate',bridges(e,mixed))
        (folder/'tmp').mkdir(mode=0o700)
        db = Store(folder/'tmp','solo',secrets.token_bytes(32),RIGHTS)
        try:
            key = secrets.token_bytes(32)
            learner = Learner(db,{'verified':key},guard)
            advance(learner,key,events(),10000)
            e.index = Index(db)
            e.shuffled = control(db,'random')
            save(folder,'cues',grouped(e,held))
        finally:
            db.close()
    finally:
        e.close()


if __name__=='__main__':
    folder = output()
    mode = sys.argv[1] if len(sys.argv)>1 else 'all'
    require(mode in ('all','earlier','reference','latency'))
    if mode=='all':
        interventions(folder)
    if mode in ('all','earlier'):
        earlier(folder)
    if mode!='earlier':
        e = instance()
        try:
            if mode in ('all','reference'):
                reference(folder,e)
            if mode in ('all','latency'):
                latency(folder,e)
        finally:
            e.close()
    save(folder,'final',dict(pins=identities(),rss=metrics()[2:]))

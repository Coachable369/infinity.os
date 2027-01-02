"""Fresh CPU comparisons. No item keys enter either inference path."""
from pathlib import Path
import hashlib
import json
import math
import os
import random
import time
import urllib.request
from chat import ROOT, run
from human import rank
from human_hermes import fingerprint

HERE = Path(__file__).parent
SEED = 739145
CONTEST = '2019FermatContest.html'
DIGEST = 'ad7891bea8cf58f1e7da26af8a3b40c57e41a8b9d8ff0955e8b056e93f50a892'
URL = 'https://cemc.uwaterloo.ca/sites/default/files/documents/2019/'+CONTEST
SUFFIX = ' A) Yes B) No. Answer A or B.'


# ------------------------=
# FUNC: contest
# DESC: Preserve option order and alternative descriptions, validating the published cohort.
# ------------------=
def contest(fetch):
    from lxml import html
    path = ROOT.parent/'build/ariaes/transfer'/CONTEST
    if fetch and not path.exists():
        path.parent.mkdir(parents=True,exist_ok=True)
        with urllib.request.urlopen(URL,timeout=30) as response:
            data = response.read(500000)
        if hashlib.sha256(data).hexdigest()!=DIGEST:
            raise ValueError('wrong archive')
        path.write_bytes(data)
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest()!=DIGEST:
        raise ValueError('contest digest')
    ref = json.loads((HERE/'fermat2019.json').read_bytes())
    hist = {int(k):v for k,v in ref['counts'].items()}
    if sum(hist.values())!=17047 or round(sum(k*v for k,v in hist.items())/17047,2)!=93.91:
        raise ValueError('invalid score distribution')
    questions = html.fromstring(data).xpath("//h2[starts-with(., 'Part')]/following-sibling::ol[1]/li")
    rows = []
    for q,key in zip(questions,ref['key'],strict=True):
        missing = 0
        for im in q.xpath('.//img'):
            missing += not bool(im.get('alt'))
            im.tail = ' '+(im.get('alt') or '[diagram omitted]')+' '+(im.tail or '')
        options, = q.xpath('./ol')
        choices = [clean(x.text_content()) for x in options.xpath('./li')]
        q.remove(options)
        stem = clean(q.text_content())
        if len(choices)!=5 or len(set(choices))!=5 or not stem:
            raise ValueError('incomplete question')
        ask = 'Choose one letter. '+stem+''.join(f' {l}) {s}' for l,s in zip('ABCDE',choices))
        rows.append(('contest',[ask],choices,'ABCDE'.index(key),missing))
    if len(rows)!=25:
        raise ValueError('partial contest')
    return rows,hist


# ------------------------=
# FUNC: clean
# DESC: Flatten accessible HTML without interpreting LaTeX or running scripts.
# ------------------=
def clean(text):
    text = text.replace(r'\(','').replace(r'\)','').replace(r'\left','').replace(r'\right','')
    return ' '.join(text.split()).encode('ascii','replace').decode()


# ------------------------=
# FUNC: trials
# DESC: Generate balanced delayed recognition, graph traversal and orientation tests.
# ------------------=
def trials():
    rng = random.Random(SEED)
    rows = []
    for i in range(48):
        yes = i%2==0
        seq = rng.sample(range(100,999),9+i%9)
        item = rng.choice(seq[:-1]) if yes else seq[-1]
        turns = ['Remember this list: '+' '.join(map(str,seq[:-1])),
                 'Reverse the list.' if i%4<2 else 'Swap items 1 and 4.',
                 f'Was {item} in the earlier list?'+SUFFIX]
        rows.append(('delayed',turns,['Yes','No'],int(not yes),0))
        items = seq[:-1][::-1] if i%4<2 else seq[:-1].copy()
        if i%4>=2:
            items[0],items[3] = items[3],items[0]
        n = rng.randrange(len(items))
        choices = rng.sample([v for v in items if v!=items[n]],3)+[items[n]]
        rng.shuffle(choices)
        ask = f'What is item {n+1} in the list?'+''.join(f' {l}) {v}' for l,v in zip('ABCD',choices))
        rows.append(('reorder',turns[:2]+[ask],list(map(str,choices)),choices.index(items[n]),0))
        nodes = rng.sample(list('ABCDEFGHJKLMNPQRSTUVWXYZ'),10)
        edges = list(zip(nodes[:6],nodes[1:7]))+[(nodes[6],nodes[1]),(nodes[7],nodes[8]),(nodes[8],nodes[9])]
        if not yes:
            a,b = edges[rng.randrange(1,6)]
            edges.remove((a,b))
            edges.append((b,a))
        rng.shuffle(edges)
        ask = rng.choice(['Directed links: ','One-way routes: '])+', '.join(f'{a}->{b}' for a,b in edges)
        ask += f'. Can {nodes[0]} reach {nodes[6]}?'+SUFFIX
        rows.append(('reachability',[ask],['Yes','No'],int(not yes),0))
        # Distinct edge lengths identify each vertex uniquely. A reflection reverses handedness.
        x,y,z = rng.sample(range(1,15),3)
        points = [(0,0,0),(x,0,0),(0,y,0),(0,0,z)]
        a,b,c = rng.sample(range(-12,12),3)
        right = [(a+w,b+u,c+(v if yes else -v)) for u,v,w in points]
        rng.shuffle(right)
        left,other = [' '.join(','.join(map(str,p)) for p in shape) for shape in (points,right)]
        ask = f'Same points under rotation and translation? {left} vs {other}'+SUFFIX
        rows.append(('spatial',[ask],['Yes','No'],int(not yes),0))
    return rows


# ------------------------=
# FUNC: benchmark
# DESC: Run isolated sessions, use only valid answer tokens and retain all failures.
# ------------------=
def benchmark(fetch=False,live=False):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    rows,hist = contest(fetch)
    rows.extend(trials())
    inputs = ['\t'.join(turns) for _,turns,*_ in rows]
    if len(set(inputs))!=len(rows):
        raise ValueError('duplicate trial')
    digest = fingerprint(inputs)
    if live:
        from hermes_matrix import forward
        start = time.monotonic()
        logits = forward(inputs,turns=True)
        ref = dict(build=folder.name,sha256=digest,seconds=time.monotonic()-start,logits=logits)
        (folder/'hermes.json').write_text(json.dumps(ref,indent=1)+'\n')
    else:
        ref = json.loads((HERE/'results/transfer_cpu/hermes.json').read_bytes())
    if ref['sha256']!=digest:
        raise ValueError('Hermes inputs changed')
    observed = run('relations-core',[[[s] for s in turns] for _,turns,*_ in rows],quiet=True)
    last = {r['case']:r for r in observed['rows']}
    report = dict(build=folder.name,sha256=digest,hermes_build=ref['build'],seed=SEED,
                  hermes_seconds=ref['seconds'],ariaes_peak=observed['peak_bytes'],
                  ariaes_ms=sum(r['ms'] for r in observed['rows']),human_iq=None,
                  missing_diagrams=sum(row[-1] for row in rows),answers=[],scores={})
    for i,((group,turns,opts,key,_),scores) in enumerate(zip(rows,ref['logits'],strict=True)):
        if len(scores)!=5 or not all(map(math.isfinite,scores)) or last[i]['turn']!=len(turns):
            raise ValueError('incomplete decision')
        reply = last[i]['reply'].strip()
        ariaes = None
        if last[i]['complete']:
            if reply in opts:
                ariaes = opts.index(reply)
            elif len(reply)==1 and reply in 'ABCDE'[:len(opts)]:
                ariaes = 'ABCDE'.index(reply)
        hermes = max(range(len(opts)),key=scores.__getitem__)
        report['answers'].append(dict(group=group,ariaes=ariaes,hermes=hermes,key=key))
    for engine in ('ariaes','hermes'):
        summary = {}
        for group in sorted({r[0] for r in rows}):
            samples = [r for r in report['answers'] if r['group']==group]
            hits = [r[engine]==r['key'] for r in samples]
            blanks = sum(r[engine] is None for r in samples)
            summary[group] = dict(correct=sum(hits),total=len(samples),skipped=blanks)
            if group=='contest':
                points = sum(w*hit for w,hit in zip([5]*10+[6]*10+[8]*5,hits,strict=True))
                summary[group]['earned'] = points
                summary[group]['cohort'] = rank(hist,points+2*min(blanks,10),150)
        report['scores'][engine] = summary
        print(engine,summary)
    report['contest_ceiling'] = rank(hist,150,150)
    (folder/'transfer.json').write_text(json.dumps(report,indent=2)+'\n')
    print(folder)


if __name__=='__main__':
    import sys
    benchmark('--fetch' in sys.argv,'--hermes' in sys.argv)

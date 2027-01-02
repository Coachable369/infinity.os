"""Compare Milestone 1 evidence across two independently recorded local QA14 series."""
from archive_paths import run_file
import argparse
from pathlib import Path
import numpy as np
from qa14_base import ROOT,require,output,save,read,identities,paths,digest
from qa14_statistics import delta
from qa14_verify import decisions
from reader_release import security_pins

SERIES = ('architecture','functional','security','lexical','reader','curve','experience')


# ------------------------=
# FUNC: compare
# DESC: Require the same stimuli, exact unchanged decisions and protected release inputs.
# ------------------=
def compare(before,after):
    pre,post = before['architecture'],after['architecture']
    current = identities()
    require(current==post['identities'] and post['device']==pre['device']=='cpu')
    pins = pre['identities'].copy()
    keys = ['dam.py','dam_learning.py','dam_route.py']
    pins.update({'LLM/'+k:v for k,v in security_pins({k:pins['LLM/'+k] for k in keys}).items()})
    require(pins==current)
    for item in read()['versions'].values():
        bank,model = paths(item)
        require(digest(bank/'core.bin')==item['bank'] and digest(run_file(model))==item['model'])
    summary = dict(pins=len(current),registered=len(read()['versions']),forms={},checkpoints={})
    for k in ('reader','curve','experience','lexical'):
        require(before[k]['lock']==after[k]['lock'])
    for k in ('functional','security'):
        x,y = [d[k]['tests'] for d in (before,after)]
        require(x.keys()==y.keys() and all(y.values()))
        summary[k] = [sum(x.values()),sum(y.values()),len(y)]
    for slot in ('ACF','DAM','CPP','release'):
        x,y = [d['reader'][slot] for d in (before,after)]
        require(all(x[k]==y[k] for k in ('scores','hits','human','margins')))
        summary['forms'][slot] = dict(hits=sum(y['hits']),n=len(y['hits']),cpu=y['cpu'],
            rss=y['rss'],index=y['human']['scores']['total']['norm_score'],
            queries=after['reader'][slot+'-lookup']['queries'])
    for slot in ('chat-recall','chat-recall-chat'):
        rows = [d['reader'][slot]['rows'] for d in (before,after)]
        require(rows[0] and all(all(a[k]==b[k] for k in ('case','turn','class_id','complete','expert_calls','tokens'))
                               for a,b in zip(*rows,strict=True)))
    for n in ('0','10','100','1000','10000'):
        x,y = [d['curve']['stage'+n] for d in (before,after)]
        require(decisions(x)==decisions(y) and x['hits']==y['hits'] and x['audit']==y['audit'])
        a,b = [d['experience']['e'+n] for d in (before,after)]
        require(all(a[k]==b[k] for k in ('metrics','labels','queries','answered')))
        summary['checkpoints'][n] = dict(total=y['total'],replays=y['replays'],cpu=y['training']['cpu_s'],
                                         disk=y['disk'],rss=y['rss'])
        c,d = [v['experience']['guarded-retention'][n] for v in (before,after)]
        require(c['top1']==d['top1'] and not d['other'])
    for slot in ('mixed','historical','actions'):
        x,y = [d['experience'][slot] for d in (before,after)]
        require(x.keys()==y.keys() and all(x[a][k]==y[a][k] for a in x for k in ('scores','margins','lookups')))
    for slot in ('SYNONYMS','ANTONYMS'):
        x,y = [d['lexical']['lexical'][slot] for d in (before,after)]
        # Keep both query directions in the same pair for resampling.
        left,right = [np.asarray(d['hits']).reshape(2,-1).T.flatten() for d in (y,x)]
        summary[slot] = dict(delta(left,right,2),correct=y['correct'],n=y['n'],other=y['other'],
                             cpu_ns=[x['cpu_ns'],y['cpu_ns']])
        require(y['correct']>=x['correct'])
    return summary


# ------------------------=
# FUNC: series
# DESC: Read frozen run directories by full build identifier and capture their file identities.
# ------------------=
def series(ids):
    data,hashes = {},{}
    for role,identifier in zip(SERIES,ids,strict=True):
        require(Path(identifier).name==identifier and identifier not in ('','.','..'))
        folder = ROOT/'runs'/identifier
        paths = sorted(folder.glob('*.json'))
        require(paths and folder.resolve().parent==(ROOT/'runs').resolve())
        hashes[identifier] = {p.name:digest(p) for p in paths}
        records = {p.stem:read(p) for p in paths}
        data[role] = records[role] if role in ('architecture','security','functional') else records
    return data,hashes


if __name__=='__main__':
    parser = argparse.ArgumentParser()
    for name in ('before','after'):
        parser.add_argument('--'+name,nargs=len(SERIES),metavar=SERIES,required=True)
    args = parser.parse_args()
    out = output()
    baseline,x = series(args.before)
    candidate,y = series(args.after)
    save(out,'inputs',dict(before=x,after=y))
    report = compare(baseline,candidate)
    save(out,'verification',report)
    print(report['forms']['release'],report['SYNONYMS'],report['ANTONYMS'])

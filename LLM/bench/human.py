"""Experimental human-reference scores. No cross-cohort pooling or clinical IQ interpretation."""
from collections import Counter
from math import isfinite, sqrt
from statistics import NormalDist
from pathlib import Path
import json
import os
import struct
import subprocess
import time
from human_data import DIGESTS, ROOT, SEED, load_study, load_vocabulary
from human_hermes import fingerprint, measure

TARGET = 145
THRESHOLD = NormalDist(100,15).cdf(TARGET)
REFERENCE = Path(__file__).parent/'results/human/hermes.json'


# ------------------------=
# FUNC: band
# DESC: Conservative 95 percent Wilson envelope for ranks below and at or below a given score.
# ------------------=
def band(n, below, tied):
    z = NormalDist().inv_cdf(.975)
    out = []
    for k, sign in [(below,-1),(below+tied,1)]:
        p = k/n
        value = (k+z*z/2+sign*z*sqrt(k*(1-p)+z*z/4))/(n+z*z)
        out.append(min(1.0,max(0.0,value)))
    return out


# ------------------------=
# FUNC: rank
# DESC: Convert the empirical midrank to a normal score and mark endpoints without extrapolating.
# ------------------=
def rank(hist, raw, maximum, scale=1):
    n = sum(hist.values())
    if n <= 0 or raw > maximum or max(hist)>maximum or any(v<=0 for v in hist.values()):
        raise ValueError('invalid study distribution')
    below = sum(v for k,v in hist.items() if k < raw)
    ties = hist.get(raw,0)
    p = (below+ties/2)/n
    low, high = band(n,below,ties)
    value = NormalDist(100,15).inv_cdf(p) if 0<p<1 else None
    return dict(raw=raw/scale,maximum=maximum/scale,n=n,below=below,tied=ties,
                percentile=round(100*p,4),rank_band_percent=[round(100*b,4) for b in (low,high)],
                norm_score=round(value,2) if value is not None else None,
                outside_observed_range=value is None,point_reaches_target=p>=THRESHOLD,
                lower_bound_reaches_target=low>=THRESHOLD)


# ------------------------=
# FUNC: decide
# DESC: Apply identical positive-support and unique-best policies before exposing any answer keys.
# ------------------=
def decide(section, support):
    if len(support)!=(10 if section=='pairs' else 8) or not all(map(isfinite,support)):
        raise ValueError('invalid support')
    if section=='pairs':
        best = max(support)
        return support.index(best) if best>0 and support.count(best)==1 else None
    return sum(1<<i for i,s in enumerate(support) if s>0)


# ------------------------=
# FUNC: score
# DESC: Score the entire paired cohort and independent vocabulary cohort in their original units.
# ------------------=
def score(tasks, norms, decisions):
    points = Counter()
    maxima = Counter()
    stats = Counter()
    selected = Counter()
    available = Counter()
    for task,choice in zip(tasks,decisions,strict=True):
        if task.section=='pairs':
            if choice is not None and choice not in range(10):
                raise ValueError('invalid pair')
            outcome = 'skipped' if choice is None else 'correct' if choice==task.key else 'incorrect'
            stats[outcome] += 1
            points[task.section] += dict(correct=100,incorrect=-35,skipped=0)[outcome]
        else:
            if choice not in range(256):
                raise ValueError('invalid response mask')
            selected[task.section] += choice.bit_count()
            available[task.section] += len(task.prompts)
            points[task.section] += 2*(choice & task.key).bit_count()-choice.bit_count()
        maxima[task.section] += task.maximum
    for counts in [points,maxima]:
        counts['without_memory'] = counts['V']+counts['R']
        counts['total'] = sum(counts[s] for s in 'VRM')
    result = {k:rank(hist,points[k],maxima[k],100 if k=='pairs' else 1) for k,hist in norms.items()}
    for s in 'VRM':
        result[s].update(selected=selected[s],candidates=available[s],
                         constant_response=selected[s] in (0,available[s]))
    result['pairs'].update({k:stats[k] for k in ['correct','incorrect','skipped']})
    return result


# ------------------------=
# FUNC: evaluate
# DESC: Reset the Ariaes CLI per probe and verify the content identity of all Hermes decisions.
# ------------------=
def evaluate(tasks, norms, prompts, reference):
    if fingerprint(prompts)!=reference['sha256'] or len(prompts)!=len(reference['logits']):
        raise ValueError('Hermes prompts changed, run live inference')
    started = time.monotonic()
    binary = ROOT.parent/'build/cargo/release/ariaes'
    data = subprocess.check_output([binary,'--frames','evidence'],input=('\n'.join(prompts)+'\n').encode())
    elapsed = time.monotonic()-started
    ariaes = list(struct.unpack(f'<{len(prompts)}i',data))
    hermes = [a-b for a,b in reference['logits']]
    report = dict(target=TARGET,required_percentile=100*THRESHOLD,seed=SEED,archives=DIGESTS,
                  prompts_sha256=reference['sha256'],hermes_build=reference['build'],
                  seconds=dict(ariaes=elapsed,hermes=reference['seconds']),ariaes_support=ariaes,
                  human_clinical_iq=None,decisions={},scores={})
    for engine,values in [('ariaes',ariaes),('hermes',hermes)]:
        offset = 0
        decisions = []
        for task in tasks:
            end = offset+len(task.prompts)
            decisions.append(decide(task.section,values[offset:end]))
            offset = end
        if offset!=len(values):
            raise ValueError('trial count mismatch')
        report['decisions'][engine] = decisions
        report['scores'][engine] = score(tasks,norms,decisions)
    highest = max(norms['total'])
    ceiling = rank(norms['total'],highest,sum(t.maximum for t in tasks if t.section!='pairs'))
    report['reference_ceiling'] = ceiling
    report['target_resolvable'] = ceiling['lower_bound_reaches_target']
    report['target_met'] = {
        model: (values['total']['lower_bound_reaches_target'] and
                not values['total']['outside_observed_range'] and
                not any(values[k]['constant_response'] for k in 'VRM'))
        for model,values in report['scores'].items()
    }
    return report


# ------------------------=
# FUNC: benchmark
# DESC: Run a live or replayed comparison, retaining model decisions without participant data.
# ------------------=
def benchmark(fetch=False,live=False):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    tasks,norms = load_study(fetch)
    pairs,norms['pairs'] = load_vocabulary(fetch)
    tasks += pairs
    prompts = [q for t in tasks for q in t.prompts]
    ref = measure(prompts,folder) if live else json.loads(REFERENCE.read_bytes())
    report = evaluate(tasks,norms,prompts,ref)
    report.update(build=folder.name,live_hermes=live)
    (folder/'human.json').write_text(json.dumps(report,indent=2)+'\n')
    print('Experimental cohort scores (100 / SD 15). Adapted inputs. Target',TARGET)
    print('Section               Ariaes   Hermes')
    for key,name in [('V','Vocabulary'),('R','Rotation'),('M','Visible sequence'),('total','Combined'),('without_memory','Excluding memory'),('pairs','Separate word pairs')]:
        values = [report['scores'][e][key]['norm_score'] for e in ['ariaes','hermes']]
        print(f'{name:20}',*(f'{v:8.2f}' if v is not None else ' outside' for v in values))
    for model,values in report['scores'].items():
        constant = [k for k in 'VRM' if values[k]['constant_response']]
        print(model, 'target met', report['target_met'][model],
              'constant-response sections', constant, 'combined percentile',values['total']['percentile'])
    if not report['target_resolvable']:
        print('The cohort is too small to certify this target at the required confidence.')
    print('Reports:',folder)

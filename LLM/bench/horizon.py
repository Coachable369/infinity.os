"""Horizon comparison. All generated checks are independent of training and use native frames."""
import hashlib
import json
import os
import random
from collections import Counter
from itertools import permutations
from pathlib import Path
from chat import ROOT, run
from quality import evaluate, vocabulary
from transfer import summary


# ------------------------=
# FUNC: numeric
# DESC: Sample unseen operand lengths, signs of results and increasing or decreasing progressions.
# ------------------=
def numeric():
    rng = random.Random(126173)
    for length in (3, 6, 12, 24, 48):
        for _ in range(32):
            a = rng.randrange(10**(length-1), 10**length)
            b = rng.randrange(10**(length-1), 10**length)
            yield 'wide_add', f'What is {a} plus {b}?', a+b
            yield 'wide_subtract', f'Subtract {a} from {b}.', b-a
            delta = rng.randrange(1, a//4)
            for step in (delta, -delta):
                yield 'progressions', f'Continue the sequence {a}, {a+step}, {a+2*step}.', a+3*step
            yield 'doubling', f'Extend this pattern {a} {2*a} {4*a} {8*a}.', 16*a
            yield 'pair_sum', f'What comes next in {a} {b} {a+b} {a+2*b}?', 2*a+3*b
    for a in range(61,71):
        for b in range(1,12):
            yield 'extrapolation', f'I have {a} marbles and get {b} more how many do I have', a+b


# ------------------------=
# FUNC: stress
# DESC: Count actual numerical successes, errors and declines with independent oracles and identical prompts.
# ------------------=
def stress(mode):
    items = list(numeric())
    rows = run(mode, [[[q, y]] for _,q,y in items], quiet=True)['rows']
    report = {}
    for (group, _, _), row in zip(items, rows, strict=True):
        totals = report.setdefault(group, Counter())
        totals['total'] += 1
        totals['correct' if row['numeric_pass'] else 'wrong' if row['complete'] else 'declined'] += 1
        totals[row['source']+'_route'] += 1
    return report


# ------------------------=
# FUNC: delayed
# DESC: Test corrections after changing topic, introducing a competing object, and resetting the session.
# ------------------=
def delayed(mode):
    ids = vocabulary(mode)
    colors = 'red blue yellow purple silver green black pink'.split()
    pairs = list(permutations(colors, 2))
    fillers = ['The hat is white.', 'What is pressure?', 'Could you give me an example?',
               'What is friction?', 'What is a queue?', 'What is inertia?', 'What is a bit?',
               'Explain energy.', 'What is a star?', 'Explain a ratio.', 'Give me an example.',
               'What is a map?', 'Tell me about light.', 'What is a browser?']
    report = {}
    for distance in (0,4,9,14):
        cases = [[[f'The door is {a}.'], [f'Actually it is {b}.']] + [[q] for q in fillers[:distance]]
                 + [['What color is the door?']] for a,b in pairs]
        rows = run(mode, cases, quiet=True)['rows'][distance+2::distance+3]
        report[distance] = dict(total=len(pairs), correct=sum(
            r['complete'] and r['class_id']==ids[b] for (_,b),r in zip(pairs,rows,strict=True)),
            declines=sum(not r['complete'] for r in rows))
    return report


# ------------------------=
# FUNC: benchmark
# DESC: Keep fresh model runs distinct from replayed Hermes timing and require identical case order.
# ------------------=
def benchmark(args):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    print(folder,flush=True)
    suite = ROOT/'bench/horizon.json'
    cases = json.loads(suite.read_text())
    modes = ['general','horizon'] if args.dense_only else ['general-core','horizon','horizon-core']
    report = dict(build=folder.name, suite=hashlib.sha256(suite.read_bytes()).hexdigest(), engines={})
    for mode in modes + (['hermes'] if args.hermes or args.reference else []):
        if mode == 'hermes' and args.reference:
            source = Path(args.reference)
            result = json.loads(source.read_bytes())
            expected = [(i,j,q[0],mode) for i,c in enumerate(cases) for j,q in enumerate(c,1)]
            observed = [(r['case'],r['turn'],r['prompt'],r['source']) for r in result['rows']]
            if observed != expected:
                raise ValueError('incompatible reference')
            report['replay_sha256'] = hashlib.sha256(source.read_bytes()).hexdigest()
        else:
            result = run(mode, cases, quiet=True)
        (folder/f'{mode}.json').write_text(json.dumps(result,indent=2)+'\n')
        scores = summary(result)
        scores['sources'] = Counter(r['source'] for r in result['rows'])
        report['engines'][mode] = scores
        print(mode, scores, flush=True)
    if args.quality:
        report['stress'] = {mode:stress(mode) for mode in modes}
        print(report['stress'],flush=True)
        report['context'] = {mode:delayed(mode) for mode in modes}
        print(report['context'],flush=True)
        report['prior'] = evaluate(run, modes, extra=True)
    (folder/'metrics.json').write_text(json.dumps(report,indent=2)+'\n')

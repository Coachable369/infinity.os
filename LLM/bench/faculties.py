"""Independent generation first. Semantic review of meaning and partial replies stays separate."""
import argparse
import hashlib
import json
import os
from pathlib import Path
from chat import ROOT, run

SUITE = Path(__file__).with_name('faculties.json')


# ------------------------=
# FUNC: validate_targets
# DESC: Recompute each numeric reference independently of both model runners.
# ------------------=
def validate_targets(groups):
    swapped = [5, 8, 3, 1]
    swapped[::2], swapped[1::2] = swapped[1::2], swapped[::2]
    numeric = {
        'fluid': {0: 7 + (9-2) * ((13-7)//(4-2)), 1: sum(v*10**i for i,v in enumerate(reversed(swapped))), 3: 4*2*3},
        'spatial': {1: 12*(3-2), 2: -3},
        'quantitative': dict(enumerate([4709+835, 3200-486, 12//4*7, 348//4])),
        'patterns': {0: 155+(155-139), 1: 15+(15-24), 2: 24*(24//12)},
        'logic_code': dict(enumerate([3*2+1, len(range(2,12,3)), len(range(5)), len(range(8))-1])),
    }
    observed = {(group,i):answer for group,items in groups.items()
                for i,(_,answer) in enumerate(items) if isinstance(answer,int)}
    expected = {(group,i):v for group,keys in numeric.items() for i,v in keys.items()}
    if observed != expected:
        raise ValueError('numeric reference and independent calculation disagree')


# ------------------------=
# FUNC: evaluate
# DESC: Supply only questions to each engine, resetting its session before every item.
# ------------------=
def evaluate(folder, modes):
    groups = json.loads(SUITE.read_bytes())
    validate_targets(groups)
    items = [(group, q, target) for group, data in groups.items() for q, target in data]
    assert len(groups) == 8 and len({q for _,q,_ in items}) == len(items)
    cases = [[[q]] for _,q,_ in items]
    for mode in modes:
        result = run(mode, cases)
        result['suite_sha256'] = hashlib.sha256(SUITE.read_bytes()).hexdigest()
        for row, (group, _, target) in zip(result['rows'], items, strict=True):
            row['faculty'] = group
            row['target'] = target
        (folder/f'{mode}.json').write_text(json.dumps(result, indent=2)+'\n')


# ------------------------=
# FUNC: main
# DESC: Record CPU responses for the prior Core and Hermes, or the new Ariaes checkpoint.
# ------------------=
def main():
    p = argparse.ArgumentParser()
    p.add_argument('--reference', action='store_true')
    args = p.parse_args()
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    print(folder)
    evaluate(folder, ('general-core','hermes') if args.reference else ('horizon-core',))


if __name__ == '__main__':
    main()

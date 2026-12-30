"""Out-of-sample tests that require both members of each counterfactual pair to be correct."""
from itertools import permutations, product
import json
import os

from chat import run, ROOT
from quality import vocabulary


# ------------------------=
# FUNC: pairs
# DESC: Test direction changes on separate names and addition outside the fine-tuning operand range.
# ------------------=
def pairs():
    for relation, high, low in [('older', 'oldest', 'youngest'), ('taller', 'tallest', 'shortest')]:
        for a, b, c in permutations('ben cleo gia hugo jay pia'.split(), 3):
            for reverse in (False, True):
                first, second = f'{a} is {relation} than {b}', f'{b} is {relation} than {c}'
                if reverse:
                    first, second = second, first
                root = f'{first} and {second} who is '
                yield relation, [(root + high, a), (root + low, c)]
    for a, b in product(range(61, 71), range(1, 11)):
        yield 'beyond_range', [(f'i have {a} marbles and get {n} more how many do i have', a+n)
                               for n in (b, b+1)]


# ------------------------=
# FUNC: measure
# DESC: Count both-correct, single-correct, declined and wrong outcomes without accessing generated prose.
# ------------------=
def measure(mode):
    ids = vocabulary(mode)
    tests = list(pairs())
    cases = [[[q, label] if isinstance(label, int) else [q]] for _, pair in tests for q, label in pair]
    rows = iter(run(mode, cases, quiet=True)['rows'])
    scores = {}
    for group, pair in tests:
        score = scores.setdefault(group, dict(pairs=0, both=0, one=0, wrong_answers=0, declines=0))
        hits = 0
        for _, target in pair:
            row = next(rows)
            if not row['complete']:
                score['declines'] += 1
            elif (row['numeric_pass'] if isinstance(target, int) else row['class_id'] == ids[target]):
                hits += 1
            else:
                score['wrong_answers'] += 1
        score['pairs'] += 1
        score['both'] += int(hits == 2)
        score['one'] += int(hits == 1)
    assert next(rows, None) is None
    return scores


# ------------------------=
# FUNC: main
# DESC: Measure previous and new independent-prompt engines, keeping each checkpoint separate.
# ------------------=
def main():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    report = dict(build=folder.name)
    for mode in ('raw-core', 'single', 'single-core'):
        report[mode] = measure(mode)
        print(mode, report[mode])
    (folder/'contrast.json').write_text(json.dumps(report, indent=2)+'\n')
    print(folder)


if __name__ == '__main__':
    main()

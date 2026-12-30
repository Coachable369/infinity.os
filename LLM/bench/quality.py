"""Offline deterministic validation using numeric results and native decoder class IDs."""
from itertools import permutations, product
import random
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


# ------------------------=
# FUNC: vocabulary
# DESC: Map expected classes to the corresponding artifact's own numeric vocabulary.
# ------------------=
def vocabulary(mode):
    path = ROOT / 'artifacts'
    if mode != 'original':
        path /= 'dialogue'
    data = (path / 'orbit.bin').read_bytes()
    ids = {}
    pos = 32
    for i in range(struct.unpack_from('<I', data, 8)[0]):
        n = data[pos]
        pos += 1
        ids[data[pos:pos+n].decode('ascii')] = i
        pos += n
    return ids


# ------------------------=
# FUNC: groups
# DESC: Reproduce the frozen validation splits independently with only standard Python libraries.
# ------------------=
def groups():
    math = []
    for i, j in product(range(10), repeat=2):
        for op, value in [('+', i+j), ('-', i-j), ('*', i*j)]:
            math.append([f'please calculate {i} {op} {j}', value])
    yield 'arithmetic', math
    yield 'stories', [[f'i have {i} marbles and get {j} more how many do i have', i+j]
                      for i, j in product(range(1, 21), repeat=2)]
    people = 'ada ben cleo dan eve finn gia hugo iris jay kai leah max nora omar pia'.split()
    triples = list(permutations(people, 3))
    random.Random(814).shuffle(triples)
    order = []
    for i in range(0, len(triples), 17):
        a, b, c = triples[i]
        rel, query = ('older', 'oldest') if i % 2 else ('taller', 'tallest')
        left, right = f'{a} is {rel} than {b}', f'{b} is {rel} than {c}'
        if i % 4 < 2:
            left, right = right, left
        order.append([f'{left} and {right} who is {query}', a])
    yield 'ordering', order
    colors = 'red green blue white yellow purple orange black pink silver gray brown'.split()
    yield 'revision', [[f'the door is {a} then actually it is {b} then what color is the door', b]
                       for a, b in permutations(colors, 2)]


# ------------------------=
# FUNC: evaluate
# DESC: Count all failures, including refusals, with no partial credit for teacher-forced tokens.
# ------------------=
def evaluate(run, modes):
    result = {}
    for mode in modes:
        if mode == 'hermes':
            continue
        scores = result[mode] = {}
        ids = vocabulary(mode)
        for group, items in groups():
            numeric = isinstance(items[0][1], int)
            if not numeric and mode in ('dense', 'core'):
                continue  # IDs compare only neural predictions
            cases = [[pair if numeric else pair[:1]] for pair in items]
            rows = run(mode, cases, quiet=True)['rows']
            correct = sum(row['numeric_pass'] if numeric else
                          row['complete'] and row['class_id'] == ids.get(pair[1], -1)
                          for row, pair in zip(rows, items, strict=True))
            scores[group] = dict(total=len(items), correct=correct,
                                 completed=sum(row['complete'] for row in rows),
                                 expert_calls=sum(row['expert_calls'] for row in rows))
            print(mode, group, scores[group], flush=True)
    return result

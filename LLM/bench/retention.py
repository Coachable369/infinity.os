"""Behavioral checks on the original skill set and independent multi-turn state transitions."""
from collections import Counter
import json
import os
import sys
import tempfile
import subprocess
from pathlib import Path
from functools import lru_cache
from chat import ROOT, run
from quality import groups, vocabulary

sys.path.insert(0, str(ROOT))
from corpus import examples
from evaluate import exercise


# ------------------------=
# FUNC: sequence
# DESC: Execute only a vetted counting program, then compare its sequence of numerical results.
# ------------------=
@lru_cache(maxsize=None)
def sequence(program, reviewed, end, loop):
    if program != reviewed:
        return False  # same execution allowlist as the reviewed functions
    expected = list(range(1, end+1)) if loop else [end]
    if program.startswith('#'):
        with tempfile.TemporaryDirectory(dir=ROOT.parent/'build/tmp') as tmp:
            exe=Path(tmp)/'count'
            subprocess.run(['cc','-std=c11','-x','c','-','-o',exe],input=program.encode(),check=True,timeout=20)
            result=subprocess.run([exe],capture_output=True,check=True,timeout=2)
            actual=list(map(int,result.stdout.splitlines()))
    else:
        actual=[]
        exec(program, {'__builtins__':{},'range':range,'print':actual.append})
    return actual == expected

# ------------------------=
# FUNC: measure
# DESC: Exercise reviewed code, summarize completion, and score actual multi-turn correction outcomes.
# ------------------=
def measure(mode, folder):
    scores = Counter()
    items = [(g, p, y) for s, g, p, y in examples()
             if s == 'val' and g in ('code', 'chat', 'os')]
    for line in (ROOT / 'data/dialogue.tsv').read_text().splitlines():
        topic = line.split('\t')[0]
        items.append(('concept', f'please describe {topic}', None))
        items.append(('follow', f'{topic} then could you give an example', None))
    records = run(mode, [[[p]] for _, p, _ in items], quiet=True)['rows']
    for (group, _, target), row in zip(items, records, strict=True):
        scores[group + '_requests'] += 1
        scores[group + '_completed'] += int(row['complete'])
        if group == 'code' and target.startswith(('def ', 'int ')):
            scores['functions'] += 1
            scores['functions_pass'] += int(row['complete'] and exercise(row['reply'].encode(), target))
        elif group == 'code' and any(w.isdigit() for w in row['prompt'].split()):
            scores['counting_programs'] += 1
            n = next(int(w) for w in reversed(row['prompt'].split()) if w.isdigit())
            loop = ' to '+str(n) in row['prompt']
            scores['counting_pass'] += int(sequence(row['reply'], target, n, loop))
    (folder / f'{mode}-review.json').write_text(json.dumps(records, indent=2) + '\n')
    if mode in ('core', 'dense'):
        # Use separate input lines and change the noun. Verify the token selected by
        # the model after a correction, then check isolation at the next boundary.
        ids = vocabulary(mode)
        cases = []
        targets = []
        for question, expected in dict(groups())['revision']:
            first = question.split()[3]
            cases.append([['What color is the bicycle?'], [f'The bicycle is {first}.'],
                          [f'Actually, it is {expected}.'], ['What color is the bicycle?']])
            targets.append(ids[expected])
        turns = run(mode, cases, quiet=True)['rows']
        for index, target in enumerate(targets):
            reset, set_value, change, recall = turns[4 * index:4 * index + 4]
            scores['conversations'] += 1
            scores['isolation_pass'] += int(reset['source'] == 'clarification')
            scores['correction_pass'] += int(set_value['source'] == change['source'] == 'memory'
                                             and recall['source'] == 'context' and recall['complete']
                                             and recall['class_id'] == target)
        # Entire conversations use new operands and intermediate results outside
        # the training range. These measure session arithmetic, not neural accuracy.
        chains = []
        for i in range(31, 95):
            start = i * (i + 3)
            after = start - (i + 1)
            chains.append([[f'What is {i} * {i+3}?', start],
                           [f'Subtract {i+1} from that.', after],
                           ['Double it.', 2*after],
                           [f'Add {i} to it.', 2*after+i]])
        results = run(mode, chains, quiet=True)['rows']
        scores['arithmetic_chains'] = len(chains)
        scores['full_chains_pass'] = sum(
            all(row['source'] == 'arithmetic' and row['numeric_pass'] for row in results[k:k+4])
            for k in range(0, len(results), 4))
    return dict(scores)


# ------------------------=
# FUNC: main
# DESC: Record comparable results and retain raw completions for manual review outside the release.
# ------------------=
def main():
    folder = ROOT / 'runs' / os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    report = dict(build=folder.name, results={})
    modes = ('raw','raw-core','single','single-core') if '--general' in sys.argv else ('original', 'raw', 'raw-core', 'dense', 'core')
    for mode in modes:
        report['results'][mode] = measure(mode, folder)
        print(mode, report['results'][mode], flush=True)
    (folder / 'retention.json').write_text(json.dumps(report, indent=2) + '\n')
    print(folder)


if __name__ == '__main__':
    main()

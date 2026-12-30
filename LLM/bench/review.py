"""Aggregate explicit semantic judgments bound to a particular set of model replies."""
from pathlib import Path
import argparse
import hashlib
import json
from faculties import SUITE, validate_targets


# ------------------------=
# FUNC: score
# DESC: Validate the reviewed trials, then count correct, declined and truncated answers separately.
# ------------------=
def score(folder):
    review = json.loads((folder/'review.json').read_bytes())
    suite = json.loads(SUITE.read_bytes())
    validate_targets(suite)
    fingerprint = hashlib.sha256(SUITE.read_bytes()).hexdigest()
    items = [(group, prompt, target) for group, pairs in suite.items() for prompt, target in pairs]
    results = {}
    for mode, judgment in review['engines'].items():
        data = (folder/f'{mode}.json').read_bytes()
        run = json.loads(data)
        if run['suite_sha256'] != fingerprint or hashlib.sha256(data).hexdigest() != judgment['sha256']:
            raise ValueError(f'{mode}: suite or replies changed, review again')
        correct = set(judgment['correct'])
        if len(correct) != len(judgment['correct']) or not correct.issubset(range(len(items))):
            raise ValueError('invalid or duplicate case number')
        counts = {k:dict(total=0, correct=0, declined=0, truncated=0, complete_correct=0) for k in suite}
        for i, (row, expected) in enumerate(zip(run['rows'],items,strict=True)):
            if (row['case'],row['turn'],row['faculty'],row['prompt'],row['target']) != (i,1,*expected):
                raise ValueError(f'{mode}: mismatched trial {i}')
            if i in correct and not row['reply']:
                raise ValueError(f'{mode}: missing answer {i}')
            group = counts[row['faculty']]
            group['total'] += 1
            group['correct'] += int(i in correct)
            group['complete_correct'] += int(i in correct and row['complete'])
            group['declined'] += int(not row['reply'])
            group['truncated'] += int(bool(row['reply']) and not row['complete'])
        results[mode] = dict(faculties=counts, overall={
            key: sum(group[key] for group in counts.values()) for key in next(iter(counts.values()))})
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('folder', type=Path)
    print(json.dumps(score(parser.parse_args().folder), indent=2))

"""Audit the actual encoded train/dev separation and report prior exposure on the small Hermes comparison."""
import json
import os
import sys

from contrast_probe import pairs
from quality import groups, challenge, ROOT

sys.path.insert(0, str(ROOT))
from dialogue import expanded
from corpus import words


# ------------------------=
# FUNC: main
# DESC: Reject any token collision with training on the scored questions and verify all numeric labels.
# ------------------=
def main():
    vocab, data = expanded(True, True)
    ids = {word: index for index, word in enumerate(vocab)}
    train = {tuple(x) for (split, group), rows in data.items() if split == 'train' and group != 'image'
             for x, _, _ in rows}
    dev = {tuple(x): tuple(y) for (split, group), rows in data.items() if split == 'val' and group != 'image'
           for x, y, _ in rows}
    assert train.isdisjoint(dev)
    report = dict(vocab=len(ids), training_inputs=len(train), development_inputs=len(dev),
                  checks={}, prior_exposure=[])
    for group, cases in list(groups()) + list(challenge()):
        for q, target in cases:
            encoded = (2, *(ids.get(w, 1) for w in words(q, True)), 3)
            assert encoded not in train, (group, q)
            if group not in ('novel_counts', 'novel_order'):
                assert dev[encoded] == (*(ids[w] for w in words(str(target))), 4), (group, q)
        report['checks'][group] = len(cases)
    for group, pair in pairs():
        # Forward questions are controls. Hold out the inverse question on the same premises.
        for q, _ in (pair if group == 'beyond_range' else pair[1:]):
            assert (2, *(ids.get(w, 1) for w in words(q, True)), 3) not in train, (group, q)
        report['checks'][group] = report['checks'].get(group, 0) + 1
    for suite in ('transfer', 'paired'):
        cases = json.loads((ROOT/'bench'/(suite+'.json')).read_text())
        for i, case in enumerate(cases):
            history = []
            for j, turn in enumerate(case, 1):
                history.append(turn[0])
                for window in range(1, len(history)+1):
                    text = ' then '.join(history[-window:])
                    if (2, *(ids.get(w, 1) for w in words(text, True)), 3) in train:
                        report['prior_exposure'].append(dict(suite=suite, case=i, turn=j, window=window))
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    (folder/'split.json').write_text(json.dumps(report, indent=2)+'\n')
    print(folder, report)


if __name__ == '__main__':
    main()

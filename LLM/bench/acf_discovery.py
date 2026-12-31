"""Frozen masked-definition diagnostic. WordNet is a legacy dependency, not blind training data."""
from collections import defaultdict
import json
import os
from pathlib import Path
import random
import re
import zipfile

from acf_route_check import paired
from acf_lock import ROOT, OUT, digest
from standard import seal
from relations import ARCHIVE, SHA
from acf.engine import Fabric, Goal
from acf.native import Native, sources, concepts

SEED = 20261231

# ------------------------=
# FUNC: draw
# DESC: Select first eligible noun senses in archive order and hide both alternatives.
# ------------------=
def draw(records):
    if digest(ARCHIVE) != SHA:
        raise ValueError('dictionary drift')
    subjects = {s.lower() for s, _, _ in records if s.isalpha() and concepts(s)}
    training = {' '.join(t.lower().split()) for row in records for t in row[1:]}
    eligible = {}
    with zipfile.ZipFile(ARCHIVE) as archive, archive.open('wordnet/data.noun') as stream:
        for line in stream:
            if line[:1].isspace():
                continue
            body, _, gloss = line.decode('ascii').partition('|')
            fields = body.split()
            aliases = set(fields[4:4+2*int(fields[3], 16):2])
            keys = subjects.intersection(aliases).difference(eligible)
            if not keys:
                continue
            description = ' '.join(gloss.lower().split(';')[0].split())
            if description in training or len(description) > 1024:
                continue
            words = re.findall('[a-z0-9]+', description)
            masked = ' '.join(w for w in words if w not in subjects and w not in aliases)
            if len(concepts(masked)) >= 3:
                for word in sorted(keys):
                    eligible[word] = fields[1], aliases, masked
    rng = random.Random(SEED)
    rows = []
    seen = set()
    for title in sorted(eligible):
        category, names, masked = eligible[title]
        if masked in seen:
            continue
        pool = [w for w in sorted(eligible) if names.isdisjoint(eligible[w][1])]
        peers = [w for w in pool if eligible[w][0] == category]
        other = rng.choice(peers or pool)
        options = [title, other]
        rng.shuffle(options)
        if set(options).intersection(masked.split()):
            raise ValueError('visible option')
        rows.append((masked, tuple(options), options.index(title), bool(peers)))
        seen.add(masked)
    if not rows:
        raise ValueError('empty panel')
    return rows

# ------------------------=
# FUNC: winner
# DESC: Leave a tie unanswered instead of crediting an option by position.
# ------------------=
def winner(scores):
    return None if scores[0] == scores[1] else int(scores[1] > scores[0])

# ------------------------=
# FUNC: run
# DESC: Bind the sample before inference and score every route with abstentions as errors.
# ------------------=
def run():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    records = sources()
    rows = draw(records)
    report = dict(build=folder.name, seed=SEED, n=len(rows), same_category=sum(r[3] for r in rows),
                  dictionary=SHA, records=seal(records), panel=seal(rows), code=digest(Path(__file__)),
                  runtime=digest(OUT/'recheck.json'), independent_of_legacy_training=False, promoted=False)
    (folder/'lock.json').write_text(json.dumps(report))
    bags = defaultdict(set)
    for s, explanation, example in records:
        bags[s.lower()].update(concepts(explanation+' '+example))
    outcomes = defaultdict(list)
    answered = defaultdict(int)
    native = Native()
    try:
        fabric = Fabric(native)
        for text, options, key, _ in rows:
            task = Goal(text, options)
            tokens = set(concepts(text))
            picks = {m: fabric.decide(task, mode=m).index
                     for m in ('static', 'associative', 'random', 'goal', 'full')}
            picks['overlap'] = winner([len(tokens & bags[w]) for w in options])
            for arm, graph in [('direct', fabric.source), ('random_direct', fabric.random)]:
                weights = defaultdict(float)
                for word in sorted(tokens):
                    for edge in graph.links('c:'+word, 'any'):
                        weights[edge.dst] += edge.strength
                picks[arm] = winner([weights['c:'+w] for w in options])
            for name, pick in picks.items():
                outcomes[name].append(int(pick == key))
                answered[name] += int(pick is not None)
    finally:
        native.close()
    report.update(correct={k: sum(v) for k,v in outcomes.items()}, answered=answered,
                  primary=paired(outcomes['full'], outcomes['static']),
                  descriptive=paired(outcomes['direct'], outcomes['random_direct']))
    (folder/'discovery.json').write_text(json.dumps(report, indent=2)+'\n')
    print(report)

if __name__ == '__main__':
    run()

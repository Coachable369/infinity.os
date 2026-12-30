"""Unassisted cross-turn checks for the actual native chat engine, with typed class scoring."""
from itertools import permutations
from chat import run, ROOT
from quality import vocabulary
import json
import os


# ------------------------=
# FUNC: probe
# DESC: Evaluate corrections and shifted locations with identical final questions but different histories.
# ------------------=
def probe(mode, folder):
    ids = vocabulary(mode)
    report = {}
    for domain, names in [('color','red green blue white yellow purple orange black pink silver gray brown'),
                          ('recall','drawer shelf desk bag box car kitchen garden bedroom garage cabinet table'),
                          ('location','drawer shelf desk bag box car kitchen garden bedroom garage cabinet table')]:
        pairs = list(permutations(names.split(),2))
        if domain == 'color':
            cases = [[[f'The door is {a}.'], [f'Actually it is {b}.'], ['What color is the door?']]
                     for a,b in pairs]
        elif domain == 'recall':
            cases = [[[f'Mia put the hat in the {a}. Then she moved it to the {b}.'], ['Where is the hat?']]
                     for a,b in pairs]
        else:
            cases = [[[f'Mia put the hat in the {a}.'], [f'She moved it to the {b}. Where is the hat?']]
                     for a,b in pairs]
        rows = run(mode,cases,quiet=True)['rows']
        answers = rows[len(cases[0])-1::len(cases[0])]
        report[domain] = dict(total=len(pairs), completed=sum(r['complete'] for r in answers),
                              correct=sum(r['complete'] and r['class_id']==ids.get(b,-1)
                                          for r,(_,b) in zip(answers,pairs,strict=True)))
    topics=[s.split('\t')[0] for s in (ROOT/'data/world.tsv').read_text().splitlines()]
    records=run(mode,[[[f'Please describe {t}.'],['Give an example.']] for t in topics],quiet=True)
    (folder/f'{mode}-topics.json').write_text(json.dumps(records,indent=2)+'\n')
    report['concepts']=dict(total=len(topics), returned=sum(r['complete'] for r in records['rows'][::2]),
                            follow_returned=sum(r['complete'] for r in records['rows'][1::2]))
    return report


# ------------------------=
# FUNC: main
# DESC: Compare with the no-history control and save raw replies separately for semantic review.
# ------------------=
def main():
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    report={'build':folder.name}
    for mode in ('single','general','single-core','general-core'):
        report[mode]=probe(mode,folder)
        print(mode,report[mode])
    (folder/'probe.json').write_text(json.dumps(report,indent=2)+'\n')
    print(folder)


if __name__=='__main__':
    main()

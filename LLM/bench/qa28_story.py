"""Fit local variable projections from the public bAbI English train split only."""
from dataclasses import asdict
import tarfile
import time

from qa14_base import ROOT, digest, output, require, save
from story_induction import fit

SOURCE='84f5296ab9a1ad0dc9464e08c491d65cd08830fca3acae9ab86f75e0fb81573c'


# ------------------------=
# FUNC: training
# DESC: Read only the pinned English training members and resolve provided support indices.
# ------------------=
def training(path):
    require(digest(path)==SOURCE)
    with tarfile.open(path) as arc:
        members=[m for m in arc if '/en/qa' in m.name and m.name.endswith('_train.txt')]
        require(len(members)==20)
        for m in sorted(members,key=lambda x:x.name):
            for row in arc.extractfile(m):
                index,text=row.decode().strip().split(' ',1)
                if index=='1':
                    facts={}
                if '\t' not in text:
                    facts[index]=text
                else:
                    query,answer,refs=text.split('\t')
                    yield query.strip(),tuple(facts[k] for k in refs.split()),answer


# ------------------------=
# FUNC: train
# DESC: Record CPU time, data identity and compact rule counts without storing examples.
# ------------------=
def train(out):
    start=time.process_time()
    rules=fit(training(ROOT.parent/'build/ariaes/r26/corpus.tar.gz'))
    require(0<len(rules)<=512)
    save(out,'projections',dict(version=1,source=SOURCE,rules=[asdict(r) for r in rules]))
    path=out/'projections.json'
    stats=dict(cpu=time.process_time()-start,bytes=path.stat().st_size,sha256=digest(path),
               rules=len(rules),joins=sum(len(r.clauses)==3 for r in rules))
    print(stats)
    save(out,'fit',stats)
    return rules


if __name__=='__main__':
    train(output())

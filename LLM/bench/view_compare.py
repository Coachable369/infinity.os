"""Paired CPU transfer, including independent cameras and novel verbal phrasings."""
from archive_paths import run_file
import json
import os
import sys
import numpy as np
from standard import BIN, ROOT, read, probe, digest, panel, evaluate, pick, SUFFIX
from human_hermes import fingerprint, measure
from spatial import project
from test_spatial import render
from versions import paths

# ------------------------=
# FUNC: challenges
# DESC: Contrast new word pairings and two views of unseen branched trees with equal cube counts.
# ------------------=
def challenges():
    rng=np.random.default_rng(50147712)
    words=[row.split() for row in """
abandon desert
abrupt sudden
abundant plentiful
adore love
agile nimble
alleviate relieve
apparent obvious
apprehensive anxious
arduous strenuous
astonished amazed
audacious daring
barren infertile
beneficial advantageous
candid frank
cease stop
coherent logical
contemplate ponder
cordial friendly
courteous polite
credible believable
deceive mislead
delicate fragile
diligent industrious
drowsy sleepy
eager keen
elegant graceful
enormous immense
entire whole
eradicate eliminate
essential necessary
exhausted tired
faint weak
fearless brave
forbid prohibit
forgive pardon
frugal thrifty
gigantic massive
hostile unfriendly
humble modest
illuminate light
imitate copy
immaculate spotless
impartial unbiased
inquire ask
joy delight
lenient tolerant
liberty freedom
magnificent splendid
mandatory compulsory
mysterious enigmatic
neglect ignore
notorious infamous
peculiar odd
permanent lasting
precise exact
prevent hinder
purchase buy
reliable dependable
reluctant unwilling
remote distant
sufficient adequate
temporary transient
vacant empty
vivid brilliant
""".strip().splitlines()]
    for i,(a,b) in enumerate(words):
        for other in (b,words[(i+17)%len(words)][1]):
            fmt=['Could {} and {} be synonyms?', 'Does {} have a similar meaning to {}?',
                 'Are {} and {} alike in meaning?', 'Is {} roughly equivalent to {}?'][i%4]
            yield 'verbal',fmt.format(a,other)+SUFFIX,other==b
    points=np.zeros((32,11,3))
    for i in range(1,11):
        parent=rng.integers(0,i,32)
        points[:,i]=points[np.arange(32),parent]+np.eye(3)[rng.integers(3,size=32)]*rng.choice([-1,1],size=(32,1))
    a,b=project(points,rng),project(points,rng)
    for i,image in enumerate(a):
        for j in (i,(i+1)%len(a)):
            yield 'spatial',f'Could rotation align these solid figures? {render(image,".xyz")} vs {render(b[j],".xyz")}?'+SUFFIX,j==i

# ------------------------=
# FUNC: run
# DESC: Freeze identical anonymous inputs for the local Hermes runner and both native Ariaes versions.
# ------------------=
def run():
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    print(folder,flush=True)
    tasks,norms=panel()
    suite=list(challenges())
    questions=[q for _,q,_ in suite]+[p for t in tasks for p in t.prompts]
    if len(sys.argv)==1:
        from hermes_matrix import MODEL
        meta=dict(model=digest(ROOT.parent/MODEL),device='cpu',prompts=fingerprint(questions))
        (folder/'lock.json').write_text(json.dumps(meta)+'\n')
        measure(questions,folder)
        return
    versions=read(ROOT/'artifacts/versions.json')['versions']
    candidate=ROOT/'runs'/sys.argv[2]
    source=read(candidate/'core.json')['parent_sha256']
    parent_id,entry=next((name,v) for name,v in versions.items() if v['bank']==source)
    parent=paths(entry)[0]
    ref=ROOT/'runs'/sys.argv[1]
    hermes=read(ref/'hermes.json')
    if hermes['sha256']!=fingerprint(questions) or len(hermes['logits'])!=len(questions):
        raise ValueError('unpaired evaluation')
    report=dict(hermes=read(ref/'lock.json'),reference_build=ref.name,models={})
    for name,path in [('Hermes',None),(parent_id,parent),('candidate',candidate)]:
        if path:
            meta=read(path/'core.json')
            if digest(run_file(path))!=meta['backbone_sha256'] or digest(path/'core.bin')!=meta['sha256']:
                raise ValueError('unverified model')
            values=probe([BIN/'assess',run_file(path),path/'core.bin',meta['sha256']],'binary',questions,1)
        else:
            values=[a-b for a,b in hermes['logits']]
        result=dict(build=path.name if path else ref.name,human=evaluate(tasks,norms,values[len(suite):]),margins=values)
        for group in ('verbal','spatial'):
            rows=[(pick([v,0]),1-int(y)) for v,(k,_,y) in zip(values[:len(suite)],suite,strict=True) if k==group]
            result[group]=dict(n=len(rows),correct=sum(a==b for a,b in rows),answered=sum(a>=0 for a,b in rows))
        report['models'][name]=result
        print(name,result['verbal'],result['spatial'],[(k,v['raw'],v['norm_score']) for k,v in result['human']['scores'].items()])
    (folder/'comparison.json').write_text(json.dumps(report,allow_nan=False,separators=(',',':'))+'\n')

if __name__=='__main__':
    run()

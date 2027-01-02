"""Independent word contrasts across opposition, related concepts, and unrelated words."""
from archive_paths import run_file
import json
import os
from standard import ROOT, SUFFIX, read, digest, probe, BIN, pick
from depth import MODEL_SHA
from human_hermes import measure,fingerprint
from induction import REVERSE

CASES={
    'opposed':'''high low
good bad
win lose
rise fall
wet dry
hot cold
true false
open closed
love hate
increase decrease
success failure
happy sad
fast slow
push pull
large small
deep shallow
full empty
black white
strong weak
young old
long short
wide narrow
buy sell
hard soft''',
    'related':'''cat dog
car bicycle
blue purple
apple pear
guitar piano
rain snow
doctor nurse
kitchen bedroom
sister cousin
table chair
hand finger
earth moon
cake bread
paper pen
spoon fork
tiger lion
train bus
book library
office desk
summer autumn
cloud sky
lake river
silver gold
coffee tea''',
    'unrelated':'''pencil cat
apple horse
happy engine
camera potato
stone melody
eagle mirror
paper mountain
cheese window
book orange
desert clock
carrot violin
school feather
shoe idea
bread star
forest jacket
soup rocket
butter train
guitar flower
rain computer
fork cloud
blue door
rabbit lamp
lemon bird
green chair'''}
# ------------------------=
# FUNC: cases
# DESC: Keep the manual examples outside optimization and vary answer order independently of truth.
# ------------------=
def cases():
    for kind,lines in CASES.items():
        for i,row in enumerate(lines.splitlines()):
            a,b=row.split()
            yield kind,f'Is {a} the opposite of {b}?'+(SUFFIX if i%2 else REVERSE),int((kind=='opposed')==bool(i%2))

# ------------------------=
# FUNC: compare
# DESC: Score the independent check with a single pinned CPU reference and paired native models.
# ------------------=
def compare(parent,candidate,hermes):
    items=list(cases())
    prompts=[q for _,q,_ in items]
    if hermes['sha256']!=fingerprint(prompts):
        raise ValueError('changed prompts')
    arms={'Hermes':[a-b for a,b in hermes['logits']]}
    for name,folder in [('before',parent),('after',candidate)]:
        meta=read(folder/'core.json')
        arms[name]=probe([BIN/'assess',run_file(folder),folder/'core.bin',meta['sha256']],'binary',prompts,1)
    scores={}
    for k,m in arms.items():
        scores[k]={g:sum(pick([v,0.])==1-y for (kind,_,y),v in zip(items,m,strict=True) if g==kind) for g in CASES}
    return dict(margins=arms,scores=scores,hermes=hermes['build'],prompts=hermes['sha256'])

if __name__=='__main__':
    from hermes_matrix import MODEL
    if digest(ROOT.parent/MODEL)!=MODEL_SHA:
        raise ValueError('unverified reference')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    measure([q for _,q,_ in cases()],out)

# ------------------------=
# FUNC: acceptance
# DESC: Guard lexical specificity and ordinary CLI decisions before the release pointer moves.
# ------------------=
def acceptance(parent,candidate):
    from chat import run
    from quality import vocabulary
    from unittest.mock import patch
    path=ROOT/'bench/results/contrast-generalization-hermes.json'
    if digest(path)!='617e3b61f3a77483d642dafefd24bd472f2500a36e0cc5061a1d6d3b0f4b6a06':
        raise ValueError('changed contrast reference')
    result=compare(parent,candidate,read(path))
    for k,n in result['scores']['after'].items():
        if n<max(18,result['scores']['before'][k]):
            raise ValueError('contrast regression '+k)
    questions=['a b c maps to b c a. Does d e f map to e f d?',
               'a b c maps to b c a. Does d e f map to e d f?',
               'Series: 1, 2, 4, 8, 16. Is 32 next?',
               'Series: 1, 2, 4, 8, 16. Is 33 next?',
               'Are hot and cold opposites?', 'Are cat and pencil opposites?']
    ids=vocabulary('recall')
    with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(run_file(candidate)),ARIAES_RECALL_BANK=str(candidate/'core.bin'),
                    ARIAES_RECALL_SHA256=read(candidate/'core.json')['sha256']):
        rows=run('recall',[[[q]] for q in questions],quiet=True)['rows']
    result['native']=[r['class_id'] for r in rows if r['complete'] and r['source']=='neural']
    if result['native']!=[ids['yes'],ids['no']]*3:
        raise ValueError('ordinary question regression')
    return result

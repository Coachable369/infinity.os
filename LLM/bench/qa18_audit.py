"""Post-run security, original lexical cohorts, CLI replay and diagnostic checks."""
import subprocess
import json
from qa18_base import *
from qa17_eval import clean,GroundedIndex
from qa16_panel import lexical
from qa14_statistics import delta,holm
from nsg_reader import models
from nsg import Grounding

# ------------------------=
# FUNC: audit
# DESC: Compare only structured API fields, locked input hashes, arrays and decisions.
# ------------------=
def audit(out):
    require(identities()==read(folder(52918)/'lock.json')['pins'])
    model=load()
    current=lexical(out,lambda db:GroundedIndex(db,model,'full'))
    save(out,'lex-full',current)
    old=read(folder(52672)/'lex-full.json')
    for k in old:
        require(all(old[k][field]==current[k][field] for field in ('hits','empty','other')))
    clean(out)
    require(read(out/'clean.json')==read(folder(52681)/'clean.json'))
    p=[ROOT/'ariaes','--experimental-nsg','Rain is above Sand.','Sand is above Water.','Is Rain above Water?']
    decoder=json.JSONDecoder()
    parsed=[]
    for _ in range(2):
        text=subprocess.check_output(p,timeout=40).decode().strip()
        seq=[]
        while text:
            msg,i=decoder.raw_decode(text)
            text=text[i:].strip()
            seq.append(msg['verdict'])
        parsed.append(seq)
    require(len(parsed[0])==3 and parsed[0]==parsed[1] and parsed[0][-1]['value'] is True)
    pair=models()
    owner,other=Grounding(pair),Grounding(pair)
    try:
        other.parse('Is Rain above Water?',owner.parse('Rain is above Water.'))
    except ValueError:
        pass
    else:
        require(False)
    records=locked()
    checks=read(folder(53523)/'full-details.json')
    false_support=sum(row['group']=='invalid' and r['state']=='supported' for row,r in zip(records,checks,strict=True))
    require(not false_support)
    # Secondary hybrid vs equally routed non-neural fallback using the same frozen prior.
    prior=read(folder(52930)/'M3.json')['values']
    grammar=read(folder(53523)/'grammar.json')['values']
    batch=read(folder(53523)/'batch.json')['hits']
    control=[int((v or g)*(2*r['label']-1)>0) for v,g,r in zip(prior,grammar,records,strict=True)]
    comparison={}
    for key in read(folder(52918)/'lock.json')['primary']:
        idx=[i for i,q in enumerate(records) if q['group'] in key.split('+')]
        comparison[key]=delta([batch[i] for i in idx],[control[i] for i in idx],8)
    save(out,'audit',dict(hybrid=sum(batch),grammar_fallback=sum(control),effects=holm(comparison),
              cli=parsed[0][-1],false_support=false_support,isolated=True,pins=identities()))
    print(sum(batch),sum(control),comparison)

if __name__=='__main__':
    audit(output())

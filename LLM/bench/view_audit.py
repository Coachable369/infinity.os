"""Separate transfer to new wording from transfer to pairs without direct lexical supervision."""
from collections import Counter
import os
import sys
import json
from standard import ROOT,read,pick
from meaning_train import graph,indirect_links
from view_compare import challenges,fingerprint,panel

# ------------------------=
# FUNC: audit
# DESC: Attribute lexical scores to direct source associations and absent edges, without changing inputs.
# ------------------=
def audit():
    folder=ROOT/'bench/results/candidates'/(sys.argv[1] if len(sys.argv)>1 else '0.4.0-rc.2')
    record=read(folder/'comparison.json')
    language=read(folder/'core.json')['language']
    names,ids,links,near,held,opp=graph()
    count=language.get('bridges',0)
    bridges=indirect_links(names,ids,links,near,held,opp) if count else []
    assert len(bridges)==count
    inferred={(names[i],names[j]) for i,j in bridges}
    contrasts=set(opp)|{(b,a) for a,b in opp}
    tasks,_=panel()
    trials=list(challenges())
    assert fingerprint([q for _,q,_ in trials]+[p for t in tasks for p in t.prompts])==record['hermes']['prompts']
    result={}
    for name,row in record['models'].items():
        stats=Counter()
        for (group,q,y),v in zip(trials,row['margins'][:len(trials)],strict=True):
            if group!='verbal':
                continue
            tokens=q.split('?')[0].split()
            a,b=(tokens[1],tokens[3]) if tokens[0] in ('Could','Are') else (tokens[1],tokens[-1])
            direct=b in links.get(a,()) or b in near.get(a,()) or (a,b) in contrasts
            indirect=(a,b) in inferred or (b,a) in inferred
            key=('direct' if direct else 'indirect' if indirect else 'unlinked')+('_positive' if y else '_negative')
            stats[key]+=1
            stats[key+'_correct']+=pick([v,0.])==1-int(y)
        result[name]=stats
    if (folder/'lexical.json').exists():
        assert result==read(folder/'lexical.json')
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    (folder/'lexical.json').write_text(json.dumps(result,indent=2)+'\n')
    print(folder,result)

if __name__=='__main__':
    audit()

"""Post-lock diagnostic only. Reconstruct intended graphs using generator metadata, never called by Ariaes."""
import random,re
from qa19_learn import *
from ard import Scene,Edge
from ard_reason import infer,separate,choose

# ------------------------=
# FUNC: annotations
# DESC: Supply canonical predicate annotations for the 24 generator constructions, without labels.
# ------------------=
def annotations():
    rng=random.Random(189707)
    names='Vela Ursa Kepler Deneb Solis Gema Navi Tolra Kian Zev Cora Dax Orin Mira Thia Yara'.split()
    kinds='before before above inside left heavier heavier faster faster overtook feeds feeds causes causes above above above owns unlocked feeds opened above left causes'.split()
    for i,k in enumerate(kinds):
        for j in range(8):
            a,b,c=rng.sample(names,3)
            if i in (0,2,3,4,5,7,8,11):
                edges=[Edge(a,k,b),Edge(b,k,c)]
            elif i==23:
                edges=[Edge(a,k,c,requires=(('ready',True),))]
            else:
                edges=[Edge(a,k,c)]
            # Keep event identity distinct from related verbs in the reference constructions.
            query={18:'opened',20:'unlocked'}.get(i,k)
            yield Scene(edges=edges,facts={'ready':True}),a,c,query

# ------------------------=
# FUNC: control
# DESC: Report the effect of accepting versus rejecting the assumed semantic equivalence.
# ------------------=
def control(out):
    rows=panel19()['rows']
    for arm in ('strict','intended'):
        votes=[]
        start=metrics()
        for row,(scene,a,c,k) in zip(rows,annotations(),strict=True):
            stem,options=separate(row['prompt'])
            question=stem.rsplit('?',1)[0].rsplit('.',1)[-1]
            x,y=re.findall(r'\b(?:'+a+'|'+c+r')\b',question)
            scene.query=Edge(x,k if arm=='strict' else scene.edges[0].kind,y)
            result=infer(scene,extra_ordered=('faster',))
            if result.state=='unknown':
                result.state='insufficient'
            votes.append(choose(stem,options,result))
        score(out,arm,rows,votes,start)
    require(identities()==read(folder(55768)/'lock.json')['pins'])

if __name__=='__main__':
    control(output())

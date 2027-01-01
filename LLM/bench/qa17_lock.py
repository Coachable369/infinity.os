"""Evaluation-only generation. Inference receives prose and two answer choices, never row metadata."""
import random
from collections import Counter
from zipfile import ZipFile
from qa14_base import output,save,require,read,digest,identities,ROOT
from qa16_eval import folder,seal
from simverb import ARCHIVE,SOURCE_SHA

SEED = 30659271
# Each family has its own gold generator. Withhold full chains and graph topologies from fitting.
FAMILIES = [
 ('ridge','above','stands higher than','sits underneath','higher than'),
 ('trail','before','came earlier than','was later than','earlier than'),
 ('vault','inside','is enclosed by','holds','inside'),
 ('relay','before','finished before','finished after','before'),
 ('crane','above','is suspended above','hangs below','above'),
 ('delta','left','is to the west of','lies east of','west of'),
 ('circuit','feeds','supplies','draws power from','upstream of'),
 ('clinic','causes','brings about','is induced by','a cause of'),
 ('archive','inside','is stored in','contains','inside'),
 ('casting','heavier','outweighs','is lighter than','heavier than'),
 ('orbit','left','sits left of','is right of','left of'),
 ('lineage','parent','is a parent of','is a child of','an ancestor of')]
NAMES = 'Noro Talvi Pexi Bralo Suma Varo Kapi Jemi Xeno Fera Bexa Lumo Wati Goru Yeko Davi'.split()


# ------------------------=
# FUNC: item
# DESC: Counterbalance the position of the answer within every family and separate metadata from stimuli.
# ------------------=
def item(group,family,text,yes,no,key,**data):
    require(yes!=no)
    a,b = (yes,no) if key else (no,yes)
    return dict(group=group,family=family,prompt=f'{text} A) {a} B) {b} Answer A or B.',label=key,**data)


# ------------------------=
# FUNC: relations
# DESC: Independently generate shuffled paths, disconnected components and reversed narrative order.
# ------------------=
def relations(r):
    for i,(domain,pred,forward,back,relation) in enumerate(FAMILIES):
        keys = [0,1]*4
        r.shuffle(keys)
        for j,key in enumerate(keys):
            nodes = r.sample(NAMES,7)
            chain = nodes[:3+j%3]
            pairs = list(zip(chain,chain[1:]))+[(nodes[5],nodes[6])]
            facts = [f'{a} {forward} {b}.' if r.randrange(2) else f'{b} {back} {a}.' for a,b in pairs]
            facts.append(f'{nodes[5]} is green.')
            r.shuffle(facts)
            first,last = chain[0],chain[-1]
            if j%2:
                first,last = last,first
            q = f'In the {domain}, '+ ' '.join(facts)+f' Is {first} {relation} {last}?'
            yield item('composition',domain,q,*(['No','Yes'] if j%2 else ['Yes','No']),key,
                       edges=[[a.lower(),pred,b.lower()] for a,b in pairs],query=[first.lower(),pred,last.lower()])


# ------------------------=
# FUNC: invalid
# DESC: Require discrimination between observations, interventions, blocked conditions and inconsistent reports.
# ------------------=
def invalid(r):
    for name in ['association','unmet','contradiction','intervention','enabled','coincidence']:
        for j in range(8):
            a,b,c = [NAMES[j]]+r.sample(NAMES[8:],2)
            clauses = dict(association=f'{a} varies with {b}.',unmet=f'{a} activates {b} only when {c} is present. {c} is absent.',
                           contradiction=f'{a} triggers {b}. {a} never triggers {b}.',
                           intervention=f'Switching on {a} consistently triggers {b} in controlled trials.',
                           enabled=f'{a} activates {b} when {c} is present. {c} is present.',
                           coincidence=f'{b} is often observed alongside {a}.')
            valid = int(name in ('enabled','intervention'))
            text = clauses[name]+f' Is there sufficient evidence that {a} causes {b} here?'
            yield item('validity',name,text,*(['Yes','No'] if valid else ['No','Yes']),j%2,valid=valid)


# ------------------------=
# FUNC: laws
# DESC: Generate independent observation sequences, held-out law compositions and changed inputs.
# ------------------=
def laws(r):
    families = [
      ('loom','shuttles','turns','stitches',lambda x,y:x*y),
      ('kiln','cores','cycles','bricks',lambda x,y:x*x+y),
      ('orchard','trees','baskets','loads',lambda x,y:x*y+y),
      ('dock','carts','berths','departures',min),
      ('reservoir','pumps','hours','litres',lambda x,y:x*y+x),
      ('laser','rays','panels','spots',lambda x,y:x*x+y*y),
      ('hopper','slots','gates','packs',lambda x,y:abs(x-y)),
      ('press','arms','passes','sheets',lambda x,y:(x+y)*2)]
    for i,(name,a,b,c,f) in enumerate(families):
        keys = [0,1]*4
        r.shuffle(keys)
        for j,key in enumerate(keys):
            pairs = r.sample([(x,y) for x in range(1,10) for y in range(1,10) if x!=y],7)
            if all(x>y for x,y in pairs[:6]) or all(x<y for x,y in pairs[:6]):
                pairs[0] = pairs[0][::-1]
            x,y = pairs[-1]
            facts = [f'{u} {a} and {v} {b} produced {f(u,v)} {c}.' for u,v in pairs[:-1]]
            text = f'At the {name}, '+' '.join(facts)+f' What if we instead used {x} {a} and {y} {b}?'
            gold = f(x,y)
            foil = gold+r.choice([1,2,3])*(1 if j%2 or gold<4 else -1)
            tests = [[u,v,f(u,v)] for u,v in [(10,3),(3,12),(13,13),(17,9)]]
            yield item('prediction',name,text,gold,foil,key,rows=[[u,v,f(u,v)] for u,v in pairs[:-1]],
                       probe=[x,y],tests=tests,variables=[a,b,c])


# ------------------------=
# FUNC: clean
# DESC: Construct a disjoint-vocabulary-within-group stress control from all original synonym pairs.
# ------------------=
def clean():
    require(digest(ARCHIVE)==SOURCE_SHA)
    with ZipFile(ARCHIVE) as z:
        pairs = [s.split()[:2] for s in z.read('data/SimVerb-3000-test.txt').decode().splitlines() if s.split()[-1]=='SYNONYMS']
    groups = [[] for _ in range(17)]
    for a,b in pairs:
        idx = min((i for i,g in enumerate(groups) if len(g)<16 and not {a,b}&{x for pair in g for x in pair}),key=lambda i:len(groups[i]))
        groups[idx].append([a,b])
    require(sum(map(len,groups))==258 and all(len(g)*2==len({x for pair in g for x in pair}) for g in groups))
    return groups


if __name__=='__main__':
    out = output()
    old,now = folder(47217),folder(48407)
    for file in ('CAG','full-novel','symbolic-novel','full-selected','lex-full'):
        a,b = [read(d/(file+'.json')) for d in (old,now)]
        if file=='lex-full':
            require(all(a[k][m]==b[k][m] for k in a for m in ('hits','empty','other')))
        else:
            require(a['margins']==b['margins'] and a['hits']==b['hits'])
    r = random.Random(SEED)
    rows = [*relations(r),*invalid(r),*laws(r)]
    require(len(set(d['prompt'] for d in rows))==len(rows)==208)
    require(all(sum(d['label'] for d in rows if d['family']==f)==4 for f in set(d['family'] for d in rows)))
    lexical = clean()
    save(out,'items',rows)
    save(out,'clean',lexical)
    save(out,'lock',dict(seed=SEED,protocol=digest(ROOT/'bench/qa17_lock.py'),
         items=seal(rows),clean=seal(lexical),baseline=digest(now/'summary.json'),pins=identities()))
    print(out.name,digest(out/'lock.json'),Counter(row['group'] for row in rows))

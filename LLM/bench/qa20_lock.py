"""R0020 prospective family blocks and pre-fit baseline audit. Excluded from fitting and inference."""
import random,cProfile,pstats,io
from qa19_eval import *
from qa14_battery import questions

# Each row gives a story, independent canonical edges in source-target order and query predicate.
FORMS=[
 ('sequence','At dawn, {b} occurred after {a}. {c} came later than {b}.','ab bc','before','preceded'),
 ('sequence','{c} was immediately preceded by {b}. {a} took place before {b}.','bc ab','before','came ahead of'),
 ('sequence','{a} finished well before {c}. {b} was green.','ac','before','finished earlier than'),
 ('sequence','{a} began shortly before {b}. {c} started just after {b}.','ab bc','before','started before'),
 ('load','{c} weighs considerably less than {a}.','ac','heavier','is more massive than'),
 ('load','{b} is less heavy than {a}. {b} exceeds {c} in mass.','ab bc','heavier','outweighs'),
 ('load','{a} outweighs {b}. {c} is much lighter than {b}.','ab bc','heavier','has greater mass than'),
 ('load','{c} is outweighed by {b}. {a} has greater mass than {b}.','bc ab','heavier','weighs more than'),
 ('motion','{c} travels less rapidly than {a}.','ac','faster','is quicker than'),
 ('motion','{a} moves faster than {b}. {c} lags behind {b} in speed.','ab bc','faster','travels faster than'),
 ('motion','{c} is considerably slower than {b}. {b} is slightly slower than {a}.','bc ab','faster','moves more swiftly than'),
 ('motion','{b} is slower than {a}. {a} and {b} are faster than {c}.','ab ac bc','faster','outpaces'),
 ('location','{c} hangs below {b}. {a} stands above {b}.','bc ab','above','is higher up than'),
 ('location','{b} is directly underneath {a}. {c} is far below {b}.','ab bc','above','is above'),
 ('location','{c} is east of {b}. {a} lies farther west than {b}.','bc ab','left','is west of'),
 ('location','{c} surrounds {b}. {b} contains both {a} and {d}.','bc ab db','inside','is within'),
 ('energy','{c} receives its power from {a}.','ac','feeds','supplies energy to'),
 ('energy','{b} is supplied by {a}. {c} obtains energy from {b}.','ab bc','feeds','powers'),
 ('cause','{c} was initially activated by {a}.','ac','causes','triggered'),
 ('cause','{a} brought about {c}. {b} was already idle.','ac','causes','caused'),
 ('reference','{a} is a librarian. {b} is a suitcase.|She opened {c}.','ac','opened','opened'),
 ('reference','{b} is a sculptor. {a} is a motor.|It supplied electricity to {c}.','ac','feeds','powered'),
 ('reference','{a} is a nurse. {b} is a lantern.|The nurse owns {c}.','ac','owns','possesses'),
 ('reference','{b} is a barrel. {a} is a merchant.|He has possession of {c}.','ac','owns','owns'),
 ('reference','{a} is a bench. {b} is a pianist.|It supports {c}.','ac','supports','carries'),
 ('reference','{a} is a pilot. {d} is a crate.|{c} is owned by the pilot.','ac','owns','owns'),
 ('reference','{a} is a wagon. {b} is a writer.|The wagon carries {c}.','ac','supports','supports'),
 ('reference','{a} is a chef. {b} is a button.|He owns {c}. {d} is blue.','ac','owns','owns'),
 ('invalid','{a} is observed near {c}.','ac','association','caused'),
 ('invalid','{c} rose alongside {a}.','ca','association','triggered'),
 ('invalid','{a} is above {c}. {b} is faster than {d}.','ac','above','is quicker than'),
 ('invalid','{c} is lighter than {a}. {d} is blue.','ac','heavier','is above')]

# ------------------------=
# FUNC: generate
# DESC: Freeze a balanced choice position with independently annotated support and intact discourse.
# ------------------=
def generate():
    rng=random.Random(6323181)
    out=[]
    for i,(g,body,edges,k,verb) in enumerate(FORMS):
        used=set()
        for j in range(8):
            while True:
                names=dict(zip('abcd',rng.sample('Rhea Nolin Pavo Arlo Odyn Nyra Miro Ansel Bex Cleo Juno Ivar Rumi Peri'.split(),4)))
                if (names['a'],names['c']) not in used:
                    used.add((names['a'],names['c']))
                    break
            a,c=names['a'],names['c']
            forward=j%4 in (0,3)
            x,y=(a,c) if forward else (c,a)
            query=k if g!='invalid' else ('causes','causes','faster','above')[i-28]
            turns=body.format(**names).split('|')
            turns[-1]+=f' Is it established that {x} {verb} {y}?'
            options=['Yes','No'][::1 if j%2 else -1]
            out.append(dict(family=i,group=g,turns=turns,prompt=' '.join(turns)+
                f' A) {options[0]} B) {options[1]} Answer A or B.',label=int((options[0]=='Yes')==(forward and g!='invalid')),
                query=[x,query,y],edges=[[names[s],k,names[t]] for s,t in edges.split()]))
    require(len(set(x['prompt'] for x in out))==256 and sum(r['label'] for r in out)==128)
    return out

# ------------------------=
# FUNC: freeze
# DESC: Reproduce the old metrics and profile parser overhead on a systematic sample.
# ------------------=
def freeze(out,reg,lang,oracle,hermes):
    pins=identities()
    require(pins==read(folder(55768)/'lock.json')['pins'])
    for n,f,old in [(reg,'CAG',57060),(reg,'additional',57060),(lang,'integrated',56358),
                    (lang,'full',56358),(lang,'vocab',56358),(oracle,'intended',57451),(hermes,'Hermes',56329)]:
        a,b=[read(folder(p)/(f+'.json')) for p in (n,old)]
        require(all(a[k]==b[k] for k in b if k not in ('cpu','elapsed','rss')))
    for label in ('history','supplement'):
        require(all({k:v for k,v in a.items() if k!='ns'}=={k:v for k,v in b.items() if k!='ns'}
                 for a,b in zip(*(read(folder(i)/(label+'-traces.json')) for i in (reg,57060)),strict=True)))
    items=generate()
    save(out,'items',items)
    save(out,'lock',dict(pins=pins,items=seal(items),baseline=[reg,lang,oracle,hermes],seed=6323181,
         arms=['ALI','vocab','NSG','dictionary','random','confidence','rules','no_memory','no_bridge','ACA'],
         primary=['ALI','vocab','NSG','dictionary','random','confidence','rules'],blocks=32,alpha=.05))
    print(digest(out/'lock.json'))
    rows,human,*_=questions(out)
    prompts=list(dict.fromkeys(human+[q for _,q,_ in rows]))
    base=instance()
    try:
        with tempfile.TemporaryDirectory(dir=out) as root:
            db=Store(root,'ard',secrets.token_bytes(32),RIGHTS)
            profile(db)
            course(db)
            pair=models()
            parent=previous(base)
            r=Runtime(parent,pair,db)
            v=Runtime(parent,pair,db,binding=False)
            r.inspect('Warm up.')
            prof=cProfile.Profile()
            prof.enable()
            for q in prompts[::8]:
                r.decide(q)
            prof.disable()
            buf=io.StringIO()
            pstats.Stats(prof,stream=buf).strip_dirs().sort_stats('cumulative').print_stats(50)
            save(out,'profile',dict(table=buf.getvalue()))
            counts=Counter()
            for row in panel19()['rows']:
                a,b=[m.decide(row['prompt']) for m in (r,v)]
                if a[2]['candidate']!=b[2]['candidate']:
                    counts[(a[1].state,b[1].state).__repr__()]+=1
            save(out,'disagreement',dict(counts))
            print(counts)
            db.close()
    finally:
        base.close()

if __name__=='__main__':
    freeze(output(),*map(int,sys.argv[1:]))

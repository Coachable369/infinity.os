"""Prospective evaluator, independent of all NSG training and runtime modules."""
import random
from qa14_base import identities,require,read,output,save,digest,ROOT
from qa16_eval import folder,seal

SEED = 1738108
NAMES = 'Yarrow Onyx Fenn Zora Oswin Voss Indigo Nessa Cairo Juniper Orla Wren Kestrel Idris Lyra Esme'.split()

# ------------------------=
# FUNC: panel
# DESC: Generate counterbalanced role, entailment, scope and reference tasks in sealed family blocks.
# ------------------=
def panel():
    rng=random.Random(SEED)
    families = [
      ('prose','{a} finished and was closely followed by {b}.','before'),
      ('prose','{b} was eventually preceded by {a}.','before'),
      ('prose','The very first runner was {a}. The next was {b}.','before'),
      ('prose','{b} drew its power directly from {a}.','feeds'),
      ('prose','{b} was supplied power exclusively by {a}.','feeds'),
      ('prose','{a} is situated a little west of {b}.','left'),
      ('prose','{b} is much farther east than {a}.','left'),
      ('prose','{a} rested just underneath {b}.','below'),
      ('complex','Though {d} was green, {a} was already inside {b}.','inside'),
      ('complex','{a}, which is blue, sits higher than {b}.','above'),
      ('complex','{b}, surrounded by {c}, contained {a}.','inside'),
      ('complex','{a} preceded {b}, although {b} came before {c}.','before'),
      ('complex','{a} was logged by {d} before {b} was logged by {d}.','before'),
      ('complex','{a} and {c} were both heavier than {b}.','heavier'),
      ('complex','{a} was powered by {c} and then supplied {b}.','feeds'),
      ('complex','When {d} sounded, {a} set off {b}.','causes'),
      ('compose','{a} was far heavier than {b}. {c} weighed less than {b}.','heavier'),
      ('compose','{b} holds {a}. {c} contains {b}.','inside'),
      ('compose','{b} followed {a}. {b} arrived shortly before {c}.','before'),
      ('compose','{b} was east of {a}. West of {c} stood {b}.','left'),
      ('compose','{a} had already finished when {b} started. {b} beat {c}.','before'),
      ('compose','{a} supplies {b} and {b} is upstream of {c}.','feeds'),
      ('compose','{b} is below {a}, but {c} is even lower than {b}.','above'),
      ('compose','{a} was nested inside {b}, which in turn was inside {c}.','inside'),
      ('reference','{a} is an engineer. {d} is a valve. She started {b}.','causes'),
      ('reference','{a} is a vessel. {d} is a ranger. It surrounds {b}.','contains'),
      ('reference','{d} is a sensor. {a} is a visitor. He reached camp before {b}.','before'),
      ('reference','{a} is a cart. {d} is a nurse. It is lighter than {b}.','lighter'),
      ('context','{a} is a pilot. {d} is a machine.|The pilot finished ahead of {b}.','before'),
      ('context','{a} is a vessel. {d} is a guard.|The vessel was enclosed in {b}.','inside'),
      ('context','{a} is a clerk. {d} is a lamp.|She was just west of {b}.','left'),
      ('context','{d} is a teacher. {a} is a gate.|It was opened by {b}.','opened'),
      ('sense','{a} powered {b}.','feeds'),
      ('sense','{a} was ahead of {b} in time.','before'),
      ('sense','{b} was running on power from {a}.','feeds'),
      ('sense','{a} exceeded {b} in weight.','heavier'),
      ('invalid','{a} might have triggered {b}.','causes'),
      ('invalid','{a} and {b} varied together.','causes'),
      ('invalid','{a} is a singer. {d} is a writer. She triggered {b}.','causes'),
      ('invalid','{a} is heavier than {d}. {b} is heavier than {d}.','heavier')]
    direct={'contains':'inside','below':'above','lighter':'heavier','opened':'opened'}
    for family,(g,template,k) in enumerate(families):
        for j in range(8):
            a,b,c,d=rng.sample(NAMES,4)
            turns=template.format(a=a,b=b,c=c,d=d).split('|')
            target=c if g=='compose' else b
            src,obj=(target,a) if k in direct else (a,target)
            rel=direct.get(k,k)
            intended=(src.lower(),rel,obj.lower())
            edges=[intended]
            if g=='compose':
                edges=[(a.lower(),rel,b.lower()),(b.lower(),rel,c.lower())]
            if g=='complex' and family in (10,11,13,14):
                edges.append([(b.lower(),'inside',c.lower()),(b.lower(),'before',c.lower()),
                              (c.lower(),'heavier',b.lower()),(c.lower(),'feeds',a.lower())][(10,11,13,14).index(family)])
            y=j%4 in (0,3)
            if g=='invalid':
                y=False
                edges=[] if family!=39 else [(a.lower(),rel,d.lower()),(b.lower(),rel,d.lower())]
            p,q=(src,obj) if y or g=='invalid' else (obj,src)
            predicate=dict(feeds='upstream of',causes='a cause of',before='earlier than',left='west of',
                           inside='inside',heavier='heavier than',above='above',opened='the opener of')[rel]
            question=f'Is there evidence that {p} is {predicate} {q}?'
            if g=='context':
                turns.append(question)
            else:
                turns[-1]+=' '+question
            opts=['Yes','No'] if (j//2)%2==0 else ['No','Yes']
            # Semantic support is open world. No means the proposition is not entailed.
            yield dict(family=family,group=g,turns=turns,query=[p.lower(),rel,q.lower()],edges=edges,
                       entities=sorted(t.lower() for t in (a,b,c,d) if t in ' '.join(turns).split() or
                                       t in ' '.join(turns).replace(',',' ').replace('.',' ').replace('?',' ').split()),
                       ref=a.lower() if g in ('reference','context') else None,entailed=y,
                       prompt=' '.join(turns)+f' A) {opts[0]} B) {opts[1]} Answer A or B.',
                       label=int(opts[0]==('Yes' if y else 'No')))

# ------------------------=
# FUNC: freeze
# DESC: Validate reruns and bind all stimuli, including the post-fit diagnostic exclusion list.
# ------------------=
def freeze(out):
    pins=identities()
    require(pins==read(folder(48545)/'lock.json')['pins'])
    for a,b,key in [(52681,51338,'arms'),(52701,51367,'CAG'),(52884,51227,'answers'),(52672,51673,'ard')]:
        x,y=[read(folder(s)/(key+'.json')) for s in (a,b)]
        if key=='arms':
            require(all(x[k]['values']==y[k]['values'] for k in x))
        elif key=='answers':
            require(x==y)
        else:
            require(x['margins']==y['margins'] and x['hits']==y['hits'])
    rows=list(panel())
    require(len(rows)==len(set(r['prompt'] for r in rows))==320)
    require(all(sum(r['label'] for r in rows[i:i+8])==4 for i in range(0,len(rows),8)))
    require(all(q not in r['prompt'] for _,_,q in read(folder(51227)/'pilot.json')['trials'] for r in rows))
    save(out,'items',rows)
    files={name:digest(folder(i)/(name+'.json')) for name,i in
           [('summary',52681),('CAG',52701),('timing',52701),('answers',52884),('extra_controls',52672),
            ('lex-full',52672),('verified',50500),('compare',52197),('functional',49302),('security',49330)]}
    save(out,'lock',dict(items=seal(rows),protocol=digest(ROOT/'bench/qa18_lock.py'),seed=SEED,
         files=files,pins=pins,primary=['prose+complex+reference+context+sense','compose'],
         contrasts=['literal','overlap','grammar','M3','native','Hermes','no_memory','no_experience','no_bridge','alone','oracle']))
    print(digest(out/'lock.json'))

if __name__=='__main__':
    freeze(output())

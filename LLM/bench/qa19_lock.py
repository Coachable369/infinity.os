"""Prospective R0019 confirmation material. Runtime and training never import the evaluator."""
from archive_paths import run_file
import random
from qa18_base import *

# ------------------------=
# FUNC: panels
# DESC: Hold out complete constructions, entities, discourse combinations and nonce-word families.
# ------------------=
def panels():
    rng=random.Random(189707)
    names='Vela Ursa Kepler Deneb Solis Gema Navi Tolra Kian Zev Cora Dax Orin Mira Thia Yara'.split()
    forms=[
      ('time','After the repairs, {a} came before {b}. {b} preceded {c}.','{a} arrived earlier than {c}'),
      ('time','{c} followed {a} despite the delay.','{a} was before {c}'),
      ('space','{a} stays over {b}. {c} rests below {b}.','{a} is higher than {c}'),
      ('space','Inside {b} was {a}. {c} enclosed {b}.','{a} is inside {c}'),
      ('space','{c} lies to the east of {b}. {a} lies west of {b}.','{a} is left of {c}'),
      ('mass','{b} weighed more than {c}. {b} was lighter than {a}.','{a} is heavier than {c}'),
      ('mass','Despite appearances, {c} has less mass than {a}.','{a} outweighs {c}'),
      ('pace','{c} is slower than {b}, which is slower than {a}.','{a} is faster than {c}'),
      ('pace','{a} moves more quickly than {b}. {c} is slower than {b}.','{a} is faster than {c}'),
      ('pace','{c} was overtaken by {a}.','{a} overtook {c}'),
      ('flow','{c} draws electricity from {a} through a cable.','{a} powers {c}'),
      ('flow','Only {a} supplied energy to {b}. {b} powered {c}.','{a} feeds {c}'),
      ('cause','After maintenance, {c} was triggered by {a}.','{a} caused {c}'),
      ('cause','{a} set off {c} while {b} was idle.','{a} activated {c}'),
      ('clause','{a}, which sits inside {b}, is above {c}.','{a} is higher than {c}'),
      ('clause','{c} and {b} are both under {a}.','{a} is above {c}'),
      ('clause','{a} was above {b} and subsequently moved above {c}.','{a} is above {c}'),
      ('clause','Although {b} is orange, {c} belongs to {a}.','{a} owns {c}'),
      ('reference','{a} is a dentist. {b} is a kettle.|He unlocked {c}.','{a} opened {c}'),
      ('reference','{b} is a journalist. {a} is a turbine.|It powers {c}.','{a} feeds {c}'),
      ('reference','{a} is a violinist. {b} is a container.|The violinist opened {c}.','{a} unlocked {c}'),
      ('correction','{c} is over {a}.|Correction: {a} is over {c}.','{a} is above {c}'),
      ('topic','{a} was left of {c}.|{b} was green.|Returning to the layout, {a} is west of {c}.','{a} is left of {c}'),
      ('conditional','{b} is ready. If {b} is ready, {a} triggers {c}.','{a} causes {c}')]
    rows=[]
    for i,(g,body,claim) in enumerate(forms):
        for j in range(8):
            a,b,c=rng.sample(names,3)
            turns=body.format(a=a,b=b,c=c).split('|')
            yes=j%4 in (1,2)
            q=claim.format(a=a if yes else c,b=b,c=c if yes else a)
            turns[-1]+=f' Is there evidence that {q}?'
            options=['Yes','No'][::1 if j%2 else -1]
            rows.append(dict(group=g,family=i,turns=turns,prompt=' '.join(turns)+
                  f' A) {options[0]} B) {options[1]} Answer A or B.',label=int(options[0]==('Yes' if yes else 'No'))))
    clarify=[]
    for i in range(48):
        a,b,c=rng.sample(names,3)
        for ambiguous in (True,False):
            body=[f'{a} is a writer. {b} is a {"pianist" if ambiguous else "lamp"}. She opened {c}.',
                  f'{a} {"may have" if ambiguous else "has"} triggered {c}.',
                  f'{a} is above {b}. {b} is {"above" if ambiguous else "below"} {a}.',
                  f'{a} {"norvakes" if ambiguous else "feeds"} {c}.'][i%4]
            claim=[f'{a} opened {c}',f'{a} caused {c}',f'{a} is above {b}',f'{a} feeds {c}'][i%4]
            clarify.append([body+' Is it established that '+claim+'?',ambiguous])
    lex=[]
    for i in range(128):
        a,b,c=rng.sample(names,3)
        word=''.join(rng.choice('zvxkjqyrstp')+rng.choice('aeiou') for _ in range(4))+'n'
        k=i%4
        concept=['above','before','inside','heavier'][k]
        ask=['above','before','inside','heavier than'][k]
        lex.append([word,concept,f'{a} {word}s {b}. {b} is {ask} {c}. Is {a} {ask} {c}?'])
    require(len(set(x['prompt'] for x in rows))==len(rows)==192 and len({x[0] for x in lex})==128)
    return dict(rows=rows,clarify=clarify,lex=lex)

# ------------------------=
# FUNC: freeze
# DESC: Recheck M4 answers, confidence, architecture and asset identities before ALI training.
# ------------------=
def freeze(out,primary,history,shadow):
    pins=identities()
    require(pins==read(folder(52918)/'lock.json')['pins'])
    for arm in ('full','grammar','alone','batch','no_memory','no_experience','no_bridge','oracle'):
        require(read(folder(primary)/(arm+'.json'))['values']==read(folder(53523)/(arm+'.json'))['values'])
    for k in ('CAG','additional','integrated','usage','coverage'):
        a,b=[read(folder(n)/(k+'.json')) for n in (history,54239)]
        require(all(a[x]==b[x] for x in a if x not in ('elapsed','cpu','rss')))
    for n in ('history','supplement'):
        require(read(folder(shadow)/'attribution.json')['shadow'][n]['outcomes']==read(folder(55136)/'attribution.json')['shadow'][n]['outcomes'])
    _,m=paths(read()['versions']['0.11.0'])
    cfg=inspect_model((run_file(m)).read_bytes(),[q for _,q,_ in hard()])
    require(cfg==read(folder(52930)/'architecture.json')['hard'])
    tests=panels()
    save(out,'panel',tests)
    save(out,'lock',dict(panel=seal(tests),pins=pins,prior=seal(locked()),baseline=[primary,history,shadow],
           families=24,seed=189707,contrasts=['grammar','overlap','M4','vocab','binding','no_context','no_experience','native','Hermes','oracle'],seeds=[723,791,913]))
    print(digest(out/'lock.json'))

if __name__=='__main__':
    freeze(output(),*map(int,sys.argv[1:]))

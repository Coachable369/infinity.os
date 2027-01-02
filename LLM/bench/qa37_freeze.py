"""New public binary comparisons. Reader receives only shuffled prompts."""
import random, re, unicodedata
from qa35_eval import audit26,save,require,read,folder,digest,output,ROOT
from qa35_external import PINS

# ------------------------=
# FUNC: clean
# DESC: Normalize only typography and white space common to every renderer.
# ------------------=
def clean(text):
    ascii_map=str.maketrans("“”‘’–—−", "\"\"''---")
    return ' '.join(unicodedata.normalize('NFKC',text).translate(ascii_map).split())

# ------------------------=
# FUNC: source
# DESC: Normalize explicit option lists and resolve references before uniform foil sampling.
# ------------------=
def source(file):
    data=read(file)['examples']
    pool=sorted({clean(r['target']) for r in data})
    for row in data:
        q,_,choices=row['input'].partition('Options:')
        gold=clean(row['target'])
        if re.fullmatch(r'\([A-Z]\)',gold):
            pairs=re.findall(r'(?m)^\s*(\([A-Z]\))\s+([^\n]+)',choices)
            options={k:clean(v) for k,v in pairs}
            if len(pairs)!=len(options) or gold not in options: continue
            y=options[gold]
            if list(options.values()).count(y)!=1: continue
            others=[v for v in options.values() if v!=y]
        else:
            y=gold
            others=[v for v in pool if v!=y]
        yield clean(q),y,others

FAMILIES = 'causal_judgement disambiguation_qa logical_deduction_five_objects date_understanding tracking_shuffled_objects_five_objects temporal_sequences reasoning_about_colored_objects sports_understanding web_of_lies formal_fallacies penguins_in_a_table snarks'.split()


# ------------------------=
# FUNC: freeze
# DESC: Redraw the preregistered paired form, keeping all assessment labels separate.
# ------------------=
def freeze(out):
    guard=audit26()
    require(guard==read(folder(96131)/'freeze.json')['before'])
    rng=random.Random(370107)
    seen={q.split(' A) ')[0] for j in [94215,94605] for q,_ in read(folder(j)/'inputs.json')}
    rows=[]
    files={}
    for study,base,names in [('new','r37',FAMILIES),('replication','r35',list(PINS))]:
        for name in names:
            path=ROOT.parent/'build/ariaes'/base/(name+'.json')
            files[name]=digest(path)
            require(name not in PINS or PINS[name]==files[name])
            cases=list(source(path))
            rng.shuffle(cases)
            i=0
            for q,y,others in cases:
                if not q or not y or not others: continue
                foil=rng.choice(others)
                identity=(q,*sorted([y,foil])) if name=="snarks" else q
                if identity in seen: continue
                if not foil or foil.lower()==y.lower(): continue
                if any(re.search(r'\s[AB]\)\s',s) or not s.isascii() or not s.isprintable() for s in (q,y,foil)): continue
                if len(q)+len(y)+len(foil)+25>1500: continue
                for side,(a,b) in enumerate(((y,foil),(foil,y))):
                    rows.append(([f'{q} A) {a} B) {b} Answer A or B.',0],[study,name,i,side]))
                i+=1
                seen.add(identity)
                if i==20: break
            require(i==20)
    rng.shuffle(rows)
    require(len(rows)==len({a for (a,_),_ in rows})==640)
    save(out,'inputs',[x for x,y in rows])
    save(out,'keys',[y for x,y in rows])
    save(out,'lock',dict(sources=files,seed=370107,inputs=digest(out/'inputs.json'),keys=digest(out/'keys.json'),guard=guard))
    require(digest(out/'lock.json')=='848dd1ac4d7447d70dbb7917f23cce3e111eee5b24184dead0830516305d2aae')


if __name__=='__main__':
    freeze(output())

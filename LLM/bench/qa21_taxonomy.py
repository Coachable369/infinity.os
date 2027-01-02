"""Private failure ledger. Post-score only, isolated from every Ariaes execution path."""
from archive_paths import run_file
from collections import Counter
from qa21_freeze import folder,read,save,output,require,seal,identities,digest,ROOT
from qa21_text import frozen_rows,LOCK
from qa21_tasks import LEVELS,stage,recode,check
from qa21_control import panel,flip
from qa14_statistics import delta,holm,wilson
from versions import paths

# ------------------------=
# FUNC: records
# DESC: Read sealed research measurements without touching a model or training database.
# ------------------=
def records(run,key):
    return read(folder(run)/(key+'.json'))

# ------------------------=
# FUNC: classify
# DESC: Attribute observed barriers separately from signals and unidentifiable latent mechanisms.
# ------------------=
def classify(x,f):
    declined=x['status']==1
    sticky=x['margin']*x['swapped']>0
    graph=any(c['query'] for c in f['branches']) or f['ard']['query']
    vote=any(c['vote'] for c in f['branches']) or f['ard']['vote']
    return dict(
        vocabulary='multiple unknowns and native rejection' if declined else 'covered',
        semantics='no usable interpretation under forced review' if not vote else 'candidate available',
        binding='unbound query' if not graph else 'query bound',
        causal_assumption='no causal identification task',
        domain_knowledge='confounded with task translation',
        context='no length failure, discourse comprehension unresolved',
        hypothesis='no semantic vote' if not vote else 'vote produced',
        specialist_selection='no supplemental activation' if not f['applied'] else 'selection quality unresolved',
        pathway='failed fallback' if x['called'] else 'ACA choice contract bypass',
        downstream='unreached native classification' if declined else
                   ('position sensitive' if sticky else 'wrong in both orders'),
        confidence='no calibrated choice probability',
        abstention='unsupported input scored as miss' if declined else 'incorrect explicit choice',
        runtime='ACA attempted without rescue' if x['called'] else 'ACA skipped by format',
        scoring='verified key, zero masks native error' if declined else 'verified key and sign')

# ------------------------=
# FUNC: stats
# DESC: Measure individual gains and losses without conditioning the denominator on coverage.
# ------------------=
def stats(z,orig,prev):
    return dict(right=sum(x['correct'] for x in z),answered=sum(bool(x['margin']) for x in z),
        flipped=sum(x['reversed_correct'] for x in z),both=sum(x['stable'] for x in z),
        sticky=sum(x['margin']*x['reverse']>0 for x in z),
        rescued=sum(x['correct'] and not y['correct'] for x,y in zip(z,orig)),
        lost=sum(y['correct'] and not x['correct'] for x,y in zip(z,orig)),
        robust_rescue=sum(x['stable'] and not y['correct'] for x,y in zip(z,orig)),
        robust_gain=sum(x['stable'] and not y['stable'] for x,y in zip(z,prev)),
        robust_loss=sum(y['stable'] and not x['stable'] for x,y in zip(z,prev)))

# ------------------------=
# FUNC: assemble
# DESC: Join every paired treatment by frozen item identity, then validate scores and protected inputs.
# ------------------=
def assemble(out):
    rows=frozen_rows()
    native=records(62622,'native')['records']
    forced=records(62795,'forced')
    components=records(62981,'interventions')
    direct=records(62981,'open')
    ladders={name:{k:records(run,k) for k in LEVELS} for name,run in [('add',62795),('known',62849)]}
    d=records(62795,'design')
    require(d['code']==digest(ROOT/'bench/qa21_tasks.py') and d['lock']==LOCK)
    for j,k in enumerate(LEVELS):
        require(d['panels'][k]==seal([stage(q,j) for _,q,_ in rows]))
    control=records(62849,'design')
    qs=[[panel(q,j) for _,q,_ in rows] for j in range(6)]
    require(control['hash']==seal([q for group in qs for q in group+list(map(flip,group))]))
    require(control['source']==digest(ROOT/'bench/qa21_control.py'))
    orig=ladders['add']['original']
    for block in [native,forced,components['original'],components['counterfactual']]:
        require([x['id'] for x in block]==list(range(144)))
    failed=[]
    for i,(g,q,y) in enumerate(rows):
        x=native[i]
        require(x['question']==q and x['group']==g and x['correct']==orig[i]['correct'])
        require(x['margin']==orig[i]['margin'] and x['swapped']==orig[i]['reverse'])
        require((x['status']==1)==(len(set(x['unknown']))>1))
        require(components['original'][i]['expect']==check(q))
        for blocks in ladders.values():
            for z in blocks.values():
                a=z[i]
                require(len(z)==144 and a['id']==i and a['correct']==(a['margin']*(2*y-1)>0))
                require(a['reversed_correct']==(a['reverse']*(2*y-1)<0))
                require(a['stable']==(a['correct'] and a['reversed_correct']))
        if x['correct']:
            continue
        f=forced[i]
        labels=classify(x,f)
        require(len(labels)==14)
        failed.append(dict(item=i+1,baseline=x,key=y,classification=labels,forced=f,
            interventions={k:{j:r[i] for j,r in arms.items()} for k,arms in ladders.items()},
            assisted=components['original'][i],altered=components['counterfactual'][i]))
    require(len(failed)==133 and len(direct)==144)
    counts={k:dict(Counter(a['classification'][k] for a in failed)) for k in failed[0]['classification']}
    by_arm={}
    paired={}
    for arm,t in ladders.items():
        prev=orig
        for k,z in t.items():
            by_arm[arm+'/'+k]=stats(z,orig,prev)
            prev=z
    for name,base,after in [('recode',orig,ladders['known']['original']),
                            ('all',orig,ladders['known']['strategy']),
                            ('hints',ladders['known']['original'],ladders['known']['strategy'])]:
        for field in ('correct','stable'):
            paired[name+'/'+field]=delta([int(x[field]) for x in after],[int(x[field]) for x in base],24)
    groups={}
    for i in range(0,144,24):
        g=rows[i][0]
        require(all(y[0]==g for y in rows[i:i+24]) and g not in groups)
        groups[g]={name:stats(z[i:i+24],orig[i:i+24],orig[i:i+24]) for name,z in
            [('raw',orig),('recoded',ladders['known']['original']),('all',ladders['known']['strategy'])]}
    branches=[c for x in forced for c in x['branches']]
    summary=dict(n=len(rows),miss=len(failed),ci=wilson(11,144),lock=LOCK,labels=counts,
        groups=groups,arms=by_arm,paired=holm(paired),open_status=Counter(x[0] for x in direct),
        branches=len(branches),edge_counts=Counter(len(c['edges']) for c in branches),
        queries=sum(bool(c['query']) for c in branches),votes=sum(bool(c['vote']) for c in branches),
        forced_answers=sum(bool(x['review']['final']) for x in forced),
        contracts=sum(x['acf'] for x in forced),ard_queries=sum(x['ard']['query'] for x in forced),
        unknown=sum(len(x['unknown']) for x in native),dictionary=sum(x['dictionary']['lexical'] for x in native),
        assisted=sum(x['correct'] for x in components['original']),
        counterfactual=sum(x['correct'] for x in components['counterfactual']))
    pairs={}
    for name,entry in read()['versions'].items():
        bank,model=paths(entry)
        pair=[digest(bank/'core.bin'),digest(run_file(model))]
        require(pair==[entry['bank'],entry['model']])
        pairs[name]=pair
    require(len(pairs)==11 and frozen_rows()==rows)
    protected=identities()
    require(len(protected)==48)
    save(out,'integrity',dict(pairs=pairs,protected=protected,inputs={
        f'{run}/{p.name}':digest(p) for run in (62622,62795,62849,62981) for p in folder(run).glob('*.json')}))
    save(out,'failures',failed)
    save(out,'summary',summary)
    with (out/'ledger.md').open('x') as report:
        print('# R0021 · All 133 misses\n\nOne-based item IDs. Each string follows original, vocabulary, roles, relations, knowledge, strategy. '
              '✓ both orders correct · + original only · − reversed only · × both wrong · Ø no choice in either order. '
              'Full 14-way classifications and margins are in failures.json.\n\n'
              '|Item|Family|Native|ACA|Forced queries|Additive|Known words|Assisted method|\n|---:|---|---|---|---:|---|---|---|',file=report)
        for a in failed:
            x=a['baseline']
            cells=[]
            for z in a['interventions'].values():
                cells.append(''.join('✓' if b['stable'] else '+' if b['correct'] else '−' if b['reversed_correct']
                    else 'Ø' if not (b['margin'] or b['reverse']) else '×' for b in z.values()))
            cols=[a['item'],x['group'][5:],a['classification']['downstream'],x['route'],
                  sum(bool(b['query']) for b in a['forced']['branches']),*cells,a['assisted']['host']]
            print('|'+'|'.join(map(str,cols))+'|',file=report)
    print({k:v for k,v in summary.items() if k not in ('groups','labels')},flush=True)
    print(counts)
    print({k:v['all']['robust_rescue'] for k,v in groups.items()})

if __name__=='__main__':
    assemble(output())

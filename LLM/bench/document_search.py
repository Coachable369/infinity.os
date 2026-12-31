"""Test an AI-discovered coverage factor and a local span extension on disjoint relevance groups."""
from transfer_search import CACHE,FILES,sources,ROOT,Index,defaultdict,csv,pq,hashlib,json,os
from retrieval import document_scores, tokens

POLICIES = [(0.,0.),(.25,0.),(.25,.25),(.25,.75),(0.,.75)]

# ------------------------=
# FUNC: measure
# DESC: Compare every policy without feeding relevance labels to the ranker.
# ------------------=
def measure(groups,index,queries,ids,policies):
    ranks = [[] for _ in policies]
    for key,targets in groups.items():
        q = queries[key]
        features = index.search(q)
        for records,(c,w) in zip(ranks,policies):
            values = document_scores(index,q,features,c,w) if c or w else [f[0] for f in features]
            order = sorted(range(len(ids)),key=lambda j:-values[j])[:10]
            records.append(next((n for n,i in enumerate(order,1) if ids[i] in targets),0))
    return [dict(weights=p,n=len(r),correct=r.count(1),mrr=sum(1/v for v in r if v)/len(r),ranks=r)
            for p,r in zip(policies,ranks)]

# ------------------------=
# FUNC: independent
# DESC: Hold out complete cited papers before scoring. Drop any crossing groups or previously seen targets.
# ------------------=
def independent():
    sources()
    rows = pq.read_table(CACHE/'corpus.parquet').to_pylist()
    queries = {r['_id']:r['text'] for r in pq.read_table(CACHE/'queries.parquet').to_pylist()}
    ids = [d['_id'] for d in rows]
    index = Index([(d['title']+' '+d['text'])[:4096] for d in rows])
    train = defaultdict(set)
    with (CACHE/'train.tsv').open() as f:
        for r in csv.DictReader(f,delimiter='\t'):
            if int(r['score'])>0:
                train[r['query-id']].add(r['corpus-id'])
    with (CACHE/'test.tsv').open() as f:
        seen = list(csv.DictReader(f,delimiter='\t'))
    used = {r['corpus-id'] for r in seen}
    known = {tuple(tokens(queries[r['query-id']])) for r in seen}
    dev,blind = {},{}
    for k,targets in train.items():
        signature = tuple(tokens(queries[k]))
        if used&targets or signature in known:
            continue
        known.add(signature)
        sides = {hashlib.sha256(t.encode()).digest()[0]%2 for t in targets}
        if len(sides)==1:
            (dev,blind)[sides.pop()][k] = targets
    if len(blind)<100 or set.union(*dev.values())&set.union(*blind.values()):
        raise ValueError('invalid independent holdout')
    stats = measure(dev,index,queries,ids,POLICIES)
    chosen = max((r for r in stats if r['mrr']>=stats[0]['mrr']),key=lambda r:(r['correct'],r['mrr']))
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    lock = dict(build=out.name,files=FILES,selection=chosen['weights'],dev=list(dev),blind=list(blind),validation=stats)
    (out/'lock.json').write_text(json.dumps(lock)+'\n')
    tests = measure(blind,index,queries,ids,[POLICIES[0],POLICIES[1],chosen['weights']])
    passed = all(tests[-1][m]>=tests[0][m] for m in ('correct','mrr'))
    lock.update(test=tests,allow=passed)
    (out/'documents.json').write_text(json.dumps(lock)+'\n')
    print(out,passed,[(r['weights'],r['n'],r['correct'],round(r['mrr'],5)) for r in stats+tests])

if __name__=='__main__':
    independent()

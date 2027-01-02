"""Independent long-document transfer, frozen before scoring. No training or query-specific policy tuning."""
import csv
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import sys
import urllib.request
import pyarrow.parquet as pq
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from retrieval import Index, ROOT, Worker, tokens, prompt, combine
from grounded import SELECTION, MODEL

CACHE = ROOT.parent/'build/ariaes/scifact'
HF = 'https://huggingface.co/datasets/BeIR/scifact'
FILES = {'train.tsv':'a53f2114831916c096b6c37d9e54da68cef4efdcdbd5ed46533601af972acf1d','corpus.parquet':'243324b35f03d82bd6d98a5f575966876e86cad7ce16e5333a35b1b793dc4f45',
         'queries.parquet':'1c37956c5dc8b810b60302323c24d1a9e79e26411ba8f5ad9d0888642e2a9034',
         'test.tsv':'0864bb985e0ca2367ba217977e72004d549054b2b06666ed9d4825ac7c21284c'}

# ------------------------=
# FUNC: sources
# DESC: Pin both the original retrieval corpus and relevance judgments without executing dataset code.
# ------------------=
def sources():
    CACHE.mkdir(exist_ok=True,parents=True)
    for name,digest in FILES.items():
        path = CACHE/name
        if not path.exists():
            key = path.stem
            url = (HF+'-qrels/resolve/2938d17dc3b09882fdb8c12bbbe2e2dc0e75a029/'+name if name.endswith('.tsv')
                   else HF+f'/resolve/b3b5335604bf5ee3c4447671af975ea25143d4f5/{key}/{key}-00000-of-00001.parquet')
            with urllib.request.urlopen(url,timeout=45) as stream:
                data = stream.read(16_000_000)
            if hashlib.sha256(data).hexdigest()!=digest:
                raise ValueError(name)
            path.write_bytes(data)
        if hashlib.sha256(path.read_bytes()).hexdigest()!=digest:
            raise ValueError(name)

# ------------------------=
# FUNC: run
# DESC: Compare fixed reranking against BM25 on its top ten, counting retrieval misses as failures.
# ------------------=
def run():
    sources()
    docs = pq.read_table(CACHE/'corpus.parquet').to_pylist()
    queries = {r['_id']:r['text'] for r in pq.read_table(CACHE/'queries.parquet').to_pylist()}
    ids = [d['_id'] for d in docs]
    index = Index([(d['title']+' '+d['text'])[:4096] for d in docs])
    gold = defaultdict(set)
    with (CACHE/'test.tsv').open() as f:
        for r in csv.DictReader(f,delimiter='\t'):
            if int(r['score'])>0:
                gold[r['query-id']].add(r['corpus-id'])
    if len(gold)!=300 or len(set(ids))!=5183 or not set.union(*gold.values())<=set(ids):
        raise ValueError('incomplete test set')
    worker = Worker(MODEL/'ariaes.bin',SELECTION['sha256'])
    ranks = {}
    try:
        for k,targets in gold.items():
            q = queries[k]
            f = index.search(q)
            top = sorted(range(len(ids)),key=lambda i:-f[i][0])[:10]
            lines = [prompt(tokens(q),index.rows[i],f[i],worker.ids,SELECTION['template']) for i in top]
            logits,_,_ = worker.score(lines)
            fused = combine([f[i] for i in top],logits,SELECTION['policy'])
            ordered = sorted(range(10),key=lambda i:-fused[i])
            ranks[k] = [next((n for n,i in enumerate(order,1) if ids[top[i]] in targets),0)
                        for order in (range(10),ordered)]
    finally:
        worker.close()
    stats = {}
    for name,values in zip(('bm25','fusion'),zip(*ranks.values())):
        stats[name] = dict(correct=values.count(1),mrr10=sum(1/v for v in values if v)/len(values))
    passed = all(stats['fusion'][m]>=stats['bm25'][m] for m in stats['bm25'])
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    report = dict(build=out.name,files=FILES,policy=SELECTION,documents=len(ids),n=len(gold),
                  metrics=stats,allow_long_document_rerank=passed,ranks=ranks)
    (out/'transfer.json').write_text(json.dumps(report,indent=2)+'\n')
    print(out,stats,passed)

if __name__=='__main__':
    run()

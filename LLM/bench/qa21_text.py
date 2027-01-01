"""Read-only text interventions on an unmodified M6 reader. No optimization or training."""
from qa21_freeze import *
from qa21_tasks import LEVELS,parse,check,stage,recode
from ard_reason import choose
from acf.tasks import parse_task
from unittest.mock import patch

LOCK='343e5cb402672fdb578015c982e39f5808ed2b25073b1d7d91ab30bf258a5d33'

# ------------------------=
# FUNC: frozen_rows
# DESC: Verify identities and independent solutions before admitting any result for analysis.
# ------------------=
def frozen_rows():
    require(digest(folder(62622)/'lock.json')==LOCK)
    pins=read(folder(62622)/'lock.json')
    rows=list(hard())
    require(pins['files']==snapshot() and pins['hard']==seal(rows) and digest(PROBE)==pins['probe'])
    for g,q,y in rows:
        require(parse(q)[0]==g.split('/')[1] and check(q)==check(flip(q)))
        for z,k in [(q,y),(flip(q),1-y)]:
            opts=separate(z)[1]
            require(opts.count(check(z))==1 and opts[1-k]==check(z))
            for j in range(6):
                require(stage(flip(z),j)==flip(stage(z,j)) and separate(stage(z,j))[1]==opts)
    return rows

# ------------------------=
# FUNC: run_text
# DESC: Score paired orientations, native status, forced review and per-level transitions.
# ------------------=
def run_text(out,base,r,rows):
    orig=read(folder(62622)/'native.json')['records']
    lines=[q for g,q,y in rows]
    treatments={k:[stage(q,j) for q in lines] for j,k in enumerate(LEVELS)}
    treatments['recode']=[recode(q) for q in lines]
    tests=[q for group in treatments.values() for q in group+list(map(flip,group))]
    require(max(len(q) for q in tests)<=512 and max(len(re.findall(r'[a-z]+|[^a-z?!.,\s]',q.lower())) for q in tests)<=109)
    save(out,'design',dict(lock=LOCK,panels={k:seal(q) for k,q in treatments.items()},
                      maxbytes=max(map(len,tests)),code=digest(ROOT/'bench/qa21_tasks.py')))
    ns=native(base,tests)
    start=metrics()
    values=r.batch(tests)
    end=metrics()
    traces=r.traces
    results=[]
    for j,key in enumerate(treatments):
        records=[]
        for i,(_,q,y) in enumerate(rows):
            a=j*288+i
            b=a+144
            t=traces[a]
            margin,rev=values[a],values[b]
            if j==0:
                require(margin==orig[i]['margin'] and rev==orig[i]['swapped'])
            records.append(dict(id=i,margin=margin,reverse=rev,correct=margin*(2*y-1)>0,
                   reversed_correct=rev*(2*y-1)<0,stable=margin*(2*y-1)>0 and rev*(2*y-1)<0,
                   native=ns[a],called=t['called'],reason=t['reason'],branch_count=len(t.get('branches',[])),
                   specialists=t['specialists'],missing=r.inspect(tests[a])['unknown']))
        save(out,key,records)
        results.append(records)
        print(key,'answered/right/robust',sum(bool(x['margin']) for x in records),sum(x['correct'] for x in records),
              sum(x['stable'] for x in records),'by group',[sum(x['correct'] for x in records[i:i+24]) for i in range(0,144,24)],
              'native',Counter(x['native'][0] for x in records),'unknown',sum(x['missing'] for x in records),flush=True)
    save(out,'cost',dict(cpu=end[1]-start[1],wall=end[0]-start[0],rss=end[2:]))
    forced=[]
    for i,q in enumerate(lines):
        try:
            parse_task(q)
            accepts=True
        except ValueError:
            accepts=False
        stem,opts=separate(q)
        with patch.object(base.native,'apply',wraps=base.native.apply) as calls:
            muted=r.decide(q)[2]
            br=r.pool.candidates(q,budget=5)
            s,v,vote=r.parent.examine(q)
        forced.append(dict(id=i,acf=accepts,review=muted,applied=[x.args[0] for x in calls.call_args_list],
                        ard=dict(vote=vote,query=bool(s.query),edges=len(s.edges),state=v.state),
                        branches=[dict(c.audit(),vote=choose(stem,opts,c.result) if c.viable else 0) for c in br]))
    save(out,'forced',forced)
    for i in range(0,144,24):
        z=forced[i:i+24]
        print(rows[i][0],sum(x['acf'] for x in z),sum(bool(x['applied']) for x in z),
              sum(len(x['branches']) for x in z),sum(any(c['vote'] for c in x['branches']) for x in z),
              Counter(x['review']['reason'] for x in z))
    require(frozen_rows()==rows)

if __name__=='__main__':
    out=output()
    rows=frozen_rows()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            run_text(out,base,reader(db,base),rows)
        finally:
            db.close()
            base.close()

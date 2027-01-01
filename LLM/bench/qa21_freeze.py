"""Pre-intervention freeze. Only the evaluation process sees answer keys."""
import sys,re,struct,subprocess,secrets,tempfile
from collections import Counter
from qa20_base import panel20,locked,panel19,profile,course,metrics
from qa20_regression import (folder,read,seal,identities,hard,ROOT,save,require,output,
    instance,Store,RIGHTS,Reader,load,Discovery,trained,bridge,models,Arbitration)
from qa14_base import digest
from aca_reader import FIT,PIN
from ard_reason import separate

PROBE=ROOT.parent/'build/qa21-probe'
FILES={58783:'CAG additional history-traces supplement-traces vocab timing performance integrated novel selected',
       58999:'ACA retained integrated metrics study',59171:'audit normalized',60000:'novel retained integrated',
       58297:'lock items',60171:'protected',45573:'lock',46105:'lock'}

# ------------------------=
# FUNC: snapshot
# DESC: Bind existing inputs, registered executables and all selected baseline measurements to immutable files.
# ------------------=
def snapshot():
    require(identities()==read(folder(60171)/'protected.json')['pins'] and digest(FIT)==PIN)
    return {f'{n}/{k}':digest(folder(n)/(k+'.json')) for n,keys in FILES.items() for k in keys.split()}

# ------------------------=
# FUNC: reader
# DESC: Match the full M6 historical reader and the same authenticated development profile.
# ------------------=
def reader(db,base):
    profile(db)
    course(db)
    parent=Reader(base,load(),structure='full',semantic=True,cpp=True,bridges=True)
    prev=Discovery(parent,trained(folder(48914)/'projection.bin'),db,composition=bridge(folder(48978)/'bridge.bin'))
    return Arbitration(prev,models(),db)

# ------------------------=
# FUNC: native
# DESC: Decode numeric native records without mapping a transport error to a prediction.
# ------------------=
def native(base,lines):
    require(all('\n' not in q for q in lines))
    raw=subprocess.check_output([PROBE,*base.reader.command[1:4]],input=('\n'.join(lines)+'\n').encode())
    require(len(raw)==5*len(lines))
    return list(struct.iter_unpack('<Bf',raw))

# ------------------------=
# FUNC: flip
# DESC: Swap answer order only, preserving exact punctuation and capitalization.
# ------------------=
def flip(q):
    stem,rest=q.split(' A) ')
    a,b=rest.removesuffix(' Answer A or B.').split(' B) ')
    return f'{stem} A) {b} B) {a} Answer A or B.'

# ------------------------=
# FUNC: run
# DESC: Assert archived replay equivalence before generating any diagnostic transformations.
# ------------------=
def run(out,baseline,db,base):
    before=snapshot()
    for k in ('CAG','additional','integrated','novel','selected','vocab'):
        x,y=[read(folder(i)/(k+'.json')) for i in (58783,baseline)]
        require(x==y if k=='vocab' else all(x[t]==y[t] for t in x if t not in ('cpu','elapsed','rss')))
    rows=list(hard())
    lines=[q for _,q,_ in rows]
    require(len(rows)==len(set(lines))==144 and all(flip(flip(q))==q for q in lines))
    cfg,panel=panel20()
    for name,items in [('ACA',panel),('retained',panel19()['rows']),('integrated',locked())]:
        require(read(folder(58999)/(name+'.json'))['items']==seal(items))
    old=read(folder(58783)/'CAG.json')
    pins=dict(files=before,hard=seal(rows),probe=digest(PROBE),policy=PIN,replay=baseline,protected=cfg['pins'])
    save(out,'lock',pins)
    print('lock',digest(out/'lock.json'),flush=True)
    r=reader(db,base)
    tests=lines+list(map(flip,lines))
    ns=native(base,tests)
    s=metrics()
    y=r.batch(tests)
    t=metrics()
    keys=[2*k-1 for _,_,k in rows]
    require([int(a*b>0) for a,b in zip(keys,y)]==old['hits'][:144])
    require([m for status,m in ns]==y)
    diagnostics=[]
    for i,(g,q,k) in enumerate(rows):
        tokens=re.findall('[a-z]+|[^a-z?!.,\\s]',q.lower())
        unknown=[w for w in tokens if w not in r.words]
        a,b=y[i],y[i+144]
        info=r.traces[i]
        diagnostics.append(dict(id=i,group=g,question=q,status=ns[i][0],margin=a,swapped=b,
               correct=a*keys[i]>0,reverse_correct=b*keys[i]<0,route=info['reason'],called=info['called'],
               unknown=unknown,tokens=len(tokens),bytes=len(q),dictionary=r.inspect(q)))
    for i in range(0,144,24):
        records=diagnostics[i:i+24]
        print(records[0]['group'],Counter(x['status'] for x in records),Counter(x['route'] for x in records),
              sum(x['correct'] for x in records),sum(x['reverse_correct'] for x in records),
              sum(x['swapped']*x['margin']<0 for x in records),Counter(w for x in records for w in x['unknown']).most_common(12))
    save(out,'native',dict(records=diagnostics,cpu=t[1]-s[1],wall=t[0]-s[0],rss=t[2:]))
    require(snapshot()==before and sum(x['correct'] for x in diagnostics)==11)

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            run(out,int(sys.argv[1]),db,base)
        finally:
            db.close()
            base.close()

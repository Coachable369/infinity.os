"""Use the complete unmodified historical runner, then enforce the most recent unpromoted baseline."""
from qa22_history import *
from amhr_prose import Reconsider

# ------------------------=
# FUNC: run23
# DESC: Check every margin and panel against R0022 before deciding scientific eligibility.
# ------------------=
def run23(out):
    pins=audit22()
    require(pins==read(folder(66792)/'after.json'))
    save(out,'before',pins)
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            run22(out,Reconsider(reader(db,base).parent,models(),db))
        finally:
            base.close()
            db.close()
            after=audit22()
            save(out,'after',after)
            require(after==pins)
    prev=folder(67248)
    stats={}
    for tag in ('CAG','additional','novel','selected','integrated','retained','ACA'):
        a,b=[read(p/(tag+'.json')) for p in (prev,out)]
        require(a['hits']==read(folder(66792)/(tag+'.json'))['hits'])
        stats[tag]=changes(a['hits'],b['hits'])
        if 'margins' in a:
            stats[tag]['drift']=sum(x!=y for x,y in zip(a['margins'],b['margins'],strict=True))
        if tag=='CAG':
            require(a['human']==b['human'])
        if tag in ('integrated','retained','ACA'):
            name='novel' if tag=='ACA' else tag
            diag=read(folder(60000)/(name+'.json'))['items']
            require([x['actual'] for x in diag]==a['values'])
            stats[tag]['recovered']=sum(x['oracle'] and not x['correct'] and y for x,y in zip(diag,b['hits']))
            stats[tag]['recoverable']=sum(x['oracle'] and not x['correct'] for x in diag)
            stats[tag]['forced_returned']=sum(x['forced_correct'] and not x['correct'] and y for x,y in zip(diag,b['hits']))
    require(read(prev/'discovery.json')==read(out/'discovery.json'))
    save(out,'continuation',stats)
    print(stats,flush=True)
    require(not any(item['losses'] for item in stats.values()))

if __name__=='__main__':
    run23(output())

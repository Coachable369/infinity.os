"""Check the opt-in semantic adapter against frozen historical and transfer panels."""
from qa23_eval import *
from semantic_reader import SemanticReader
from release_compat import current_pins

# ------------------------=
# FUNC: audit26
# DESC: Validate Stage 1 identity, core and foundation integrity independently of the new reader.
# ------------------=
def audit26():
    lock=read(folder(71684)/'frozen.json')
    pins=audit22()
    require(pins==lock['pins'] and lock['specialists']==512)
    require(len(lock['files'])==424)
    files={f:digest(ROOT.parent/f) for f in current_pins(lock['files'],'LLM/')}
    if files!=lock['files']:
        # Verify both the registered reader transition and the exact Ariaes source update.
        # Keep the frozen source record and reject any other combination.
        from pose_audit import verify_transition
        verify_transition(lock['files'],files)
    return pins

# ------------------------=
# FUNC: run26
# DESC: Refuse margin drift, missing typed proofs, or a lost historical hit.
# ------------------=
def run26(out):
    pins=audit26()
    save(out,'before',pins)
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            r=SemanticReader(reader(db,base).parent,models(),db)
            run22(out,r)
            stats={}
            for tag in ('CAG','additional','novel','selected','integrated','retained','ACA'):
                a,b=[read(p/(tag+'.json')) for p in (folder(71904),out)]
                stats[tag]=changes(a['hits'],b['hits'])
                if 'margins' in a:
                    stats[tag]['drift']=sum(x!=y for x,y in zip(a['margins'],b['margins'],strict=True))
                if tag=='CAG':
                    require(a['human']==b['human'])
            require(read(folder(71904)/'discovery.json')==read(out/'discovery.json'))
            samples,queries,_=locked22()
            values=r.batch(queries)
            require(values==read(folder(66741)/'adaptive.json')['values'])
            save(out,'typed',measure(values,samples))
            require(digest(folder(67379)/'lock.json')==LOCK)
            rows=read(folder(67379)/'rows.json')
            require(seal(rows)==read(folder(67379)/'lock.json')['rows'])
            for name,group,prior in [('prose',rows,read(folder(69049)/'prose.json')['arms']['learned']),
                ('recode',[(g,recode(q),y) for g,q,y in samples[:144]],read(folder(69049)/'diagnostic.json')['recode'])]:
                values=r.batch([q for _,q,_ in group]+[flip(q) for _,q,_ in group])
                result=paired(group,values)
                save(out,name,result)
                stats[name]=changes(prior['hits'],result['hits'])
                require(result['both']>=prior['both'] and result['reverse']>=prior['reverse'])
            print(stats,flush=True)
            save(out,'retention',stats)
            require(not any(v['losses'] for v in stats.values()))
            require(not any(stats[k]['drift'] for k in ('CAG','additional')))
        finally:
            base.close()
            db.close()
            after=audit26()
            save(out,'after',after)
            require(after==pins)

if __name__=='__main__':
    run26(output())

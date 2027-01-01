"""Authorized isolated counterexamples, live graph interventions and experimental regression checks."""
import secrets
import tempfile
from unittest.mock import patch
from dataclasses import replace
from qa14_base import instance,output,save,require
import qa14_security
from qa14_functional import GOAL,TASK,LIMIT,blocked
from dam import Store,RIGHTS
from dam_learning import Learner,attest,observation
from cag_model import load
from cag import Frame
from cag_route import GroundedIndex,Reader,CuePrior
from adaptive import solve
from dam_route import Index


# ------------------------=
# FUNC: intervention
# DESC: Measure actual native requests, precondition effects, CPP search and signed revision changes.
# ------------------=
def intervention(root,model):
    base = instance()
    k = secrets.token_bytes(32)
    store = Store(root,'audit',secrets.token_bytes(32),RIGHTS)
    learner = Learner(store,{'verified':k},lambda x,y:len(y)<50)
    results = {}
    try:
        events = [observation('c:terminal','s:0','tools','semantic',('locomote','terminal'),True,'ok'+str(i)) for i in range(24)]
        learner.learn(0,events,attest(k,'audit',0,events))
        base.index = Index(store)
        active = Reader(base,model,semantic=True,cpp=True,bridges=True)
        native = base.native.request
        for name,reader in [('control',Reader(base,model)),('enabled',active)]:
            applied = []

            # ------------------------=
            # FUNC: record
            # DESC: Count only completed native specialist requests.
            # ------------------=
            def record(tag,*args,**kwargs):
                value = native(tag,*args,**kwargs)
                if tag<512 and value is not None:
                    applied.append(int(tag))
                return value

            with patch.object(base.native,'request',record):
                ans = reader.activate(replace(GOAL,intent='go terminal'))
            results[name] = dict(applied=applied,credits=ans.stats['memories'],cycles=ans.stats['cycles'])
        anchor = replace(GOAL,intent='heat causes melting')
        fact = Frame('heat',relations=(('heat','causes','melting'),),requires=('warm',))
        results['bridges'] = [active.activate(anchor,fact,obs).stats['bridges_used'] for obs in ((),('warm',))]
        search = replace(TASK,cues=('movement',))
        prior = CuePrior(base.prior,model,search.cues)
        controls = [solve(search,None,p,LIMIT) for p in (base.prior,prior)]
        results['pathways'] = [decision.trace for decision in controls]
        results['cues'] = prior.mapping
        results['denied'] = blocked(store,lambda:learner.learn(1,events,'0'*64))
        corrections = [observation('c:terminal','s:0','tools','semantic',('go','terminal'),False,'reject'+str(i)) for i in range(4)]
        learner.learn(1,corrections,attest(k,'audit',1,corrections))
        results['stale'] = blocked(store,lambda:active.activate(GOAL))
        idx = GroundedIndex(store,model)
        results['corrected'] = idx.query('tools',('go','terminal')).biases('c:terminal')
        results['other'] = idx.query('other',('go','terminal')).biases('c:terminal')
        return results
    finally:
        base.close()
        store.close()


if __name__=='__main__':
    out = output()
    model = load()
    with tempfile.TemporaryDirectory(dir=out) as root:
        r = intervention(root,model)
        save(out,'active',r)
        print(r,flush=True)
    with tempfile.TemporaryDirectory(dir=out) as root,patch.object(qa14_security,'Index',lambda store:GroundedIndex(store,model)):
        record = qa14_security.check(root)
        save(out,'security',record)
        print(record['proof']['retrieval'],[k for k,v in record['tests'].items() if not v],flush=True)
        require(all(record['tests'].values()) and record['proof']['retrieval']['synonym']==[16,16])
    require(0 in r['enabled']['applied'] and 0 not in r['control']['applied'])
    require('causal' in r['bridges'][1] and 'causal' not in r['bridges'][0])
    require(r['pathways'][0]!=r['pathways'][1] and r['denied'] and r['stale'] and not r['other'] and not r['corrected'])

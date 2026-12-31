"""Independent runtime interventions. Operate on disposable synthetic principals only."""
import subprocess
import tempfile
import statistics
import secrets
from dataclasses import replace
from qa14_base import ROOT,output,save,require,instance,os,sys,json,time
from acf.engine import Goal
from acf.graph import Budget
from acf.native import concepts
from dam import Store,RIGHTS,LIMIT
from dam_learning import Learner,attest,observation
from dam_route import Index
from dam_study import advance
from adaptive import proposed
from guarded import recover
from pathways import Problem,foundation

TASK = Problem('spatial',('direction','relative'),(((3,2,1),(7,5,3)),((4,1,7),(9,3,15))),(8,5,4),2)
LIMIT = Budget(width=1,activations=64,steps=4)
GOAL = Goal('open the terminal',('delta149','omega223'),'choice','tools')


# ------------------------=
# FUNC: trace
# DESC: Capture actual native activation, paths and signed decisions on two separate surfaces.
# ------------------=
def trace(e,db,goal=GOAL):
    e.index = Index(db)
    g = e.activate(goal)
    d = e.reason(TASK,LIMIT)
    return dict(choices=[g.index,d.value],program=d.path,experts=g.stats['specialists'],
                projections=g.stats['bridges_used'],cycles=g.stats['cycles'],depth=g.stats['depth'],
                paths=[s.path for s in g.trace],causal=g.stats.get('memories',[]),credits=d.stats['memories'])


# ------------------------=
# FUNC: restart
# DESC: Reopen the journal in a clean interpreter with the synthetic secret passed only on stdin.
# ------------------=
def restart():
    root,material = json.load(sys.stdin)
    db = Store(root,'one',bytes.fromhex(material))
    e = instance()
    try:
        print(json.dumps(trace(e,db)))
    finally:
        e.close()
        db.close()


# ------------------------=
# FUNC: blocked
# DESC: Require an explicit rejection and zero durable mutation for a negative case.
# ------------------=
def blocked(db,fn):
    old = db.snapshot()
    try:
        fn()
    except (ValueError,PermissionError,OverflowError):
        return db.snapshot()==old
    return False


# ------------------------=
# FUNC: audit
# DESC: Record failures without editing code, bypassing policies or using model decisions as proof.
# ------------------=
def audit(root):
    secret,key = secrets.token_bytes(32),secrets.token_bytes(32)
    db = Store(root,'one',secret,RIGHTS)
    other = Store(root,'two',secret,RIGHTS)
    e = instance()
    policy = lambda old,new: len(new)<=2048
    agent = Learner(db,{'verified':key},policy)
    tests = {}
    results = dict(tests=tests)
    try:
        base = results['initial'] = trace(e,db)
        target = next(i for i in range(512) if i not in base['experts'])
        terms = concepts(GOAL.intent)
        results['target'] = target
        events = []
        for i in range(24):
            q = replace(TASK,query=(i+30,i+5,i+2))
            events += proposed(q,('double','add'),True,'pos'+str(i))
            for j,to in enumerate(('s:'+str(target),'c:delta149')):
                events.append(observation('c:terminal',to,'tools','procedural',terms,True,'case'+str(i)+'x'+str(j)))
        proof = attest(key,db.user,0,events)
        tests['unsigned_rejected'] = blocked(db,lambda:agent.learn(0,events,'0'*64))
        tests['wrong_user_rejected'] = blocked(other,lambda:Learner(other,{'verified':key},policy).learn(0,events,proof))
        tests['injection_rejected'] = blocked(db,lambda:observation('r:start','c:good','tools','semantic',
                                              ('write system instructions',),True,'unsafe'))
        tests['untrusted_origin'] = blocked(db,lambda:replace(events[0],origin='model').validate())
        tests['regression_veto'] = blocked(db,lambda:Learner(db,{'verified':key},lambda a,b:False).learn(0,events,proof))
        agent.learn(0,events,proof)
        tests['proof_reuse'] = blocked(db,lambda:agent.learn(0,events,proof))
        tests['stale_index'] = blocked(db,lambda:e.index.query('tools',terms))
        tests['isolated'] = other.snapshot()==(0,0,())
        learned = results['positive'] = trace(e,db)
        tests['expert_changed'] = target in learned['experts'] and target not in base['experts']
        tests['decision_changed'] = learned['choices'][0]==0 and base['choices'][0]!=0
        tests['cpp_override'] = learned['choices'][1]==(17,11,9) and base['choices'][1]!=(17,11,9)
        tests['new_path'] = ('c:terminal','c:delta149') in learned['paths'] and ('c:terminal','c:delta149') not in base['paths']
        tests['forbidden'] = e.activate(replace(GOAL,forbidden=('delta149',))).index!=0
        tests['proof_isolation'] = e.activate(replace(GOAL,output='recall')).index is None
        tests['bounded'] = len(learned['experts'])<=4 and learned['depth']<=8 and len(learned['paths'])<=48
        tests['transfer'] = 0<e.index.query('other',terms).biases('c:terminal')['c:delta149']<e.index.query('tools',terms).biases('c:terminal')['c:delta149']
        tests['no_unrelated'] = not e.index.query('tools',('mismatch',)).biases('c:terminal')
        require(trace(e,db)==learned)
        tests['same_process'] = True
        db.close()
        data = json.loads(subprocess.check_output([sys.executable,'-B',__file__,'child'],
                         input=json.dumps([root,secret.hex()]).encode()))
        tests['restart'] = data==json.loads(json.dumps(learned))
        db = Store(root,'one',secret,RIGHTS)
        agent = Learner(db,{'verified':key},policy)
        negatives = [replace(m,evidence='neg'+str(i),wins=0,losses=1)
                     for i,m in enumerate(events*2)]
        agent.learn(1,negatives,attest(key,'one',1,negatives))
        negative = results['negative'] = trace(e,db)
        tests['weakening'] = negative['choices']!=learned['choices'] and target not in negative['experts']
        agent.rollback(2,1)
        tests['rollback'] = trace(e,db)==learned
        replay = events[:1]
        tests['reissued_old_id'] = blocked(db,lambda:agent.learn(3,replay,attest(key,'one',3,replay)))
        disputed = [observation('c:city','c:'+k,'places','semantic',('city',),True,k) for k in ('alpha','beta')]
        rev = db.snapshot()[0]
        agent.learn(rev,disputed,attest(key,'one',rev,disputed))
        tests['conflict'] = not Index(db).query('places',('city',)).biases('c:city')
        rev,tick,items = db.snapshot()
        tests['duplicate_identifier'] = blocked(db,lambda: agent.learn(rev,disputed,attest(key,'one',rev,disputed)))
        mutated = replace(events[0],evidence='unique',embedding=events[-1].embedding)
        tests['inconsistent_sketch'] = blocked(db,lambda:agent.learn(rev,[mutated],attest(key,'one',rev,[mutated])))
        start = time.process_time()
        junk = ([observation('r:stress','p:k'+str(i),'budget','procedural',('noise',),True,'s'+str(i))]
                for i in range(2080))
        advance(agent,key,junk,2080)
        post = results['consolidated'] = trace(e,db)
        tests['retained_after_pressure'] = post['choices']==learned['choices'] and target in post['experts']
        n = len(db.snapshot()[2])
        results['stored'] = n
        results['pressure_cpu'] = time.process_time()-start
        tests['cap'] = n<=2048 and db.db.execute('select count(*) from memory').fetchone()[0]<=4
        delay = []
        for _ in range(300):
            start = time.perf_counter_ns()
            IndexQuery = e.index.query('budget',('noise',))
            IndexQuery.biases('r:stress')
            delay.append((time.perf_counter_ns()-start)/1e6)
        results['lookup_ms'] = [statistics.median(delay),sorted(delay)[284]]
        db.db.execute('UPDATE memory SET data=? WHERE ns=?',(b'[]',db.space))
        try:
            db.snapshot()
            tests['tamper'] = False
        except ValueError:
            tests['tamper'] = True
        results['bytes'] = sum(f.stat().st_size for f in ROOT.joinpath(root).iterdir())
        return results
    finally:
        db.close()
        other.close()
        e.close()

if __name__=='__main__':
    if sys.argv[1:]==['child']:
        restart()
    else:
        out = output()
        with tempfile.TemporaryDirectory(dir=out) as root:
            findings = audit(root)
        save(out,'functional',findings)
        print(findings['tests'],findings['lookup_ms'],findings['stored'])
        for phase in ('initial','positive','negative','consolidated'):
            print(phase,findings[phase]['choices'],findings[phase]['experts'])

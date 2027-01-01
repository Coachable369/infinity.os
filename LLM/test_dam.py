"""Bounded memory and pathway behavior, exercised with disposable profile secrets."""
from dataclasses import replace
import secrets
import tempfile
import unittest
from pathlib import Path

from dam import Store, Memory, RIGHTS, sketch, vector, LIMIT

ROOT = Path(__file__).resolve().parent

class Checks(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Isolate all persistent test data below the ignored research runs directory.
    # ------------------=
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(dir=ROOT/'runs')
        self.addCleanup(tmp.cleanup)
        self.root,self.key = Path(tmp.name),secrets.token_bytes(32)
        self.db = self.open()
        self.m = Memory('s:14','b:causal','physics','causal',('glass','fall'),sketch(('glass','fall')),
                        'verified','trial',1,0,.9,.1,1)

    # ------------------------=
    # FUNC: open
    # DESC: Issue one isolated host grant and release it at test completion.
    # ------------------=
    def open(self,user='lab',rights=RIGHTS):
        db = Store(self.root,user,self.key,rights)
        self.addCleanup(db.close)
        return db

    # ------------------------=
    # FUNC: test_store
    # DESC: Reopen a durable row, reject races, unauthorized writes, cross-profile access and altered payloads.
    # ------------------=
    def test_store(self):
        self.db._commit(0,1,[self.m])
        self.db.close()
        db = self.open()
        self.assertEqual(db.snapshot(),(1,1,(self.m,)))
        self.assertEqual(self.open('other').snapshot(),(0,0,()))
        with self.assertRaises(ValueError):
            db._commit(0,2,[])
        with self.assertRaises(PermissionError):
            self.open(rights=('read',))._commit(1,2,[])
        db.db.execute('UPDATE memory SET data=?',(b'[]',))
        with self.assertRaises(ValueError):
            db.snapshot()

    # ------------------------=
    # FUNC: test_bounds
    # DESC: Enforce representation, model identity and storage limits without a partial commit.
    # ------------------=
    def test_bounds(self):
        for m in (replace(self.m,junction='s:512'),replace(self.m,embedding='00'*128),
                  replace(self.m,confidence=float('nan')),replace(self.m,origin='model')):
            with self.assertRaises(ValueError):
                self.db._commit(0,1,[m])
        with self.assertRaises(ValueError):
            self.db._commit(0,1,[self.m]*(LIMIT+1))
        with self.assertRaises(ValueError):
            vector([0]*128)
        self.assertEqual(self.db.snapshot()[0],0)

    # ------------------------=
    # FUNC: test_activation
    # DESC: Exercise new links in real ACF traversal and prove they never authorize a factual answer.
    # ------------------=
    def test_activation(self):
        from acf.engine import Fabric,Goal
        from acf.native import Native
        from dam_route import Index,activated
        native = Native()
        self.addCleanup(native.close)
        f = Fabric(native)
        terms = ('newkey42',)
        m = replace(self.m,junction='c:newkey42',decision='c:newresult49',terms=terms,embedding=sketch(terms))
        self.db._commit(0,1,[replace(m,evidence='newlink'),self.m])
        index = Index(self.db)
        goal = Goal(terms[0],('newresult49','foil47'),'choice','physics')
        prior = f.decide(goal)
        after = activated(f,goal,index)
        self.assertFalse(any(s.path[-1]==m.decision for s in prior.trace))
        self.assertTrue(any(s.path[-1]==m.decision for s in after.trace))
        self.assertIsNone(activated(f,replace(goal,output='recall'),index).index)
        self.assertEqual(self.db.snapshot()[0],1)

    # ------------------------=
    # FUNC: test_lookup
    # DESC: Distinguish context, negative credit, cross-domain discount and expired capabilities.
    # ------------------=
    def test_lookup(self):
        from dam_route import Index
        self.db._commit(0,1,[self.m,replace(self.m,decision='s:3',wins=0,losses=1,evidence='negative'),
                             replace(self.m,decision='p:check',kind='episodic',evidence='episode')])
        i = Index(self.db)
        same = i.query('physics',self.m.terms).biases('s:14')
        other = i.query('geometry',self.m.terms).biases('s:14')
        self.assertGreater(same['b:causal'],other['b:causal'])
        self.assertLess(same['s:3'],0)
        self.assertNotIn('p:check',other)
        self.assertEqual(i.query('physics',('unrelated',)).biases('s:14'),{})
        q = i.query('physics',self.m.terms)
        self.db._commit(1,2,[])
        with self.assertRaises(ValueError):
            q.biases('s:14')
        self.db.close()
        with self.assertRaises(PermissionError):
            i.query('physics',self.m.terms)

    # ------------------------=
    # FUNC: test_plasticity
    # DESC: Check reinforcement, weakening, contradiction quarantine, rollback and independent verification.
    # ------------------=
    def test_plasticity(self):
        from dam_learning import Learner,attest
        key = secrets.token_bytes(32)
        learner = Learner(self.db,{'verified':key},lambda old,new:len(new)<=2)
        m = replace(self.m,last=0,kind='semantic')
        for i,event in enumerate([m,replace(m,evidence='r2'),replace(m,evidence='r3',wins=0,losses=1),
                                 replace(m,evidence='r4',decision='s:99')]):
            proof = attest(key,'lab',i,[event])
            with self.assertRaises(PermissionError):
                learner.learn(i,[event],'0'*64)
            learner.learn(i,[event],proof)
            with self.assertRaises(ValueError):
                learner.learn(i,[event],proof)
        states = [self.db.snapshot(i)[2] for i in range(1,5)]
        self.assertGreater(states[1][0].strength,states[0][0].strength)
        self.assertLess(states[2][0].strength,states[1][0].strength)
        self.assertTrue(all(r.contested for r in states[3]))
        extra = replace(m,evidence='new',decision='s:98')
        with self.assertRaises(ValueError):
            learner.learn(4,[extra],attest(key,'lab',4,[extra]))
        self.assertEqual(learner.rollback(4,2)['revision'],5)
        self.assertEqual(self.db.snapshot()[2],states[1])
        with self.assertRaises(ValueError):
            self.db.snapshot(1)

    # ------------------------=
    # FUNC: test_exchange
    # DESC: Enforce authorized selection, single import, recipient identity, privacy and no transitive sharing.
    # ------------------=
    def test_exchange(self):
        from dam_learning import Learner
        key = secrets.token_bytes(32)
        verifier = secrets.token_bytes(32)
        factory = lambda db:Learner(db,{'verified':verifier},lambda a,b:True)
        a,b,c = map(factory,(self.db,self.open('b'),self.open('c')))
        self.db._commit(0,1,[self.m,replace(self.m,kind='episodic',evidence='secret')])
        with self.assertRaises(PermissionError):
            a.export(['secret'],'b',0,key)
        package = a.export(['trial'],'b',0,key)
        with self.assertRaises(PermissionError):
            c.receive(package,'lab',key)
        b.receive(package,'lab',key)
        self.assertEqual(b.store.snapshot()[2][0].source,'lab')
        with self.assertRaises(PermissionError):
            b.receive(package,'lab',key)
        with self.assertRaises(PermissionError):
            b.export(['trial'],'c',0,key)

    # ------------------------=
    # FUNC: test_consolidation
    # DESC: Preserve supported routes through pressure and reject evidence from the model.
    # ------------------=
    def test_consolidation(self):
        from dam_learning import consolidate,observation
        old = replace(self.m,wins=4)
        cold = replace(self.m,decision='s:11',wins=0,losses=1)
        self.assertEqual(list(consolidate({m.key:m for m in [old,cold]},2048).values()),[old])
        with self.assertRaises(ValueError):
            observation('s:1','s:2','physical','procedural',('test',),True,'a',origin='model')

    # ------------------------=
    # FUNC: test_pretraining
    # DESC: Reverse the externally checked outcome and ensure learned preferences change for the same cue.
    # ------------------=
    def test_pretraining(self):
        import hashlib
        from pathways import train,Prior,Problem,canonical,foundation,execute
        outcomes = []
        for path in [('add','double'),('reflect','reverse')]:
            problem = Problem('math',('relate',),(((2,3),execute(path,(2,3))),),(7,8))
            sample = problem,[('add','double'),('reflect','reverse')],execute(path,problem.query)
            data = canonical(train([sample]*10))
            pin = hashlib.sha256(data).hexdigest()
            p = Prior(data,pin)
            outcomes.append(p.weight(problem.cues,'start','add'))
            with self.assertRaises(ValueError):
                Prior(data+b' ',pin)
        self.assertGreater(outcomes[0],0)
        self.assertLess(outcomes[1],0)
        self.assertGreater(len(foundation().weights),1000)

    # ------------------------=
    # FUNC: test_integrated
    # DESC: Trace changed branch order after verified learning, respecting budgets and independent examples.
    # ------------------=
    def test_integrated(self):
        from adaptive import solve,proposed,inspect
        from acf.graph import Budget
        from pathways import Problem,foundation,execute
        from dam_learning import Learner,attest
        from dam_route import Index
        prior = foundation()
        path = ('double','add')
        task = Problem('spatial',('direction','relative'),
                       tuple((x,execute(path,x)) for x in ((3,2,1),(4,1,7))), (8,5,4),2)
        budget = Budget(width=1,activations=64)
        first = solve(task,None,prior,budget)
        key = secrets.token_bytes(32)
        learner = Learner(self.db,{'verified':key},lambda a,b:True)
        events = sum((proposed(task,path,True,'r'+str(i)) for i in range(24)),[])
        learner.learn(0,events,attest(key,'lab',0,events))
        after = solve(task,Index(self.db),prior,budget)
        self.assertNotEqual(first.trace[0][1],after.trace[0][1])
        self.assertEqual(after.value,(17,11,9))
        self.assertTrue(after.stats['memories'])
        inspect(after)
        limited = solve(task,None,prior,Budget(activations=2))
        self.assertIsNone(limited.value)
        self.assertLessEqual(limited.stats['activations'],2)

    # ------------------------=
    # FUNC: test_reader
    # DESC: Confirm opt-in causal decisions and automatic memory reuse while preserving the released action route.
    # ------------------=
    def test_reader(self):
        from adaptive import Adaptive
        from dam_learning import observation,Learner,attest
        from dam_route import Index
        e = Adaptive(self.db)
        self.addCleanup(e.close)
        questions = ['It began raining. Which is the more likely effect? A) The pavement was wet. B) Water evaporated. Answer A or B.',
                     'Dry the floor. Which is the more likely solution? A) Use a towel. B) Add water. Answer A or B.']
        a = e.batch(questions)
        key = secrets.token_bytes(32)
        event = observation('r:compare','b:causal','effect','causal',e.last['context'],True,'verified1')
        Learner(self.db,{'verified':key},lambda x,y:True).learn(0,[event],attest(key,'lab',0,[event]))
        e.index = Index(self.db)
        b = e.batch(questions)
        self.assertNotEqual(a[0],b[0])
        self.assertEqual(a[1],b[1])
        self.assertEqual(e.routed,2)
        self.assertEqual(e.last['memories'][0]['visits'],1)

    # ------------------------=
    # FUNC: test_fallback
    # DESC: Preserve original answers and respect the aggregate limit on a recovered two-stage program.
    # ------------------=
    def test_fallback(self):
        from acf.graph import Budget
        from adaptive import solve,proposed
        from dam_learning import Learner,attest
        from dam_route import Index
        from guarded import recover
        from pathways import Problem,execute,foundation
        prior = foundation()
        examples = ((4,5,2),(9,2,5))
        for path in [('double',),('double','subtract')]:
            task = Problem('math',('scale','difference'),tuple((x,execute(path,x)) for x in examples),(10,9,8),2)
            budget = Budget(width=1,activations=64,steps=4)
            base = solve(task,None,None,budget)
            if len(path)>1:
                self.assertIsNone(base.value)
                self.assertIsNone(recover(task,None,prior,budget).value)
                key = secrets.token_bytes(32)
                proof_tasks = [replace(task,query=(i+11,i+12,i+13)) for i in range(24)]
                events = []
                for i,t in enumerate(proof_tasks):
                    verified = execute(path,t.query)==tuple(2*v-1 for v in t.query)
                    events.extend(proposed(t,path,verified,'probe'+str(i)))
                Learner(self.db,{'verified':key},lambda a,b:len(b)==2).learn(
                    0,events,attest(key,'lab',0,events))
            recovered = recover(task,Index(self.db),prior,budget)
            self.assertEqual(recovered.value,execute(path,task.query))
            self.assertEqual(recovered.stats.get('retry',False),base.value is None)
            self.assertLessEqual(recovered.stats['activations'],budget.activations)
            self.assertLessEqual(recovered.stats['reserved'],budget.memory)
            if base.value is not None:
                self.assertEqual(recovered.path,base.path)
            limited = recover(task,None,prior,replace(budget,activations=1))
            self.assertIsNone(limited.value)
            self.assertEqual(limited.stats['activations'],1)

    # ------------------------=
    # FUNC: test_adaptive_dispatch
    # DESC: Exercise the guarded CLI boundary and preserve ordinary ACF decisions and explicit graph proof.
    # ------------------=
    def test_adaptive_dispatch(self):
        from adaptive_cli import analyze
        from guarded import Guarded
        from fabric_action_reader import ActionReader
        engine = Guarded(self.db)
        self.addCleanup(engine.close)
        task = '{"domain":"math","cues":["scale","difference"],"examples":[[[2,4],[3,7]],[[5,6],[9,11]]],"query":[8,9]}'
        self.assertEqual(analyze(engine,task,True)['value'],(15,17))
        with self.assertRaises(ValueError):
            analyze(engine,'x'*8193,True)
        prompts = ['It rained. Which is the more likely effect? A) The road was wet. B) The road got drier. Answer A or B.',
                   'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) c42 B) d42 Answer A or B.']
        base = ActionReader.batch(engine,prompts)
        self.assertTrue(all(base))
        self.assertEqual(engine.batch(prompts),base)

    # ------------------------=
    # FUNC: test_evolution
    # DESC: Compare two authenticated generations and enforce identity and revocation on inspection.
    # ------------------=
    def test_evolution(self):
        from adaptive_cli import evolution,inspect_evolution
        self.db._commit(0,1,[self.m])
        self.db._commit(1,2,[replace(self.m,last=2,wins=2,evidence='trial2')])
        change, = evolution(self.db,self.m.junction,1)['changes']
        self.assertGreater(change['after'],change['before'])
        self.assertEqual(change['to'],self.m.decision)
        inspect_evolution(self.db,self.m.junction,1)
        with self.assertRaises(ValueError):
            evolution(self.open('other'),self.m.junction,1)
        self.db.close()
        with self.assertRaises(PermissionError):
            evolution(self.db,self.m.junction,1)

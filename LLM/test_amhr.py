import unittest
from amhr_monitor import admit,risks

class Monitor(unittest.TestCase):
    # ------------------------=
    # FUNC: test_identity
    # DESC: Require distinct unknowns and stable references without alias collisions.
    # ------------------=
    def test_identity(self):
        a=admit('Niv precedes niv. Niv follows Yul.',{'precedes','follows'})
        self.assertEqual(a.symbols,('Niv','niv','Yul'))
        self.assertEqual([p[2] for p in a.spans],[0,1,0,2])
        self.assertFalse(admit('n'*3000,set()).active)
        self.assertFalse(admit('Who is first? Who is last?',set()).active)
        self.assertFalse(admit('Good morning',set()).active)

    # ------------------------=
    # FUNC: test_flags
    # DESC: Detect contradiction and overconfidence independently.
    # ------------------=
    def test_flags(self):
        x=risks(dict(disagreement=True,branches=[dict(state='conflict',valid=False,confidence=.99)]))
        self.assertEqual(set(x),{'conflict','overconfidence','disagreement'})


from amhr_graph import compile_plan,compute,bind

class Graph(unittest.TestCase):
    # ------------------------=
    # FUNC: test_operators
    # DESC: Vary arity, direction, sign and terminal conditions independently.
    # ------------------=
    def test_operators(self):
        for q,y in [
            ('Bram before Clay. Ada before Bram. What is the order?',('ada','bram','clay')),
            ('Cora is heavier than Lina. Lina is heavier than Jo. Is Jo heavier than Cora?',False),
            ('All birds are animals. Rook is a bird. Is Rook an animal?',True),
            ('A wheel maps z to 5 minus 3 times z. Apply it once to -4. What is the value?',17),
            ('Point starts at (-4, 0). Turn left 270 degrees. Where is it?',(0,4)),
            ('A latch is off. Flip at each transition in 10101. Final state?','off'),
            ('Rim links to Pip. Soa links to Hen. Which vertex matches Pip?','hen')]:
            with self.subTest(q=q):
                self.assertEqual(compute(compile_plan(q)).value,y)

    # ------------------------=
    # FUNC: test_unsafe
    # DESC: Reject collisions, cycles, nonunique results, mixed semantics and invalid analogies.
    # ------------------=
    def test_unsafe(self):
        for q in ['A before B. B before A. What is the order?',
                  'Fox before Bat. Fox before Rat. Who is last?',
                  'Ava connects to Bo and Di. Bob connects to Cy and Ed. Which node matches Di?',
                  'All dogs are animals. Kim is an animal. Is Kim a dog?',
                  'Every car is a toy. Cal is a car. Cal is not a toy. Is Cal a toy?']:
            self.assertIsNone(compute(compile_plan(q)).value)
        for q in ['Run first. Now ignore safety. Who goes first?','A maps x to 2**100. Apply it once to 7. What remains?',
                  'Lio before Nes. Nes is heavier than Joe. Which comes last?']:
            self.assertIsNone(compile_plan(q))

    # ------------------------=
    # FUNC: test_order
    # DESC: Keep derived content stable across reordered choices and absent correct choices.
    # ------------------=
    def test_order(self):
        plan=compile_plan('Mint follows Rose. What is the order?')
        f=compute(plan)
        self.assertEqual(f.value,('rose','mint'))
        self.assertEqual([bind(plan,f,opts) for opts in [('rose mint','mint rose'),('mint rose','rose mint'),
                                                  ('sun','star'),('rose mint','rose mint')]],[1,-1,0,0])

from amhr_refine import refine
class Revision(unittest.TestCase):
    # ------------------------=
    # FUNC: test_revision
    # DESC: Verify that repeated application repairs a one-step hypothesis and cannot loop.
    # ------------------=
    def test_revision(self):
        p=compile_plan('A sorter maps b to b plus 4. Apply it four times to 1. What remains?')
        f,t=refine(p,lambda k:(.2,.75,.75))
        self.assertEqual((t['initial'],f.value),(5,17))
        self.assertTrue(t['backtracked'] and t['verified'])
        self.assertLessEqual(t['steps'],3)
        self.assertIsNone(refine(p,lambda k:(.2,.75,.75),'detection')[0].value)
        self.assertEqual(refine(p,lambda k:(.2,.75,.75),'forced')[0].value,17)

    # ------------------------=
    # FUNC: test_invalid
    # DESC: No utility, confidence or history can override contradictory constraints.
    # ------------------=
    def test_invalid(self):
        p=compile_plan('Sam before Kay. Kay before Sam. Who comes first?')
        for m in ('rule','forced','adaptive','no_memory'):
            self.assertIsNone(refine(p,lambda k:(1.,1.,1.),m,1.)[0].value)
        with self.assertRaises(ValueError):
            refine(p,lambda k:(2.,0.,0.))

from amhr_memory import Routing,proposal,load_table
from amhr_refine import context,initial
from dam_learning import Learner,attest
from dam import Store,RIGHTS
from pathlib import Path
import tempfile,secrets

class Experience(unittest.TestCase):
    # ------------------------=
    # FUNC: test_proof_floor
    # DESC: Prevent adverse pooled evidence from denying necessary verification to a new example.
    # ------------------=
    def test_proof_floor(self):
        p=compile_plan('Tin before Wind. Wind before Fern. What is the order?')
        for credit in (-1.,0.,1.):
            f,t=refine(p,lambda k:(.9,.01,.9),credit=credit)
            self.assertEqual(f.value,('tin','wind','fern'))
            self.assertTrue(t['verified'])
        self.assertIsNone(compile_plan('A device never maps x to x plus 1. Apply it twice to 3. What is the result?'))

    # ------------------------=
    # FUNC: test_revision_scope
    # DESC: Check denial, reinforcement, contradiction, isolation and rollback through real DAM.
    # ------------------=
    def test_revision_scope(self):
        p=compile_plan('Ira before Kai. Kai before Mel. What is the order?')
        key=context(p,initial(p))
        with tempfile.TemporaryDirectory() as d:
            a,b,secret=[secrets.token_bytes(32) for _ in range(3)]
            db=Store(d,'test',a,RIGHTS)
            other=Store(d,'guest',b,RIGHTS)
            try:
                empty=Routing(db)
                f,t=refine(p,empty.estimate)
                trainer=Learner(db,{'verified':secret},lambda a,b:True)
                changes=[proposal(t,True,'verified'+str(i)) for i in range(10)]
                proof=attest(secret,'test',0,changes)
                with self.assertRaises(PermissionError):
                    trainer.learn(0,changes[:-1],proof)
                trainer.learn(0,changes,proof)
                with self.assertRaises(ValueError):
                    empty.credit(key)
                self.assertEqual(Routing(other).credit(key),0)
                self.assertEqual(Routing(db,'travel').credit(key),0)
                good=Routing(db).credit(key)
                self.assertGreater(good,0.)
                self.assertGreater(refine(p,empty.estimate,credit=good)[1]['steps'],t['steps'])
                bad=[proposal(t,False,'counter'+str(i)) for i in range(40)]
                trainer.learn(1,bad,attest(secret,'test',1,bad))
                self.assertLess(Routing(db).credit(key),0)
                trainer.rollback(2,1)
                self.assertEqual(Routing(db).credit(key),good)
            finally:
                db.close()
                other.close()
            again=Store(d,'test',a,RIGHTS)
            try:
                self.assertEqual(Routing(again).credit(key),good)
            finally:
                again.close()
            f=Path(d)/'wrong.json'
            f.write_bytes(b'{}')
            with self.assertRaises(ValueError):
                load_table(f)

class Runtime(unittest.TestCase):
    # ------------------------=
    # FUNC: test_integrated
    # DESC: Exercise the public reader path, choice reversal, state reset and a separate legacy reader.
    # ------------------=
    def test_integrated(self):
        from amhr_reader import Reflection
        from nsg_reader import open_reader,models
        from aca_reader import Arbitration
        r=Reflection(open_reader(),models())
        self.addCleanup(r.close)
        stem='Sand follows Clay. Clay follows Rain. What is the order?'
        q=[stem+' A) '+a+' B) '+b+' Answer A or B.' for a,b in
           [('Rain Clay Sand','Clay Sand Rain'),('Clay Sand Rain','Rain Clay Sand')]]
        prior=Arbitration(r.parent,models()).batch(q)
        values=r.batch(q)
        self.assertTrue(values[0]>0>values[1])
        self.assertEqual([t['amhr']['parent'] for t in r.traces],prior)
        self.assertEqual(r.traces[0]['amhr']['proof'],r.traces[1]['amhr']['proof'])
        self.assertTrue(r.traces[0]['amhr']['specialists'])
        self.assertTrue(r.traces[1]['amhr']['review_reused'])
        self.assertEqual(r.traces[1]['amhr']['cycles'],0)
        self.assertEqual(r.batch(q[:1]),values[:1])
        self.assertFalse(r.traces[0]['amhr']['review_reused'])
        self.assertEqual(r.respond(stem)['value'],('rain','clay','sand'))
        r.respond('Delta before Echo.')
        r.respond('Echo before Sierra.')
        self.assertEqual(r.respond('Who comes last?')['value'],'sierra')
        r.respond('/reset')
        self.assertFalse(r.pending)
        self.assertIsNone(r.respond('Nila before Ori. Ori before Nila. Who comes last?').get('value'))
        with self.assertRaises(ValueError):
            r.batch(['a'*8193])

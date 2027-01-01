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

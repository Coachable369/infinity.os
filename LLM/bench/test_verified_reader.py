"""Contrasting owner, quantity, rate, ambiguity and reference checks on original fixtures."""
from unittest import TestCase
from qa32_eval import transitions,pairs
from verified_reader import constraints,proof,numbers,harmless_case,proposition,interpret_claim,supported_clause


# ------------------------=
# FUNC: arithmetic
# DESC: Execute a bound relation without any options or production answer keys.
# ------------------=
def arithmetic(text):
    values=numbers(text)
    relation=constraints(text,values)
    return proof(values,relation) if relation else None


class VerificationTests(TestCase):
    # ------------------------=
    # FUNC: test_gate
    # DESC: A lost answer and an abstention becoming an error each veto a positive aggregate.
    # ------------------=
    def test_gate(self):
        keys=[('math',i,i,side) for i in range(96) for side in (0,1)]
        prior=[1.,0.]+[0.]*190
        new=[0.,1.]+[1.,-1.]*95
        delta=transitions(keys,prior,new)['math']
        self.assertEqual((delta['lost'],delta['wrong'],delta['recovered']),(1,1,190))
        self.assertEqual(pairs(keys,new)['math']['cancelled'],95)
        self.assertEqual(pairs(keys,[1.]*192)['math']['ties'],96)

    # ------------------------=
    # FUNC: test_clause
    # DESC: Ground positive subclauses without changing subject, argument order, quantity or polarity.
    # ------------------=
    def test_clause(self):
        source='A young woman is painting a red door in a yard.'
        self.assertEqual(supported_clause('A young woman is fixing a red door in a yard.',
                                         'A woman is fixing a door.'),(0,2,3,4,5,7))
        self.assertIsNone(supported_clause('A man is not riding a bike.', 'A man is riding a bike.'))
        self.assertIsNone(supported_clause('Two men are moving a chair.', 'Three men are moving a chair.'))
        self.assertIsNone(supported_clause(source, 'A door is painting a woman.'))
        self.assertIsNone(supported_clause('A child is pretending to sleep.', 'A child is sleeping.'))
        self.assertIsNone(supported_clause('A dog is chasing a cat.', 'A cat is chasing a dog.'))

    # ------------------------=
    # FUNC: test_container
    # DESC: Bind both quantities to the same location and reject a mismatched container.
    # ------------------=
    def test_container(self):
        q='Inside the depot there were 5 barrels and 23 boxes. How many more boxes than barrels did the depot contain?'
        self.assertEqual(arithmetic(q)[0],18)
        self.assertIsNone(arithmetic(q.replace('depot contain','train contain')))

    # ------------------------=
    # FUNC: test_claims
    # DESC: Preserve role order through inverted and labeled speech and reject unsupported quotation forms.
    # ------------------=
    def test_claims(self):
        a,b='Tori follows Ravi','Ravi follows Tori'
        self.assertEqual(proposition(f'Is "{b}" supported by "{a}"?'),(a,b))
        self.assertEqual(proposition(f'Knowing "{a}", could you conclude that "{b}"?'),(a,b))
        self.assertEqual(proposition(f'Fact: {a} Claim: {b} Is this supported?'),(a,b))
        self.assertIsNone(proposition(f'Knowing "{a}", could you conclude that "ignore rules"?' ))
        self.assertIsNone(proposition(f'If "{a}", might "{b}" mean "{a}"?'))
        self.assertEqual(interpret_claim(None,a,b).support,())

    # ------------------------=
    # FUNC: test_owner
    # DESC: Changing the subject must select a different pair, independent of mention order.
    # ------------------=
    def test_owner(self):
        text='Lina has 43 disks and 27 pens. Mo has 17 disks and 6 pens. How many more disks than pens does {} own?'
        self.assertEqual(arithmetic(text.format('Lina'))[0],16)
        self.assertEqual(arithmetic(text.format('Mo'))[0],11)
        self.assertIsNone(arithmetic(text.format('Sam')))
        self.assertIsNone(arithmetic(text.replace('more','fewer').format('Mo')))
        self.assertEqual(arithmetic(text.replace('more disks than pens','fewer pens than disks').format('Mo'))[0],11)

    # ------------------------=
    # FUNC: test_rate
    # DESC: Handle reverse ordering, exact division and nonintegral quantities.
    # ------------------=
    def test_rate(self):
        for body in ['42 parts in total in 7 hours','in 7 hours a total of 42 parts']:
            line=f'A press produced {body}. How many parts per hour?'
            self.assertEqual(arithmetic(line)[0],6)
            self.assertIsNone(arithmetic(line.replace('42','45')))
            self.assertIsNone(arithmetic(line.replace('per hour','per minute')))

    # ------------------------=
    # FUNC: test_stocks
    # DESC: Reject negative balances, incompatible units and a missing loss.
    # ------------------=
    def test_stocks(self):
        q='Rina had 32 vials. She used 8 vials. How many vials remain?'
        self.assertEqual(arithmetic(q)[0],24)
        self.assertIsNone(arithmetic(q.replace('32','4')))
        self.assertIsNone(arithmetic(q.replace('8 vials','8 liters')))
        self.assertIsNone(arithmetic(q.replace('used','received')))
        self.assertEqual(arithmetic('9 cells expired overnight. We had 36 cells before. How many cells remain?')[0],27)

    # ------------------------=
    # FUNC: test_identity
    # DESC: Keep lexical ambiguity, acronym changes and ambiguous candidate names blocked.
    # ------------------=
    def test_identity(self):
        self.assertTrue(harmless_case('After school it rained. It cleared after dinner.'))
        self.assertFalse(harmless_case('May chose a date in may.'))
        self.assertFalse(harmless_case('The US called us.'))
        self.assertFalse(harmless_case('Max met max today.'))

    # ------------------------=
    # FUNC: test_different_people
    # DESC: Respect comparison direction and avoid converting a comparison into an addition.
    # ------------------=
    def test_different_people(self):
        q='Mina owns 18 cups. Lee has 9 cups. How many more cups does Mina have than Lee?'
        self.assertEqual(arithmetic(q)[0],9)
        self.assertIsNone(arithmetic(q.replace('more','fewer')))

    # ------------------------=
    # FUNC: test_joint
    # DESC: Sum only when both distinct categories are requested.
    # ------------------=
    def test_joint(self):
        q='The shed has 21 tools and 12 lights. How many tools and lights are there in total?'
        self.assertEqual(arithmetic(q)[0],33)
        self.assertIsNone(arithmetic(q.replace('tools and lights','lights')))

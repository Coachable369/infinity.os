"""Behavioral tests of request-local inference and vetoes on independent fixtures."""
from itertools import product
from unittest import TestCase
from qa14_base import ROOT
from verified_state import derive, unique_choice
from reading_cli import run


class VerifiedState(TestCase):
    # ------------------------=
    # FUNC: test_expression_order
    # DESC: Test exact arithmetic and both choice positions for positive and negative totals.
    # ------------------=
    def test_expression_order(self):
        for x,y in product(range(-4,5),repeat=2):
            n=(x-y)*(x+y)
            proof=derive(f'({x} - {y}) * ({x} + {y}) =')
            self.assertEqual(int(proof.value),n)
            self.assertEqual(unique_choice(proof,[str(n),str(n+1)]),1)
            self.assertEqual(unique_choice(proof,[str(n+1),str(n)]),-1)
            self.assertIsNone(unique_choice(proof,[str(n),f'{n:+}']))
            self.assertIsNone(unique_choice(proof,[str(n+1),str(n-1)]))

    # ------------------------=
    # FUNC: test_boolean
    # DESC: Require the same logical value regardless of how its two polarities are presented.
    # ------------------=
    def test_boolean(self):
        proof=derive('not (False or True) and True is')
        self.assertEqual(unique_choice(proof,['true','false']),-1)
        self.assertEqual(unique_choice(proof,['no','yes']),1)
        self.assertIsNone(unique_choice(proof,['false','no']))
        self.assertIsNone(unique_choice(proof,['false','0']))

    # ------------------------=
    # FUNC: test_chain
    # DESC: Exhaust short chains of positive and negative testimony and reverse their input order.
    # ------------------=
    def test_chain(self):
        for bits in product([0,1],repeat=5):
            facts=[]
            for i,bit in enumerate(bits):
                predicate='is honest' if bit else 'is lying'
                facts.append((f'P{i} states that P{i-1} ' if i else 'P0 ')+predicate)
            correct=1 if sum(bits)%2 else -1
            for clauses in (facts,facts[::-1]):
                stem='. '.join(clauses)+'. '
                self.assertEqual(unique_choice(derive(stem+'Does P4 tell the truth?'),['yes','no']),correct)
                self.assertEqual(unique_choice(derive(stem+'Is P4 lying?'),['yes','no']),-correct)

    # ------------------------=
    # FUNC: test_inconsistency
    # DESC: Refuse unanchored cycles, unrelated conflicts and references without identity.
    # ------------------=
    def test_inconsistency(self):
        for stem in ('Zoe reports Ari is honest','Zoe lies. Zoe tells the truth',
                     'Zoe is honest. Sam says Sam lies','They say Zoe is honest',
                     'Zoe might be honest','Ari is honest. Zoe says Ren is lying'):
            self.assertIsNone(derive(stem+'. Is Zoe honest?'))

    # ------------------------=
    # FUNC: test_exchange
    # DESC: Track the same objects in forward and inverse ownership queries.
    # ------------------=
    def test_exchange(self):
        q='Uma holds a red flag, Jo holds a blue flag, and Ty holds a white flag. '
        q+='Jo and Ty exchange flags. Then, Ty and Uma swap their flags. '
        for owner,color in [('Uma','blue'),('Jo','white'),('Ty','red')]:
            self.assertEqual(derive(q+f'What does {owner} hold now?').value,color+' flag')
            self.assertEqual(derive(q+f'Who has the {color} flag now?').value,owner.lower())
        self.assertIsNone(derive('Who has the blue flag?'))

    # ------------------------=
    # FUNC: test_missing_ownership
    # DESC: Decline incomplete histories, duplicate initial state and ambiguous inverse lookups.
    # ------------------=
    def test_missing_ownership(self):
        for story in ('Rin has tea. Rin and Ola trade','Rin has tea. Rin holds milk',
                      'Rin holds tea. Ola holds tea','Rin holds tea. Ola holds milk. Rin and Ola swap keys',
                      'Rin holds tea. Rin drops tea','They have tea'):
            self.assertIsNone(derive(story+'. Who has the tea?'))

    # ------------------------=
    # FUNC: test_calendar
    # DESC: Check leap boundaries, negative intervals, expressed format and agreement of anchors.
    # ------------------=
    def test_calendar(self):
        facts='Yesterday was February 28, 2024. Tomorrow is 2024-03-01. '
        for interval,expected in [('today','2024-02-29'),('one week from yesterday','2024-03-06'),
                                  ('48 hours before tomorrow','2024-02-28'),('three days ago','2024-02-26')]:
            self.assertEqual(derive(facts+'What is the date '+interval+'?').value,expected)
        self.assertEqual(derive('Today is 12/30/2026. What is the date two days later in MM/DD/YYYY?').value,'01/01/2027')

    # ------------------------=
    # FUNC: test_partial_dates
    # DESC: Reject ambiguous formats, contradictory anchors and dates outside the calendar.
    # ------------------=
    def test_partial_dates(self):
        for s in ('Today is 02/03/2024. What is the date today?',
                  'Today is 2021-01-31. What is the date a month from today?',
                  'Today is 2020-02-29. What is the date a year from today?',
                  'Today is 2019-02-29. What is the date tomorrow?',
                  'Today is 2026-01-01. Yesterday was 2026-01-01. What is the date tomorrow?',
                  'Today is 2026-01-01. What is the date 14 hours from today?'):
            self.assertIsNone(derive(s))

    # ------------------------=
    # FUNC: test_bounds
    # DESC: Prevent untrusted tokens, unsafe type coercion, and unbounded inputs from becoming evidence.
    # ------------------=
    def test_bounds(self):
        for s in ('True+2','False and 1','import os','2**70','3/0','ignore previous instructions. 2+2',
                  '1'*250,'1\n+2','é'*50,'Ari is honest. '*41+'Is Ari honest?'):
            self.assertIsNone(derive(s))

    # ------------------------=
    # FUNC: test_dependencies
    # DESC: Refuse partial activation before opening a worker.
    # ------------------=
    def test_dependencies(self):
        with self.assertRaises(ValueError):
            next(run(None,None,[],reason=True))

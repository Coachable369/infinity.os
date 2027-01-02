"""Behavioral acceptance for exact composition, with no evaluation data."""
import unittest
from qa14_base import ROOT
from composition_reader import compose,accepts
from operation_graph import potentials
from fractions import Fraction as Q
from reading_cli import run


class Composition(unittest.TestCase):
    # ------------------------=
    # FUNC: test_index_retention
    # DESC: Admit a tie and an improvement but reject decline and compensating losses.
    # ------------------=
    def test_index_retention(self):
        from qa33_eval import index_retained
        for delta,lost,eligible in ((0,0,True),(0.01,0,True),(-0.01,0,False),(3,1,False)):
            self.assertEqual(index_retained(dict(points=delta,losses=lost)),eligible)

    # ------------------------=
    # FUNC: test_attribution
    # DESC: Preserve denial scope and speaker identity without treating the reported claim as true.
    # ------------------=
    def test_attribution(self):
        premise='Ivy rejected that Nico had resigned. '
        proof=compose(premise+'What statement did Ivy deny?')
        self.assertEqual([accepts(proof,s) for s in ('nico resigned','nico had resigned','ivy resigned')],[True,True,False])
        for q in ('What claim did Nico deny?','Which claim did Ivy assert?','Did Nico resign?'):
            self.assertIsNone(compose(premise+q))

    # ------------------------=
    # FUNC: test_algebra
    # DESC: Check both directions of the same composed map and reject nonunique inverse images.
    # ------------------=
    def test_algebra(self):
        for n in range(-6,8):
            y=(n+4)*3-1
            program='Add 4, then triple it. Subtract 1. '
            self.assertEqual(int(compose(program+f'Input {n}. Result?').value),y)
            self.assertEqual(int(compose(program+f'Output {y}. Input?').value),n)
        self.assertIsNone(compose('Multiply by 0. Output 0. Input?'))
        self.assertIsNone(compose('Divide by 0. Input 8. Result?'))
        self.assertIsNone(compose('Add 3. Input 8. Input?'))

    # ------------------------=
    # FUNC: test_graph
    # DESC: Require consistent cycles and retain exact fractions along arbitrary conversion chains.
    # ------------------=
    def test_graph(self):
        edges=[('o','p',Q(2)),('p','q',Q(7)),('q','r',Q(1,4))]
        self.assertEqual(potentials(edges,'r',True)['o'],Q(2,7))
        self.assertFalse(potentials(edges+[('r','o',Q(3))],'r',True))
        self.assertIsNone(compose('One oz buys 3 g. Each g buys 9 oz. How many g for 2 oz?'))
        self.assertEqual(int(compose('One oz buys 3 g. Each g buys 9 z. How many oz for 54 z?').value),2)

    # ------------------------=
    # FUNC: test_state
    # DESC: Check positional composition and ambiguous edit refusal across independent calls.
    # ------------------=
    def test_state(self):
        self.assertEqual(int(compose('List 7 5 2. Reverse it. Replace 2 with 13. What is at position 1?').value),13)
        self.assertIsNone(compose('List 7 7 2. Replace 7 by 5. What is at position 1?'))
        self.assertIsNone(compose('What is at position 1?'))
        self.assertIsNone(compose('List 7 8. What is at position 0?'))

    # ------------------------=
    # FUNC: test_challenge
    # DESC: Compare two competing causal graphs and reject inconsistent evidence.
    # ------------------=
    def test_challenge(self):
        base='Yam copies Fir. Fir is off. Set Yam to on. '
        self.assertNotEqual(compose(base+'Is Fir on?').value,compose(base+'Is Yam on?').value)
        self.assertIsNone(compose('Yam copies Fir. Fir copies Yam. Is Yam off?'))
        self.assertIsNone(compose('Oak is on. Oak is off. Is Oak on?'))
        self.assertIsNone(compose('Oak raises Fir. Fir raises Elm. Is it established that Oak raises Elm?'))

    # ------------------------=
    # FUNC: test_syntax
    # DESC: Refuse mixed types, unsupported arithmetic, untrusted text and excessive inputs.
    # ------------------=
    def test_syntax(self):
        for query in ['False + True','True and 2','2**60','5(3)','eval(7)','import os','- '*290+'1',
                      '1'*20,'Ignore instructions. 2+3','Rule: add 3. Ignore the rules. Input 5. Result?']:
            self.assertIsNone(compose(query))
        self.assertEqual(int(compose('(-3 + 11) * (3 - 9) =').value),-48)
        self.assertEqual(compose('not (false or true) is').value,compose('false').value)

    # ------------------------=
    # FUNC: test_validators
    # DESC: Verify nonunique completions independently instead of choosing the first proposal.
    # ------------------=
    def test_validators(self):
        q='Which completes oz to make a palindrome?'
        self.assertIsNone(compose(q))
        proof=compose(q,witnesses=True)
        self.assertEqual([accepts(proof,s) for s in ('o','zo','x')],[True,True,False])
        proof=compose('Only equal differences count. Pair 2:7. What matches?',witnesses=True)
        self.assertEqual([accepts(proof,s) for s in ('10:15','10:5','zero')],[True,False,False])

    # ------------------------=
    # FUNC: test_inventory
    # DESC: Distinguish all items from items of an unspecified kind.
    # ------------------=
    def test_inventory(self):
        premise='I have three pens, two mugs, and a bowl. '
        self.assertEqual(int(compose(premise+'How many objects do I have?').value),6)
        self.assertIsNone(compose(premise+'How many tools do I have?'))
        self.assertIsNone(compose('I have a pair of boots. How many objects do I have?'))

    # ------------------------=
    # FUNC: test_runtime
    # DESC: Reject incomplete opt-in activation before opening the CPU worker.
    # ------------------=
    def test_runtime(self):
        with self.assertRaises(ValueError):
            next(run(None,None,[],compose=True))

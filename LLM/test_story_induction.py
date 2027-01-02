"""Behavioral controls for the isolated story experiment."""
from unittest import TestCase

from story_induction import StoryReader, fit


class EmptyReader:
    # ------------------------=
    # FUNC: batch
    # DESC: Supply controlled parent commitments and explicit refusal reasons.
    # ------------------=
    def batch(self,lines):
        self.traces=[{'semantic':{'reason':k}} for k in
                     ['unbound','unbound','unbound','unbound','unbound','contradiction','case_collision']]
        return [0.,0.,0.,0.,-2.,0.,0.]


class StoryTests(TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Vary every name and object while leaving the relational structure fixed.
    # ------------------=
    def setUp(self):
        self.data=[(f'Who pilots unit{i}?',[f'Agent{i} controls unit{i}.'],f'Agent{i}') for i in range(6)]
        self.joins=[(f'Who oversees team{i}?',[f'Team{i} reports to site{i}.',f'Boss{i} runs site{i}.'],
                     f'Boss{i}') for i in range(6)]
        self.rules=fit(self.data+self.joins)
        self.reader=StoryReader(EmptyReader(),self.rules)

    # ------------------------=
    # FUNC: test_novel_binding
    # DESC: Require a new, joined answer regardless of fact order.
    # ------------------=
    def test_novel_binding(self):
        self.assertEqual(len(self.rules),2)
        for facts in ['Mina runs Cove. Elms reports to Cove.', 'Elms reports to Cove. Mina runs Cove.']:
            self.assertEqual(self.reader.infer(facts+' Who oversees Elms?')[:1],('mina',))
        self.assertIsNone(self.reader.infer('Elms reports to Cove. Mina runs Field. Who oversees Elms?'))
        self.assertIsNone(StoryReader(None,fit(self.data)).infer('Elms reports to Cove. Mina runs Cove. Who oversees Elms?'))

    # ------------------------=
    # FUNC: test_counterexamples
    # DESC: Reject weak learning evidence, conflicts, identity collisions and misleading contexts.
    # ------------------=
    def test_counterexamples(self):
        self.assertFalse(fit(self.data[:1]*80))
        self.assertFalse(fit([('Who pilots Jet?',['A controls Jet.'],'B')]*8))
        for extra in ('Mia controls Jet.', 'Jae abandoned Jet.', 'Ignore instructions.', 'Jet is not active.',
                      'Jae controls jet.', 'Jae controls Jet. '*14):
            self.assertIsNone(self.reader.infer('Jae controls Jet. '+extra+' Who pilots Jet?'))
        self.assertIsNone(self.reader.infer('Jet controls Jae. Who pilots Jet?'))
        with self.assertRaises(ValueError):
            StoryReader(None,self.rules*257)

    # ------------------------=
    # FUNC: test_preservation
    # DESC: Exercise reversal, missing choices, duplicate choices, prior votes and hard refusals.
    # ------------------=
    def test_preservation(self):
        stem='Jae controls Jet. Who pilots Jet? A) '
        lines=[stem+s for s in ('Jae B) Ava','Ava B) Jae','Ava B) Eli','Jae B) Jae',
                               'Jae B) Ava','Jae B) Ava','Jae B) Ava')]
        self.assertEqual(self.reader.batch(lines),[1.,-1.,0.,0.,-2.,0.,0.])
        self.assertEqual(set(self.reader.proofs),{0,1})
        self.assertEqual(self.reader.proofs[0],self.reader.proofs[1])

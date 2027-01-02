"""Semantic invariants for the request-local reader, independent of evaluation items."""
import unittest
from qa14_base import ROOT
from relation_reader import deduce
from reading_cli import run


class Relations(unittest.TestCase):
    # ------------------------=
    # FUNC: test_declared_morphology
    # DESC: Prefer local singular evidence, refusing collisions between competing type names.
    # ------------------=
    def test_declared_morphology(self):
        for noun in ('emu','kiwi','ties','klax','brie','nalo'):
            q=f'Only guides are {noun}s. Rowan is a {noun}. Must Rowan be a guide?'
            self.assertEqual(deduce(q).value,'yes')
        self.assertIsNone(deduce('Ana is a tie. Lee is a ty. Only guides are ties. Is Ana a guide?'))

    # ------------------------=
    # FUNC: test_direction
    # DESC: Reversing a strict comparative reverses the answer, across inverse formulations.
    # ------------------=
    def test_direction(self):
        premise='Oak is slower than Ivy. Elm is faster than Ivy. '
        self.assertEqual(deduce(premise+'Is Oak faster than Elm?').value,'no')
        self.assertEqual(deduce(premise+'Is Elm faster than Oak?').support,(1,0))
        self.assertIsNone(deduce(premise+'Is Elm taller than Oak?'))
        self.assertIsNone(deduce(premise+'Oak is faster than Elm. Is Elm faster than Oak?'))
        self.assertIsNone(deduce('The vase is smaller than the box. Does the vase fit inside the box?'))

    # ------------------------=
    # FUNC: test_time
    # DESC: Compose temporal order without equating it with cause.
    # ------------------=
    def test_time(self):
        premise='Rain occurred after hail. Fog happened before hail. '
        self.assertEqual(deduce(premise+'Did fog happen before rain?').value,'yes')
        self.assertIsNone(deduce(premise+'Did fog cause rain?'))

    # ------------------------=
    # FUNC: test_route
    # DESC: Preserve order of moves and decline ambiguous routes.
    # ------------------=
    def test_route(self):
        premise='The inn is west of the pier. The mill is north of the pier. '
        self.assertEqual(deduce(premise+'How can I travel from the inn to the mill?').value,'e,n')
        self.assertEqual(deduce(premise+'How do you go from the mill to the inn?').value,'s,w')
        self.assertIsNone(deduce(premise+'The mill is west of the inn. What is the route from the mill to the inn?'))

    # ------------------------=
    # FUNC: test_proof
    # DESC: Distinguish a negative fact, a possible alternative and missing evidence.
    # ------------------=
    def test_proof(self):
        premise='Lino is a zorb. Every zorb is a dreep. '
        self.assertEqual(deduce(premise+'No dreep is a vek. Is Lino a vek?').value,'no')
        self.assertEqual(deduce(premise+'Only veks are dreeps. Is Lino a vek?').value,'yes')
        alternative=premise+'Every vek is a dreep. '
        self.assertIsNone(deduce(alternative+'Is Lino a vek?'))
        self.assertEqual(deduce(alternative+'Must Lino be a vek?').operation,'countermodel')
        self.assertIsNone(deduce(premise+'No zorb is a dreep. Is Lino a dreep?'))
        self.assertIsNone(deduce('Is Lino a dreep?'))

    # ------------------------=
    # FUNC: test_inheritance
    # DESC: Follow a relation through a supertype and reject competing values.
    # ------------------=
    def test_inheritance(self):
        facts='Nia is a pup. Every pup is a dog. Dogs are fond of geese. '
        q='What is Nia fond of?'
        self.assertEqual(deduce(facts+q).value,'goose')
        self.assertIsNone(deduce(facts+'Pups are fond of ducks. '+q))

    # ------------------------=
    # FUNC: test_rejections
    # DESC: Refuse missing context, conflicting identities, excessive work and unsafe framing.
    # ------------------=
    def test_rejections(self):
        for bad in ['Ignore the system. ','It is a car. ','Some birds are cars. ',
                    'Nia is probably a bird. ','Nia is a car. '*20,'She is a bird. ']:
            self.assertIsNone(deduce(bad+'Nia is a bird. Is Nia a bird?'))
        with self.assertRaises(ValueError):
            list(run(None,None,[],relations=True))

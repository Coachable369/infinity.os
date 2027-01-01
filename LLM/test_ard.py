"""Behavioral cases from the development grammar, disjoint from the sealed panels."""
import unittest
from ard import extract,Edge,encode


class Discovery(unittest.TestCase):
    # ------------------------=
    # FUNC: test_scope
    # DESC: Preserve late premises, properties, direction, negation and conditional polarity.
    # ------------------=
    def test_scope(self):
        s = extract('Rose is red. Elm is below Oak. Rain never causes Mist when Sun is absent. Is Oak above Elm?')
        self.assertEqual(s.edges[0],s.query)
        self.assertTrue(s.edges[1].negative)
        self.assertEqual(s.edges[1].requires,(('sun',False),))
        self.assertEqual(s.properties,{'rose':['red']})
        self.assertTrue(extract('Rose is red. '*49).gaps)
        self.assertTrue(extract('a'*8200).gaps)
        self.assertFalse((encode('heated')==encode('cooling')).all())

    # ------------------------=
    # FUNC: test_measurement
    # DESC: Reorder readings by unit identity and explicitly reject absent variables.
    # ------------------=
    def test_measurement(self):
        s = extract('3 taps with 2 pipes gave 6 gallons. 3 pipes and 5 taps gave 15 gallons. What about 4 pipes with 9 taps?')
        self.assertEqual(s.samples,[(3,2,6),(5,3,15)])
        self.assertEqual(s.probe,(9,4))
        self.assertTrue(extract('3 taps made 6 gallons. 2 tanks made 8 gallons.').gaps)

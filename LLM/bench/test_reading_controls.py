"""Behavioral checks on independent item selection and the separate CPU inference entrypoint."""
from collections import Counter
from pathlib import Path
from random import Random
from tempfile import TemporaryDirectory
from unittest import TestCase

from qa29_difficulty import split
from human_data import Task
from reading_cli import load_rules,answer
from reading_experiment import Reading


class ReaderControls(TestCase):
    # ------------------------=
    # FUNC: test_heldout
    # DESC: Changing only ranking subjects must never influence item selection.
    # ------------------=
    def test_heldout(self):
        order=list(range(20))
        Random(52).shuffle(order)
        tasks=[Task('R',(),0,2)]*2
        for values in ([2,0],[0,2]):
            rows=[([0,1] if i in order[:5] else values) for i in range(20)]
            result=split(tasks,rows,Counter(map(sum,rows)),{'R':1},52)
            self.assertEqual(result['hard']['indices'],[0])
            self.assertEqual(result['hard']['hist'],[(values[0],15)])
            self.assertEqual(result['n'],15)
            self.assertLess(result['optimistic_lower_percentile'],99.99)
            with self.assertRaises(ValueError):
                split(tasks,rows,Counter({2:20}),{'R':1},52)

    # ------------------------=
    # FUNC: test_request
    # DESC: Preserve isolation, decline missing evidence and reject unverified weights.
    # ------------------=
    def test_request(self):
        m=Reading(None,[],None,None)
        self.assertEqual(answer(m,'Ari entered Ring. Ari sailed to Far. Where is Ari?')['value'],'far')
        self.assertIsNone(answer(m,'Where is Ari?')['value'])
        with self.assertRaises(ValueError):
            answer(m,'x'*1537)
        with TemporaryDirectory(dir=Path(__file__).resolve().parents[1]/'runs') as tmp:
            p=Path(tmp)/'rules.json'
            p.write_bytes(bytes(16230))
            with self.assertRaises(ValueError):
                load_rules(p)

    # ------------------------=
    # FUNC: test_retention
    # DESC: Reject lost commitments, newly wrong guesses and changes without a valid scoring key.
    # ------------------=
    def test_retention(self):
        from qa29_retention import preserve
        refs=[[1,0,0],[1,-1,0]]
        self.assertEqual(preserve(refs,[1,-1,0]),0)
        self.assertEqual(preserve(refs,[1,-1,-1],[1,1,1]),1)
        for changes,hits in [([1,-1,1],[1,1,0]),([1,-1,-1],None),([0,-1,0],[1,1,1]),([1,-1],None)]:
            with self.assertRaises(ValueError):
                preserve(refs,changes,hits)

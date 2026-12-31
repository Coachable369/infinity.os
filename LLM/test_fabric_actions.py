"""Behavioral checks for independent outcome pathways."""
import hashlib
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

import numpy as np

from acf.engine import Goal
from acf.graph import canonical
from acf.native import MODEL
from fabric_actions import Actions,fit_graph,scramble


class ActionChecks(unittest.TestCase):
    # ------------------------=
    # FUNC: test_selective_credit
    # DESC: Confirm shared tokens do not learn a preference, and swapped alternatives preserve signed evidence.
    # ------------------=
    def test_selective_credit(self):
        graph,prior = fit_graph([('join','use glue','use sand',1),('join','use sand','use glue',-1)])
        self.assertNotIn('use',prior)
        self.assertEqual(prior['glue'],-prior['sand'])
        self.assertEqual(graph.rows['c:join']['c:glue','objective'].wins,2)
        self.assertEqual(graph.rows['c:join']['c:sand','objective'].losses,2)
        self.assertNotIn(('c:use','objective'),graph.rows['c:join'])
        self.assertEqual(scramble(graph,22).size,graph.size)
        with self.assertRaises(ValueError):
            fit_graph([('join','a','b',0)])

    # ------------------------=
    # FUNC: test_frozen_choice
    # DESC: Verify input symmetry, abstention, altered checkpoint rejection and bounded goal scope.
    # ------------------=
    def test_frozen_choice(self):
        graph,prior = fit_graph([('inflate','pump air','cut tube',1)])
        values = np.zeros(231)
        values[1] = 1
        native = SimpleNamespace(lex=SimpleNamespace(lookup=lambda table,w:None,words=[]))
        with tempfile.TemporaryDirectory(dir=Path(__file__).parent/'runs') as tmp:
            path = Path(tmp)/'checkpoint'
            blob = canonical(dict(format=1,bank=MODEL['bank'],model=MODEL['model'],graph=graph.export(),
                                  prior=prior,weights=values.tolist()))
            path.write_bytes(blob)
            pin = hashlib.sha256(blob).hexdigest()
            model,w = Actions.load(native,path,pin)
            path.write_bytes(blob+b' ')
            with self.assertRaises(ValueError):
                Actions.load(native,path,pin)
        for i in range(2):
            task = Goal('inflate',('pump air','cut tube')[::1-2*i],'solution')
            self.assertEqual(model.choose(task,w),i)
        self.assertIsNone(model.choose(Goal('inflate',('pump','pump'),'solution'),w))
        with self.assertRaises(ValueError):
            model.choose(Goal('inflate',('pump','cut'),'solution',forbidden=('pump',)),w)

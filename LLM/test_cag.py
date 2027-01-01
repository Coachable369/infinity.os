"""Behavioral probes for the research-only grounded reader."""
import unittest
from dataclasses import replace
import numpy as np
from cag import Frame,same_law


class Representation(unittest.TestCase):
    # ------------------------=
    # FUNC: test_roles
    # DESC: Preserve algebra across names and argument order without treating inverses as equivalent.
    # ------------------=
    def test_roles(self):
        a = Frame('relay',law='3*(u-v)',roles=('u','v'))
        b = Frame('timing',law='3*delay-3*offset',roles=('delay','offset'))
        self.assertTrue(same_law(a,b))
        self.assertFalse(same_law(a,replace(b,roles=b.roles[::-1])))
        self.assertEqual(a.encode().shape,(128,))
        np.testing.assert_array_equal(a.encode(),replace(a,provenance='report',confidence=.2).encode())
        self.assertAlmostEqual(np.linalg.norm(a.encode()),1,places=5)

    # ------------------------=
    # FUNC: test_bounds
    # DESC: Reject invalid quantities, singular denominators and executable inputs.
    # ------------------=
    def test_bounds(self):
        for law in ('1/(u-v)','u**v','u/0','u[1]','open(x)','u.y','min(u,v,bad=1)','v+'*100+'v'):
            with self.assertRaises(ValueError):
                Frame('case',law=law,roles=('u','v'))
        with self.assertRaises(ValueError):
            Frame('case',quantities=(('height',float('nan'),'m'),))

    # ------------------------=
    # FUNC: test_direction
    # DESC: Distinguish actors and evidence from the surface description.
    # ------------------=
    def test_direction(self):
        a = Frame('storm',properties=('wet',),ancestors=('event',),relations=(('rain','causes','flood'),))
        self.assertFalse(np.array_equal(a.encode(),replace(a,relations=(('flood','causes','rain'),)).encode()))


class Grounding(unittest.TestCase):
    # ------------------------=
    # FUNC: test_conditions
    # DESC: Reject contradictory observations, changed units and missing evidence regardless of affinity.
    # ------------------=
    def test_conditions(self):
        from cag_ground import match,status
        a = Frame('plate',requires=('solid',),excludes=('wet',),quantities=(('weight',4,'kg'),))
        self.assertEqual(status(a,('solid',)),'unknown')
        self.assertEqual(status(a,('wet','solid')),'inapplicable')
        self.assertEqual(status(a,('solid',),('solid',)),'conflict')
        self.assertEqual(match(None,a,replace(a,quantities=(('weight',4,'g'),)),('solid',),('wet',))[1],0)

    # ------------------------=
    # FUNC: test_validity
    # DESC: Distinguish correlation, unresolved conditions and explicit denials from established claims.
    # ------------------=
    def test_validity(self):
        from cag_ground import causal,isomorphic,decide
        self.assertEqual(causal('wind correlates with rain.'),'unknown')
        self.assertEqual(causal('pressure causes flow if open. open is absent.'),'unknown')
        self.assertEqual(causal('heat causes growth. heat does not cause growth.'),'conflict')
        self.assertTrue(isomorphic([(1,2),(3,2)],[(4,5),(6,5)]))
        self.assertFalse(isomorphic([(1,2),(3,2)],[(4,5),(5,6)]))
        self.assertEqual(decide('Which is larger? A) 73 B) 33'),0)

    # ------------------------=
    # FUNC: test_evidence
    # DESC: Check executable inspection, ambiguity, opposition and the readout integrity boundary.
    # ------------------=
    def test_evidence(self):
        from cag_ground import inspect_concept,load
        from cag_model import Model,ROOT
        with self.assertRaises(ValueError):
            Model(ROOT/'cag16.json','wrong')
        model = load()
        result = inspect_concept(model,'play')
        self.assertTrue(result['clarify'])
        self.assertEqual(len(result['channels']),128)
        self.assertEqual(model.compare('increase','decrease'),0)
        self.assertGreater(model.compare('automobile','car'),.5)


class Retrieval(unittest.TestCase):
    # ------------------------=
    # FUNC: test_ambiguous
    # DESC: Veto ambiguous cues, respect disambiguating context, preserve exact and default-off routes.
    # ------------------=
    def test_ambiguous(self):
        from cag_model import load
        from cag_route import GroundedIndex
        from dam import Store,RIGHTS
        from dam_learning import Learner,attest,observation
        import tempfile,secrets
        model = load()
        with tempfile.TemporaryDirectory() as root:
            store = Store(root,'test',secrets.token_bytes(32),RIGHTS)
            try:
                k = secrets.token_bytes(32)
                events = [observation('r:branch','s:'+str(i),'test','semantic',terms,True,'test'+str(i))
                          for i,terms in enumerate([('automobile',),('railcar',),('train','railcar')])]
                Learner(store,{'verified':k},lambda x,y:True).learn(0,events,attest(k,'test',0,events))
                idx = GroundedIndex(store,model)
                q = idx.query('test',('car',))
                self.assertFalse(q.biases('r:branch'))
                self.assertIsNotNone(q.clarify('r:branch'))
                self.assertEqual(set(idx.query('test',('train','railcar')).biases('r:branch')),{'s:2'})
                self.assertFalse(idx.query('test',('not','automobile')).biases('r:branch'))
                self.assertFalse(idx.query('other',('automobile',)).biases('r:branch'))
            finally:
                store.close()

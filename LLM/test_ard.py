"""Behavioral cases from the development grammar, disjoint from the sealed panels."""
import unittest
from ard import extract,Edge,encode


class Discovery(unittest.TestCase):
    # ------------------------=
    # FUNC: test_roles
    # DESC: Ensure indirect ancestry cannot certify immediate descent, even with a learned edge.
    # ------------------=
    def test_roles(self):
        from ard_reason import infer
        s = extract('Roy is a parent of Sal. Sal is a parent of Kit. Is Roy a parent of Kit?')
        self.assertIsNone(infer(s).value)
        s.edges.append(Edge('roy','parent','kit',provenance='composition'))
        self.assertIsNone(infer(s,False).value)
        self.assertTrue(infer(extract('Roy is a parent of Sal. Is Roy a parent of Sal?')).value)
        self.assertTrue(extract('They arrived before Eli.').gaps)
        self.assertTrue(extract('Clay is red. '*33).gaps)

    # ------------------------=
    # FUNC: test_ordinary
    # DESC: Bind ordinary noun mentions and quantity columns independently of the first surface order.
    # ------------------=
    def test_ordinary(self):
        from ard_reason import infer
        s = extract('The blue bowl is inside a locker. The locker is inside the barn. Is the blue bowl inside the barn?')
        self.assertTrue(infer(s).value)
        self.assertEqual(s.query.source,'blue_bowl')
        self.assertEqual(len(extract('Mac is above Liv and Liv is above Zoe.').edges),2)
        self.assertEqual(len(extract('Mac is above Liv, who is above Zoe.').edges),2)
        s = extract('10 pages from 5 leaves. 8 pages from 4 leaves. How many for 6 leaves?')
        self.assertEqual(s.samples,[(5,10),(4,8)])
        self.assertEqual(infer(s).value,12)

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

    # ------------------------=
    # FUNC: test_graph
    # DESC: Generalize over entity names and transitive order without extending correlation to causation.
    # ------------------=
    def test_graph(self):
        from ard_structure import paths,signature,frames
        a = extract('Elm is before Hill. Lake is after Hill.')
        b = extract('Sand is before Glass. Glass is before Jar.')
        self.assertEqual(signature(a),signature(b))
        self.assertEqual(len(paths(a)[0]['elm','before','lake']),2)
        self.assertEqual(len(frames(b)),2)
        self.assertNotIn(('flame','causes','mist'),paths(extract('Flame causes Ash. Ash causes Mist.'))[0])

    # ------------------------=
    # FUNC: test_induction
    # DESC: Require multiple predictions from sparse evidence and reject a contradictory duplicate observation.
    # ------------------=
    def test_induction(self):
        from ard_structure import hypotheses,library
        self.assertLessEqual(len(library(2)),8192)
        self.assertTrue(hypotheses([(2,3,6),(3,4,12),(6,1,6)]))
        self.assertFalse(hypotheses([(2,3,6),(2,3,7)]))
        self.assertGreater(len({l.predict((6,5)) for l in hypotheses([(2,2,4)])}),1)

    # ------------------------=
    # FUNC: test_simulation
    # DESC: Test rival predictions, a discriminating input and a resolved observation.
    # ------------------=
    def test_simulation(self):
        from ard_reason import infer,simulate,choose
        s = extract('2 taps and 2 pipes gave 4 litres. What about 5 taps and 3 pipes?')
        v = infer(s)
        self.assertIsNone(v.value)
        self.assertTrue(v.stats['probe'])
        s.samples.extend([(3,4,12),(5,6,30)])
        self.assertEqual(infer(s).value,15)
        self.assertEqual(simulate(s,inputs=(3,3)).value,9)
        self.assertEqual(s.probe,(5,3))
        self.assertEqual(choose('',('7','9'),v),0)

    # ------------------------=
    # FUNC: test_revise
    # DESC: A counterfactual can enable a blocked edge. Conflicting claims must never establish causation.
    # ------------------=
    def test_revise(self):
        from ard_reason import infer,simulate
        s = extract('Heat causes Steam if Water is present. Water is absent. Does Heat cause Steam?')
        self.assertIsNone(infer(s).value)
        self.assertTrue(simulate(s,{'water':True}).value)
        self.assertFalse(s.facts['water'])
        self.assertEqual(infer(extract('Heat causes Steam. Heat never causes Steam. Does Heat cause Steam?')).state,'conflict')


class ExperienceTest(unittest.TestCase):
    # ------------------------=
    # FUNC: test_signed
    # DESC: Verify cross-object reuse, refusal of forged feedback, profile isolation, counterexamples and rollback.
    # ------------------=
    def test_signed(self):
        import secrets,tempfile
        from ard import literal
        from ard_memory import Experience,propose
        from dam import Store,RIGHTS
        from dam_learning import Learner,attest
        with tempfile.TemporaryDirectory() as root:
            key,material = secrets.token_bytes(32),secrets.token_bytes(32)
            db = Store(root,'dev',material,RIGHTS)
            other = Store(root,'other',material,RIGHTS)
            try:
                learner = Learner(db,{'verified':key},lambda a,b:len(b)<10)
                row = [propose('precedes','before',True,'fixture')]
                with self.assertRaises(PermissionError):
                    learner.learn(0,row,'0'*64)
                learner.learn(0,row,attest(key,'dev',0,row))
                self.assertFalse(Experience(other,literal)('precedes'))
                db.close()
                db = Store(root,'dev',material,RIGHTS)
                learner = Learner(db,{'verified':key},lambda a,b:len(b)<10)
                rank = Experience(db,literal)
                self.assertEqual(extract('Mars precedes Pluto.',rank).edges[0].kind,'before')
                self.assertFalse(Experience(db,literal,'alternative')('precedes'))
                event = [propose('precedes','before',False,'revision')]
                learner.learn(1,event,attest(key,'dev',1,event))
                with self.assertRaises(ValueError):
                    rank('precedes')
                self.assertFalse(Experience(db,literal)('precedes'))
                learner.rollback(2,1)
                self.assertEqual(Experience(db,literal)('precedes')[0][0],'before')
            finally:
                db.close()
                other.close()


class Alignment(unittest.TestCase):
    # ------------------------=
    # FUNC: test_learning
    # DESC: Verify actual local fitting on the development curriculum, typed inference and corrupted artifact refusal.
    # ------------------=
    def test_learning(self):
        import tempfile,sys
        from pathlib import Path
        from ard_reader import explore,Projection
        from versions import ROOT
        sys.path.insert(0,str(ROOT/'bench'))
        from qa17_train import train,digest
        with tempfile.TemporaryDirectory() as d:
            train(Path(d))
            path = Path(d)/'projection.bin'
            model = Projection(path,digest(path))
            result = explore('Maple precedes Pine. Pine precedes Ash. Is Maple before Ash?',model)
            self.assertTrue(result['verdict']['value'])
            self.assertEqual(len(result['verdict']['evidence']),2)
            pin = digest(path)
            path.write_bytes(b'')
            with self.assertRaises(ValueError):
                Projection(path,pin)

    # ------------------------=
    # FUNC: test_frozen
    # DESC: Exercise an actual signed startup profile and ensure detach invalidates an already bound query.
    # ------------------=
    def test_frozen(self):
        from reader_release import resolve,load
        from cag_model import load as concepts
        from cag_route import Reader
        from acf.engine import Goal
        folder,entry = resolve()
        base = load(folder/'training.json',entry['profile'])
        try:
            reader = Reader(base,concepts(),semantic=True)
            a = reader.activate(Goal('finish before start',('start','finish'),'analogy','relations'))
            self.assertLessEqual(a.stats['cycles'],8)
            bound = reader.index.query('tools',('sample',))
            base.index.store = None
            with self.assertRaises(PermissionError):
                bound.biases('c:sample')
        finally:
            base.close()

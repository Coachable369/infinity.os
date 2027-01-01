"""Behavioral checks on the experimental language path."""
import unittest,tempfile,secrets
from dam import Store,RIGHTS
from dam_learning import Learner,attest
from ali_vocab import Vocabulary,proposal,variants,nouns

class VocabularyTests(unittest.TestCase):
    # ------------------------=
    # FUNC: test_lifetime
    # DESC: Verify proofs, inflections, namespaces, revocation and stale journal rejection.
    # ------------------=
    def test_lifetime(self):
        with tempfile.TemporaryDirectory() as root:
            secret,key=secrets.token_bytes(32),secrets.token_bytes(32)
            db=Store(root,'test',secret,RIGHTS)
            self.addCleanup(db.close)
            learner=Learner(db,{'verified':key},lambda a,b:len(b)<5)
            v=Vocabulary(db)
            self.assertFalse(v.inspect('tarnin','feeds').verified)
            events=[proposal('tarnin','feeds','first'),proposal('tarnin','above','other','motion')]
            with self.assertRaises(PermissionError):
                learner.learn(0,events,'invalid')
            learner.learn(0,events,attest(key,'test',0,events))
            with self.assertRaises(ValueError):
                v.resolve('tarnin')
            self.assertEqual(Vocabulary(db,'motion').resolve('tarnin').concept,'above')
            db.close()
            db=Store(root,'test',secret,RIGHTS)
            self.addCleanup(db.close)
            self.assertEqual(Vocabulary(db).resolve('tarnins').concept,'feeds')
            neg=[proposal('tarnin','feeds','invalidated',success=False)]
            learner=Learner(db,{'verified':key},lambda a,b:True)
            learner.learn(1,neg,attest(key,'test',1,neg))
            self.assertFalse(Vocabulary(db).resolve('tarnin').verified)
            learner.rollback(2,1)
            self.assertTrue(Vocabulary(db).resolve('tarnin').verified)

    # ------------------------=
    # FUNC: test_morphology
    # DESC: Check changes in inflection and independent lexical noun classes.
    # ------------------=
    def test_morphology(self):
        self.assertIn('carry',variants('carries'))
        self.assertIn('spin',variants('spinning'))
        self.assertEqual(nouns()['teacher'],1)
        self.assertEqual(nouns()['hammer'],2)

class BindingTests(unittest.TestCase):
    # ------------------------=
    # FUNC: test_axes
    # DESC: Preserve dimension, role reversal, passives, polarity and missing links.
    # ------------------=
    def test_axes(self):
        from ali_language import Language
        from nsg import models
        engine=Language(models())
        for q,y in [('Dan is faster than Joe. Joe is faster than Liv. Is Liv faster than Dan?',False),
                    ('Dan is slower than Joe. Is Joe faster than Dan?',True),
                    ('Dan is slower than Joe. Is Joe above Dan?',None),
                    ('Dan is powered by Joe. Does Joe power Dan?',True),
                    ('Dan is not above Joe. Is Dan above Joe?',False),
                    ('Dan is above Joe. Joe is faster than Liv. Is Dan faster than Liv?',None)]:
            with self.subTest(q=q):
                self.assertIs(engine.verdict(q).value,y)

class ContextTests(unittest.TestCase):
    # ------------------------=
    # FUNC: test_topic
    # DESC: Revisit a topic after an unrelated claim and explicitly reject a competing antecedent.
    # ------------------=
    def test_topic(self):
        from ali_language import Language,Session
        from nsg_reader import SemanticReader,models
        pair=models()
        r=SemanticReader(None,pair)
        r.lang=Language(pair)
        session=Session(r)
        session.turn('Ada is a surgeon. Ben is a bicycle.')
        d,v,_=session.turn('She opened Dan. Did Ada open Dan?')
        self.assertEqual(d.refs,[('she','ada')])
        session.select('transport')
        session.turn('Ruth is faster than Nick.')
        session.select('default')
        self.assertIs(session.turn('Is Ruth faster than Nick?')[1].value,None)
        self.assertTrue(session.turn('Did Ada open Dan?')[1].value)
        self.assertTrue(session.turn('Jo is a lawyer. She opened Dan.')[0].unresolved)

    # ------------------------=
    # FUNC: test_context
    # DESC: Validate coordination, nested clauses, contradiction and precondition handling.
    # ------------------=
    def test_context(self):
        from ali_language import Language
        from nsg import models
        r=Language(models())
        for q,y in [('Tina and Greg are above Liu. Is Greg above Liu?',True),
                    ('Ron, who feeds Asa, is faster than Leo. Is Leo faster than Ron?',False),
                    ('Ron is above Leo. Ron is below Leo. Is Leo above Ron?',None),
                    ('If Zoe is active, Lea feeds Neil. Does Lea feed Neil?',None),
                    ('Zoe is active. If Zoe is active, Lea feeds Neil. Does Lea feed Neil?',True)]:
            with self.subTest(q=q):
                self.assertIs(r.verdict(q).value,y)

class DispatchTests(unittest.TestCase):
    # ------------------------=
    # FUNC: test_dispatch
    # DESC: Check decisions and telemetry through the same interface as the CLI.
    # ------------------=
    def test_dispatch(self):
        from ali_reader import Runtime,open_reader,models
        from reader_dispatch import check_workers
        check_workers()
        r=Runtime(open_reader(),models())
        self.addCleanup(r.close)
        self.assertTrue(r.respond('/compare quick fast')['shared'])
        self.assertFalse(r.respond('/sense limbine means faster')['meaning']['verified'])
        r.respond('Al is faster than Jon.')
        v=r.respond('Is Jon faster than Al?')
        self.assertIs(v['value'],False)
        self.assertTrue(v['specialists'])
        r.respond('/reset')
        self.assertNotIn('value',r.respond('Is Jon faster than Al?'))
        self.assertFalse(r.decide('42')[2]['called'])
        self.assertFalse(r.decide('w '*5000)[2]['called'])

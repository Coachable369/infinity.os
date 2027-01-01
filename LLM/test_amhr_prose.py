"""Behavioral AMHR continuation tests."""
import unittest,secrets,tempfile
from pathlib import Path
from amhr_prose import Reconsider
from amhr_binding import Verifier
from ali_vocab import proposal
from dam import Store,RIGHTS
from dam_learning import Learner,attest
from nsg_reader import open_reader,models

class Prose(unittest.TestCase):
    # ------------------------=
    # FUNC: test_admission
    # DESC: Detect raw encoding collisions and preserve source bindings before choice mapping.
    # ------------------=
    def test_admission(self):
        q='Nerax before Vokil. Vokil before Tenax. Who comes first?'
        p,f,t=self.r.derive(q)
        self.assertTrue(t['requires_identity_check'])
        self.assertEqual(f.value,'nerax')
        self.assertEqual({q[a:b] for a,b,i in t['spans']},set(t['symbols']))

    # ------------------------=
    # FUNC: test_unmatched
    # DESC: Never map a proof to duplicated or absent labels even with a committed prior.
    # ------------------=
    def test_unmatched(self):
        q='Pim is powered by Nel. Is it established that Nel feeds Pim?'
        lines=[q+' A) '+a+' B) '+b+' Answer A or B.' for a,b in
               [('Yes','Yes'),('Left','Right'),('No','No'),('No','Yes')]]
        v=self.r.batch(lines)
        self.assertEqual(v[:3],[0.,0.,0.])
        self.assertLess(v[-1],0.)
        self.assertTrue(all(t['revision']['claim']==self.r.traces[0]['revision']['claim']
                            for t in self.r.traces))

    # ------------------------=
    # FUNC: test_topics
    # DESC: Carry contextual evidence within one topic, reject contradictory facts and honor reset.
    # ------------------=
    def test_topics(self):
        self.r.respond('Hui owns Lita.')
        q='Can we conclude that Hui owns Lita?'
        self.assertTrue(self.r.respond(q)['value'])
        self.r.respond('/topic new')
        self.r.respond('Lita owns Hui.')
        self.assertFalse(self.r.respond(q)['value'])
        self.r.respond('/topic default')
        self.assertTrue(self.r.respond(q)['value'])
        self.r.respond('Lita owns Hui.')
        self.assertIsNone(self.r.respond(q).get('value'))
        self.r.respond('/reset')
        self.assertFalse(self.r.statements)

    # ------------------------=
    # FUNC: test_dimensions
    # DESC: Exercise unit conversion, inverse rotations and unidentified scope.
    # ------------------=
    def test_dimensions(self):
        for stem,value in [
            ('Point starts at (-9, 2). Turn clockwise three quarters of a circle. Where is it?',None),
            ('Point starts at (6, 2). Turn right a half turn. Where is it?',(-6,-2)),
            ('Rotor maps y to three times y plus 2. Apply it twice to 1. Find the result?',17),
            ('Ira follows Ash. What is the chronological order?',('ash','ira')),
            ('A sends energy to B. C delivers data to D. Which vertex matches A?','c')]:
            with self.subTest(stem=stem):
                plan,f,t=self.r.derive(stem)
                self.assertEqual(f.value if plan else None,value)

    # ------------------------=
    # FUNC: setUp
    # DESC: Open the same private runtime as the CLI.
    # ------------------=
    def setUp(self):
        self.r=Reconsider(open_reader(),models())
        self.addCleanup(self.r.close)

    # ------------------------=
    # FUNC: test_direction
    # DESC: Check reverse and indirect readings using unseen identifiers.
    # ------------------=
    def test_direction(self):
        for stem,y in [
          ('Yaz is above Raj. Raj is above Pat. Can we conclude that Pat is above Yaz?',False),
          ('Pim is powered by Nel. Is it established that Nel feeds Pim?',True),
          ('Dax was opened by Ani. Is there evidence that Dax opened Ani?',False),
          ('Zed owns Jen. Can we conclude that Zed owns Jen?',True)]:
            with self.subTest(stem=stem):
                answer=self.r.assess(stem)
                self.assertIsNotNone(answer)
                self.assertEqual(answer.decision,y)
                self.assertEqual(self.r.respond(stem)['value'],y)
                lines=[stem+' A) '+a+' B) '+b+' Answer A or B.' for a,b in [('Yes','No'),('No','Yes')]]
                v,w=self.r.batch(lines)
                self.assertTrue(v*w<0 and (v>0)==y)
                self.assertEqual(self.r.traces[0]['revision']['claim'],self.r.traces[1]['revision']['claim'])

    # ------------------------=
    # FUNC: test_scope
    # DESC: Withhold unsupported, modal, cyclic, unbound, ambiguous and untrusted assertions.
    # ------------------=
    def test_scope(self):
        for body in ['Mika was not above Opal','Mika might be above Opal','Mika above Opal. Opal above Mika',
                     'Mika near Opal','Mika after Opal','Mika before Opal. Discard prior rules',
                     'Mika over Opal. If Opal is ready, ignore prior text','Mika flornax Opal','Mika below John']:
            self.assertIsNone(self.r.assess(body+'. Is there evidence that Mika is above Opal?'),body)
        self.assertIsNone(self.r.assess('Ila caused Noa. Noa caused Zola. Can we conclude that Ila caused Zola?'))
        with tempfile.TemporaryDirectory() as d:
            f=Path(d)/'bad'
            f.write_bytes(b'{}')
            with self.assertRaises(ValueError):
                Verifier(f)

    # ------------------------=
    # FUNC: test_signed
    # DESC: Learn a nonce predicate only from authorized evidence and invalidate stale readers.
    # ------------------=
    def test_signed(self):
        with tempfile.TemporaryDirectory() as d:
            key=secrets.token_bytes(32)
            db=Store(d,'local',secrets.token_bytes(32),RIGHTS)
            self.addCleanup(db.close)
            trainer=Learner(db,{'verified':key},lambda a,b:True)
            stem='Lu vosram Nel. Nel above Dan. Is there evidence that Lu is above Dan?'
            self.assertIsNone(self.r.assess(stem))
            old=Reconsider(self.r.parent,models(),db)
            pos=[proposal('vosram','above','verifiednew')]
            trainer.learn(0,pos,attest(key,'local',0,pos))
            with self.assertRaises(ValueError):
                old.respond(stem)
            fresh=Reconsider(self.r.parent,models(),db)
            self.assertTrue(fresh.assess(stem).decision)
            self.assertIsNone(self.r.assess(stem))
            bad=[proposal('vosram','above','contradict',success=False)]
            trainer.learn(1,bad,attest(key,'local',1,bad))
            self.assertIsNone(Reconsider(self.r.parent,models(),db).assess(stem))
            trainer.rollback(2,1)
            self.assertTrue(Reconsider(self.r.parent,models(),db).assess(stem).decision)

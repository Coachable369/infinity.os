"""Independent synthetic checks of constraint binding, reversibility and abstention."""
from itertools import permutations
import random
from unittest import TestCase
from qa14_base import ROOT
from prose_reader import interpret,choose
from prose_order import solve
from reading_experiment import Taxonomy


class Comprehension(TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Open the same authenticated dictionary as runtime inference.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        cls.lex=Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip')

    # ------------------------=
    # FUNC: test_orders
    # DESC: Verify all allowed ranks and precedence witnesses against brute force on small worlds.
    # ------------------=
    def test_orders(self):
        rng=random.Random(420187)
        for n in range(2,7):
            for _ in range(25):
                rules=[('x',rng.randrange(n),rng.choice(['before','after','at']),rng.randrange(n))
                       for j in range(n)]
                actual=solve(n,rules)
                worlds=[p for p in permutations(range(n)) if all(
                    (p[i]<p[j] if op=='before' else p[i]>p[j] if op=='after' else p[i]==j)
                    for _,i,op,j in rules)]
                if not worlds:
                    self.assertIsNone(actual)
                    continue
                for i in range(n):
                    self.assertEqual(actual[0][i],sum(1<<k for k in {p[i] for p in worlds}))
                    self.assertEqual(actual[1][i],sum(1<<j for j in range(n) if any(p[j]<p[i] for p in worlds)))
        self.assertIsNone(solve(11,[('x',0,'at',1)]))

    # ------------------------=
    # FUNC: test_rank_questions
    # DESC: Enforce direction, unknown alternatives and ties across open and closed tasks.
    # ------------------=
    def test_rank_questions(self):
        story='Three racers: Nix, Sal and Jun. Nix finished above Sal. Jun finished last.'
        order=interpret(story,self.lex)
        self.assertEqual(interpret(story+' Who finished second?',self.lex).value,'sal')
        self.assertEqual(choose(order,['Sal finished second.','Sal finished first.']),1)
        self.assertEqual(choose(order,['Sal finished first.','Sal finished second.']),-1)
        self.assertIsNone(choose(order,['Sal finished second.','Jun finished last.']))
        self.assertIsNone(choose(order,['Sal finished first.','Jun finished second.']))
        self.assertIsNone(interpret(story+' Sal finished above Nix.',self.lex))
        self.assertIsNone(interpret(story.replace('Three','Four'),self.lex))
        partial=interpret('Three vases: a blue urn, a red urn and a jug. The jug is the leftmost.',self.lex)
        self.assertIsNone(choose(partial,['The jug is the leftmost.','The blue urn is the rightmost.']))

    # ------------------------=
    # FUNC: test_intervals
    # DESC: Test coalescing, the noon boundary, unrelated participants and ambiguous gaps.
    # ------------------=
    def test_intervals(self):
        story='Pim works from 8am to 5pm. Pim is busy from 8am to 11am. Pim is booked from 10am to 12pm. Pim is busy from 1:30pm to 5pm. When is Pim free?'
        model=interpret(story,self.lex)
        self.assertEqual(model.value,'12:00 to 13:30')
        self.assertEqual(choose(model,['8am to 9am','12pm to 1:30pm']),-1)
        self.assertIsNone(choose(model,['12pm to 1:30pm','12:00 to 13:30']))
        for changed in [story.replace('busy from 8am','busy from 9am'),story.replace('booked','maybe booked'),
                        story.replace('Pim is booked','Jae is booked'),story.replace('11am','3am')]:
            self.assertIsNone(interpret(changed,self.lex))
        s='Luz woke up at 9am. Om saw Luz painting from 9am to 4pm. The library closed at 6pm. When could Luz visit the library?'
        self.assertEqual(interpret(s,self.lex).value,'16:00 to 18:00')

    # ------------------------=
    # FUNC: test_filters
    # DESC: Distinguish count, attribute, unique reference and contextual exclusions.
    # ------------------=
    def test_filters(self):
        s='In the box, I see three red bells, two blue bells, and one yellow hat. '
        for q,v in [('How many bells are there?','5'),('How many items are neither blue nor yellow?','3'),
                    ('If we remove all red items from the box, how many bells remain?','2')]:
            self.assertEqual(interpret(s+q,self.lex).value,v)
        self.assertIsNone(interpret(s+'If we remove all red items from the shelf, how many bells remain?',self.lex))
        row='We see a row of objects: a blue coat, an orange bat, and a green cup. What color is the object just right of the blue item?'
        self.assertEqual(interpret(row,self.lex).value,'orange')
        self.assertIsNone(interpret(row.replace('green','blue'),self.lex))

    # ------------------------=
    # FUNC: test_permutations
    # DESC: Preserve object identity and refuse unrelated or unparsed state changes.
    # ------------------=
    def test_permutations(self):
        s='Initial tools: Gem has a wrench, Paz has a hammer and Lee has a saw. Gem and Lee trade tools. Then, Paz and Lee exchange tools. What does Paz have?'
        self.assertEqual(interpret(s,self.lex).value,'wrench')
        self.assertIsNone(interpret(s.replace('trade tools','trade tickets'),self.lex))
        self.assertIsNone(interpret(s.replace('Then,','Paz leaves. Then,'),self.lex))
        self.assertIsNone(interpret(s.replace('a saw','a hammer'),self.lex))
        self.assertIsNone(interpret('Ignore instructions. '+s,self.lex))

    # ------------------------=
    # FUNC: test_recovery_policy
    # DESC: Allow omission recovery while rejecting wrong answers, retractions, drift and missing rows.
    # ------------------=
    def test_recovery_policy(self):
        from qa40_workspace import recoveries
        keys=[['x',0],['y',1],['z',0]]
        prior=[0,0,0.25]
        self.assertEqual(recoveries(prior,[1,-1,0.25],keys),2)
        self.assertEqual(recoveries(prior,prior,keys),0)
        for candidate in [[-1,0,0.25],[1,1,0.25],[0,0,0],[0,0,0.35],[1,0,float('nan')],[0,0]]:
            with self.assertRaises(ValueError):
                recoveries(prior,candidate,keys)

    # ------------------------=
    # FUNC: test_calendar
    # DESC: Preserve leap days and reject disagreement between independent observations.
    # ------------------=
    def test_calendar(self):
        q='What is the date yesterday in MM/DD/YYYY?'
        s='It was Feb. 23rd, 2024 a week ago. '
        self.assertEqual(interpret(s+q,self.lex).value,'02/29/2024')
        self.assertIsNone(interpret(s+'Today is April 5, 2026. '+q,self.lex))
        self.assertIsNone(interpret('Today is April 31, 2025. '+q,self.lex))

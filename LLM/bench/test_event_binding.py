"""Independent, invented event stories with adversarial changes and role reversals."""
from unittest import TestCase
from qa14_base import ROOT
from event_binding import event_answer, transfer_roles
from story_induction import Projection


# ------------------------=
# FUNC: answer
# DESC: Query one local history without showing the model any alternatives.
# ------------------=
def answer(text):
    proof=event_answer(text,frozenset(('handed','gave','passed')))
    return proof.value if proof else None


class Binding(TestCase):
    # ------------------------=
    # FUNC: test_training_views
    # DESC: Require diverse, compatible observations of a new predicate in both positions.
    # ------------------=
    def test_training_views(self):
        left=Projection((('what','did',1,'give','to',2),(1,'zorped','the',0,'to',2)),7,5)
        right=Projection((('who','did',1,'give','the',2,'to'),(1,'zorped','the',2,'to',0)),8,5)
        self.assertFalse(transfer_roles([left,left]))
        self.assertFalse(transfer_roles([left,Projection(right.clauses,8,1)]))
        verbs=transfer_roles([left,right])
        self.assertEqual(event_answer('Fox has a vial. Fox zorped the vial to Wyn. Who holds the vial?',verbs).value,'wyn')

    # ------------------------=
    # FUNC: test_passive_and_active
    # DESC: Preserve roles in paraphrases, including distinct placements of the recipient.
    # ------------------=
    def test_passive_and_active(self):
        for text in ['Pax gave the silver pin to Omi','Pax handed Omi the silver pin',
                     'Omi received the silver pin from Pax','The silver pin was passed to Omi by Pax',
                     'Omi was given the silver pin by Pax']:
            story='Pax holds a silver pin. '+text+'. '
            self.assertEqual(answer(story+'Who holds the silver pin?'),'omi',text)
            self.assertEqual(answer(story+'Who gave the silver pin to Omi?'),'pax')
            self.assertIsNone(answer(story+'Who gave the silver pin to Pax?'))

    # ------------------------=
    # FUNC: test_handoff
    # DESC: Bind an anaphor only to the last transferred object and keep past states addressable.
    # ------------------=
    def test_handoff(self):
        story='Mae has a folio. Ira received the folio from Mae. Ira passed it to Kai. '
        self.assertEqual(answer(story+'Who had the folio immediately before Kai?'),'ira')
        self.assertEqual(answer(story+'Who holds the folio?'),'kai')
        self.assertEqual(answer(story+'After the first transfer, who holds the folio?'),'ira')
        self.assertIsNone(answer(story+'Who received the folio?'))
        self.assertIsNone(answer(story+'After the first swap, who holds the folio?'))

    # ------------------------=
    # FUNC: test_swaps
    # DESC: Query a middle snapshot and reverse a paired assignment without label matching.
    # ------------------=
    def test_swaps(self):
        s='Ori is paired with Pax, Uma is paired with Tae, and Jem is paired with Yen. Ori and Uma switch partners. Then Jem and Uma swap partners. '
        self.assertEqual(answer(s+'Who is paired with Pax?'),'jem')
        self.assertEqual(answer(s+'After the first exchange, who is Uma paired with?'),'pax')
        self.assertEqual(answer(s+"At the end, Uma's partner is"),'yen')
        self.assertIsNone(answer(s+'Who holds Pax?'))

    # ------------------------=
    # FUNC: test_group
    # DESC: Require the declared member set and object class to agree with actual assignments.
    # ------------------=
    def test_group(self):
        s='Rio, Tal, and Uli are each holding a shard. Rio holds a blue shard, Tal holds a red shard, and Uli holds a white shard. Tal trades shards with Uli. What does Uli hold?'
        self.assertEqual(answer(s),'red shard')
        self.assertIsNone(answer(s.replace('and Uli are','and Fox are')))
        self.assertIsNone(answer(s.replace('a shard.','a badge.')))

    # ------------------------=
    # FUNC: test_ambiguous
    # DESC: Do not accept contradictions, missing premises or ambiguous object identity.
    # ------------------=
    def test_ambiguous(self):
        s='Kai has a coin. Liv holds a lid. '
        for sentence in ('Liv gave the coin to Ori','Kai gives Liv instructions','Kai gave it to Liv',
                         'Kai gave it to Rue','Liv was given the coin by Kai','Kai and KAI swap',
                         'Roy may have taken the coin. Kai and Liv swap','Kai and Liv swap gems',
                         'Kai and Liv swap. They split the coin','Second, Kai and Liv swap'):
            self.assertIsNone(answer(s+sentence+'. Who holds the coin?'),sentence)
        self.assertIsNone(answer(s.replace('a lid','a coin')+'Kai and Liv trade. Who holds the coin?'))
        self.assertIsNone(answer(s+'Kai and Liv swap. '*30+'Who holds the coin?'))

    # ------------------------=
    # FUNC: test_ordered_reference
    # DESC: Apply inverse axes, exact ordinal positions and contextual references.
    # ------------------=
    def test_ordered_reference(self):
        from ordered_scene import ordered_scene
        from reading_experiment import Taxonomy
        taxonomy=Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip')
        s='From right to left: a green lamp, a red pen and a blue mug. '
        self.assertEqual(ordered_scene(s+'What color is the object immediately left of the lamp?',taxonomy).value,'red')
        self.assertEqual(ordered_scene(s+'What is the first item from the left?',taxonomy).value,'blue mug')
        self.assertEqual(ordered_scene(s+'How many items are to the right of the mug?',taxonomy).value,'2')
        self.assertEqual(ordered_scene(s+'What is between the lamp and the mug?',taxonomy).value,'red pen')
        self.assertIsNone(ordered_scene(s+'What is left of the lamp?',taxonomy))
        self.assertIsNone(ordered_scene(s+'What is immediately behind the mug?',taxonomy))
        self.assertIsNone(ordered_scene(s.replace('red pen','red lamp')+'What is directly left of the lamp?',taxonomy))
        self.assertIsNone(ordered_scene(s+'Remove the pen. What is directly left of the lamp?',taxonomy))

    # ------------------------=
    # FUNC: test_ordered_names
    # DESC: Check relative order and axis mismatch using unfamiliar symbols.
    # ------------------=
    def test_ordered_names(self):
        from ordered_scene import ordered_scene
        s='From front to back, Jix, Ves and Tal. '
        self.assertEqual(ordered_scene(s+'Who is immediately behind Ves?',None).value,'tal')
        self.assertIsNone(ordered_scene(s+'Who is first from the right?',None))
        self.assertIsNone(ordered_scene(s+'Who is behind Jix?',None))
        self.assertIsNone(ordered_scene('If arranged from left to right: Jix, Ves and Tal. Who is immediately left of Ves?',None))
        s='The items are arranged from left to right as follows: a lock, a clip and a box. '
        self.assertEqual(ordered_scene(s+'What is directly right of the clip?',None).value,'box')

    # ------------------------=
    # FUNC: test_custody
    # DESC: Preserve event evidence through unrelated movement, release and multiple holdings.
    # ------------------=
    def test_custody(self):
        from event_binding import custody
        verbs=frozenset(('handed','gave','passed'))
        s='Cleo grabbed a coin there. Cleo picked up the pearl. Cleo gave the coin to Sef. Sef left the coin. Cleo moved to the lake. '
        for q,v in [('Who did Cleo give the coin to?','sef'),('What did Cleo give to Sef?','coin'),
                    ('Who holds the pearl?','cleo'),('Who received the coin?','sef')]:
            self.assertEqual(custody(s+q,verbs,[]).value,v)
        self.assertIsNone(custody(s+'Who holds the coin?',verbs,[]))
        self.assertIsNone(custody(s+'Cleo gave the coin to Ky. Who received the coin?',verbs,[]))
        self.assertIsNone(custody(s+'Cleo disappeared. Who received the coin?',verbs,[]))
        self.assertIsNone(custody(s+'Who received the coin?',frozenset(),[]))
        self.assertEqual(custody('Omi handed a seal to El. Who received the seal?',verbs,[]).value,'el')
        issues=[]
        self.assertIsNone(custody(s+'Cleo handed the pearl to Sef. What did Cleo give to Sef?',verbs,issues))
        self.assertEqual(len(issues),1)

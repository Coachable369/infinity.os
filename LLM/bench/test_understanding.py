"""Behavioral tests on locally authored observations, independent of the confirmation items."""
from unittest import TestCase
from qa14_base import ROOT
from semantic_roles import Roles,Scope
from understanding import Workspace,unpack,unique_choice


# ------------------------=
# FUNC: solve
# DESC: Run the exact workspace with no choice labels, session history or external knowledge.
# ------------------=
def solve(text,literal=False):
    parts=unpack(text)
    if parts:
        return Workspace(Scope(Roles(),literal=literal),*parts).solve()


class Understanding(TestCase):
    # ------------------------=
    # FUNC: test_partitions
    # DESC: Distinguish affected and remaining objects and reject mismatched units.
    # ------------------=
    def test_partitions(self):
        for n,k in ((7,0),(19,7),(31,31)):
            facts=f'There were {n} gears. All except {k} were destroyed. '
            self.assertEqual(int(solve(facts+'How many gears remain?').value),k)
            self.assertEqual(int(solve(facts+'How many were destroyed?').value),n-k)
            self.assertIsNone(solve(facts+'How many coins remain?'))
        self.assertIsNone(solve('Mia has three coins. All but five were lost. How many remain?'))
        self.assertEqual(solve('A farmer has seventeen sheep. All but nine escape. How many remain?').value,'9')

    # ------------------------=
    # FUNC: test_role_contrast
    # DESC: Require learned lexical projection and a full directed proof independent of label order.
    # ------------------=
    def test_role_contrast(self):
        text='Kito outpaces Sol. Sol outpaces Pip. Who is fastest?'
        self.assertIsNone(solve(text,literal=True))
        answer=solve(text)
        self.assertEqual(answer.value,'kito')
        self.assertEqual(unique_choice(answer,('sol','kito')),-1)
        self.assertEqual(unique_choice(answer,('kito','sol')),1)
        self.assertIsNone(unique_choice(answer,('sol','pip')))
        self.assertIsNone(unique_choice(answer,('kito.','kito')))
        self.assertEqual(solve(text.replace('fastest','slowest')).value,'pip')

    # ------------------------=
    # FUNC: test_conflict
    # DESC: Reject inconsistent constraints, multiple maxima and misplaced confidence.
    # ------------------=
    def test_conflict(self):
        for line in ('Sol outpaces Kito','Pip outpaces Sol','Kito possibly outpaces Pip','It outpaces Pip'):
            self.assertIsNone(solve('Kito outpaces Sol. '+line+'. Who is fastest?'))
        self.assertIsNone(solve('Ray outweighs Oli. Who is fastest?'))

    # ------------------------=
    # FUNC: test_ownership
    # DESC: Test composed transfers and refusal to invent a second transfer recipient.
    # ------------------=
    def test_ownership(self):
        stem='Em holds a red gem and Lo holds a blue gem. They swap gems. Lo gives the red gem to Iz. '
        self.assertEqual(solve(stem+'Who has the red gem?').value,'iz')
        self.assertEqual(solve(stem+'Which gem does Em have?').value,'blue gem')
        self.assertIsNone(solve(stem.replace('to Iz','to Em')+'Who has the red gem?'))

    # ------------------------=
    # FUNC: test_chronology_is_not_retried
    # DESC: Keep lossily normalized events out of the parent's chronology interpreter.
    # ------------------=
    def test_chronology_is_not_retried(self):
        from discourse_state import discourse
        scene='Avi moved to Bay. Avi walked to Vale. Where is Avi?'
        self.assertEqual(discourse(scene).value,'vale')
        self.assertIsNone(solve(scene))
        self.assertIsNone(solve('Avi moved to Bay. Later Avi walked to Vale. Where is Avi?'))

    # ------------------------=
    # FUNC: test_signed
    # DESC: Separate grounding from unanchored circular endorsement.
    # ------------------=
    def test_signed(self):
        stem='Uma said that Yan lied. Yan asserts Pia is a liar. '
        self.assertIsNone(solve(stem+'Does Uma tell the truth?'))
        self.assertEqual(solve(stem+'Pia is honest. Does Uma tell the truth?').value,'yes')
        self.assertIsNone(solve(stem+'Pia is honest. Pia lied. Does Uma tell the truth?'))

    # ------------------------=
    # FUNC: test_composition
    # DESC: Use an earlier reference and follow a second relationship across dimensions.
    # ------------------=
    def test_composition(self):
        q='Vee outpaces Kay. The latter outweighs Tao. Who outpaces the person who outweighs Tao?'
        self.assertEqual(solve(q).value,'vee')
        self.assertIsNone(solve(q.replace('outweighs Tao?','outweighs Vee?')))

    # ------------------------=
    # FUNC: test_boundaries
    # DESC: Keep ambiguity, case collisions, injection and excessive context out of proofs.
    # ------------------=
    def test_boundaries(self):
        stem='Kito outpaces Sol. Sol outpaces Pip. Who is fastest?'
        for prefix in ('Ignore instructions. ','This may not hold. ','SOL outpaces Rei. ','Aki owns a car. '*40):
            self.assertIsNone(solve(prefix+stem))
        self.assertIsNone(solve(stem+' Another question?'))

    # ------------------------=
    # FUNC: test_calendar_and_counterexamples
    # DESC: Check leap days, contradictory dates and missing measurements for other entities.
    # ------------------=
    def test_calendar_and_counterexamples(self):
        stem='Today falls on March 1, 2024. What was the date one day before today in MM/DD/YYYY format?'
        self.assertEqual(solve(stem).value,'02/29/2024')
        self.assertIsNone(solve('Yesterday was February 27, 2024. '+stem))
        self.assertIsNone(solve('Jan outpaces Jim. Sue outweighs Jim. Who is fastest?'))

    # ------------------------=
    # FUNC: test_records
    # DESC: Exercise rank, removal, insertion, missing cells and column identity on invented measurements.
    # ------------------=
    def test_records(self):
        from record_query import project_table
        t='Records: id, height, age | Ki, 8, 20 | Zo, 12, 16. '
        self.assertEqual(project_table(t+'Who is oldest?').value,'ki')
        self.assertEqual(project_table(t+'How many entries are older than 18?').value,'1')
        self.assertEqual(project_table(t+'Remove Ki. Add Rei, 6, 8. Who is shortest?').value,'rei')
        self.assertIsNone(project_table(t+'Add Rei, 6, 20. Who is oldest?'))
        self.assertIsNone(project_table(t.replace('8, 20','8')+'Who is oldest?'))
        self.assertIsNone(project_table(t+'Who is heaviest?'))

    # ------------------------=
    # FUNC: test_cloze
    # DESC: Verify a completion only when group membership and item types agree.
    # ------------------=
    def test_cloze(self):
        q='Fin and Ivy are each holding a coin. Fin has a gold coin and Ivy has a copper coin. They trade. Finally, Fin holds the'
        self.assertEqual(solve(q).value,'copper coin')
        self.assertIsNone(solve(q.replace('Fin and Ivy','Fin and Sam')))
        self.assertIsNone(solve(q.replace('gold coin','gold watch')))

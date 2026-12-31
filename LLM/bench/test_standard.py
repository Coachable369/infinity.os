"""Offline behavioral acceptance for the shared form, delayed trace, timing and promotion gate."""
from copy import deepcopy
import os
import unittest
from standard import ROOT, OUT, gate, locked, read, score, seal
from form import form
from standard_hermes import pick

class Standard(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Reconstruct real raster inputs and load immutable CPU observations.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        cls.folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        cls.sheet = locked(cls.folder/'images')
        cls.base = read(OUT/'before.json')

    # ------------------------=
    # FUNC: test_keys
    # DESC: Check response orientation, partial credit, distractors and full-score ceilings.
    # ------------------=
    def test_keys(self):
        s = self.sheet
        data = dict(form=seal(s),items=[1-y for _,_,y in s['items']],memory=[y for *_,y in s['memory']],
                    speed=dict(predictions=[y for _,y in s['speed'][3:]],elapsed_ns=list(range(1,134))))
        result = score(s,data)
        for k in ('similarity','concept','rotation','fluid'):
            self.assertEqual(result[k],64)
        self.assertEqual([result[k] for k in ('digits','ordered','coding')],[132,24,133])
        self.assertEqual(pick([0.,0.]),-1)
        other = form(8891283,self.folder/'variant')
        with self.assertRaises(ValueError):
            score(other,data)

    # ------------------------=
    # FUNC: test_observations
    # DESC: Recompute all three headline comparisons from individual observed responses.
    # ------------------=
    def test_observations(self):
        self.assertEqual(score(self.sheet,read(OUT/'hermes.json')),self.base['hermes'])
        self.assertTrue(gate(self.base,self.base,self.sheet)['passed'])

    # ------------------------=
    # FUNC: test_fail_closed
    # DESC: Reject late, invalid, incomplete or non-monotonic results and unbacked summaries.
    # ------------------=
    def test_fail_closed(self):
        for k,v in [('elapsed_ns',0),('elapsed_ns',120000000001),('predictions',9)]:
            d = deepcopy(self.base['unassisted']['raw'])
            d['speed'][k][-1] = v
            with self.assertRaises(ValueError):
                score(self.sheet,d)
        d = deepcopy(self.base)
        d['assisted']['raw']['memory'].pop()
        with self.assertRaises(ValueError):
            gate(self.base,d,self.sheet)
        d = deepcopy(self.base)
        d['unassisted']['domains']['fluid'] += 1
        with self.assertRaises(ValueError):
            gate(self.base,d,self.sheet)

    # ------------------------=
    # FUNC: test_domain_regression
    # DESC: Force a single lost point in either mode while other sections improve.
    # ------------------=
    def test_domain_regression(self):
        for mode in ('assisted','unassisted'):
            d = deepcopy(self.base)
            trial = d[mode]
            trial['raw']['items'] = [y if k=='rotation' else 1-y for k,_,y in self.sheet['items']]
            trial['domains'] = score(self.sheet,trial['raw'])
            self.assertEqual(gate(self.base,d,self.sheet)['regressions'],[[mode,'rotation',32,0]])
            d = deepcopy(self.base)
            d[mode]['transfer']['long']['pairs_correct'] -= 1
            self.assertFalse(gate(self.base,d,self.sheet)['passed'])

    # ------------------------=
    # FUNC: test_attention
    # DESC: Only delay positions can attend to the study and no position can see the future.
    # ------------------=
    def test_attention(self):
        from memory_cpu import relay
        mask = relay(20,6,14)
        self.assertFalse(mask[14:,:6].any())
        self.assertTrue(mask[6:14,:6].all())
        self.assertTrue(mask[14:,6:14].all())
        self.assertFalse(mask.triu(1).any())

    # ------------------------=
    # FUNC: test_cohort
    # DESC: Exercise weighted midranks and reject repeat participants and unmatched forms.
    # ------------------=
    def test_cohort(self):
        from cohort import normalize
        raw = self.base['assisted']['raw']
        weaker = deepcopy(raw)
        weaker['items'] = [-1]*len(raw['items'])
        rows = [dict(id=str(i),stratum=i%2,raw=raw if i%2 else weaker) for i in range(60)]
        pool = dict(participants=rows,design='stratified-srs',form=seal(self.sheet),
                    protocol_review='fixture',sampling_review='fixture',population='test',
                    population_shares={0:.8,1:.2})
        result = normalize(self.sheet,raw,pool)
        self.assertAlmostEqual(result['percentile'],90)
        self.assertIsNone(result['research_index'])
        self.assertFalse(result['target_supported'])
        rows.append(rows[0])
        with self.assertRaises(ValueError):
            normalize(self.sheet,raw,pool)
        rows.pop()
        pool['form'] = 'wrong'
        with self.assertRaises(ValueError):
            normalize(self.sheet,raw,pool)

    # ------------------------=
    # FUNC: test_replication
    # DESC: Recompute all measurements from both versions, including the live second Hermes run.
    # ------------------=
    def test_replication(self):
        from confirm import generate
        first = read(OUT/'augmented.json')
        self.assertEqual(gate(self.base,first,self.sheet),first['gate'])
        self.assertTrue(first['gate']['passed'])
        r = read(OUT/'replication.json')
        s = generate(self.folder,r['seed'])
        self.assertEqual(seal(s),r['form'])
        self.assertEqual(score(s,r['hermes']),r['domains'])
        self.assertEqual(gate(r['before'],r['after'],s),r['gate'])
        self.assertTrue(r['gate']['passed'])
        for path in ('before','after'):
            self.assertEqual(r[path]['audit']['overlap'],0)
        for key in ('bank','weights','operators'):
            self.assertEqual(first[key],r['after'][key])

if __name__=='__main__':
    unittest.main()

"""Behavioral checks for CPU contextual learning, bounded recurrence, isolation and the release boundary."""
import unittest
from copy import deepcopy
from types import SimpleNamespace

import numpy as np

from standard import ROOT,read,panel
from simverb import PARENT
from experimental12 import Research,RESULT
from activation import Graph,WIDTH,STEPS,evidence
from contextual import parse
from language12 import normalized,trials
from replicate12 import sample
from cross_domain import physical
from versions import validate,index_gain
from replay12 import check_transfer

class Context(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Load the paired heads and the retained four-form evaluation once.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        cls.net = Research()
        cls.report = read(RESULT/'scores.json')

    # ------------------------=
    # FUNC: test_recurrence
    # DESC: A two-hop path reaches a new concept and cannot feed its own source on the next step.
    # ------------------=
    def test_recurrence(self):
        e = SimpleNamespace(index={'rain':0,'flood':1,'mud':2,'snow':3},
                            keys=np.array([1,3,1<<32,(1<<32)|2]),hits=np.array([8,8,8,8]),
                            left=np.array([16,16,0,0]),right=np.array([8]*4),total=32)
        g = Graph(e)
        s = g.spread('rain')
        self.assertEqual(len(s),STEPS)
        self.assertEqual(set(s[0]),{1,3})
        self.assertEqual(set(s[1]),{2})
        self.assertIn(0,g.spread('mud',True)[1])
        credit,used = evidence(e,[('effect','rain','flood','snow',1)])
        self.assertEqual(used,1)
        self.assertEqual(list(credit),[1,-1,0,0])
        self.assertGreater(Graph(e,credit).spread('rain')[0][1],s[0][1])
        self.assertEqual(g.spread('rain'),s)
        self.assertEqual(g.spread('zzzzzz'),[{},{}])
        self.assertEqual(evidence(e,[('effect','rain','flood','flood',0)])[1],0)
        with self.assertRaises(ValueError):
            Graph(e,np.zeros(9))

    # ------------------------=
    # FUNC: test_budget
    # DESC: Confirm hub inhibition, finite width, directional selection and termination on the actual graph.
    # ------------------=
    def test_budget(self):
        for rev in (False,True):
            states = self.net.graph.spread('rain snow cold weather water fire phone door',rev)
            self.assertTrue(all(0<len(s)<=WIDTH for s in states))
            self.assertFalse(set(states[0])&set(states[1]))
            self.assertLessEqual(sum(states[1].values()),sum(states[0].values())+1e-6)
        self.assertTrue(all(p.device.type=='cpu' for net,_,_ in self.net.net.heads.values()
                            for p in net.parameters()))

    # ------------------------=
    # FUNC: test_equivariance
    # DESC: Swapping alternatives reverses the decision. Equal choices and unsupported prompts cannot win.
    # ------------------=
    def test_equivariance(self):
        p,a,b = 'It started raining.','She opened an umbrella.','She baked bread.'
        for kind in ('cause','effect','solution'):
            v = self.net.infer(kind,p,a,b)
            self.assertAlmostEqual(v,-self.net.infer(kind,p,b,a),places=6)
            self.assertEqual(self.net.infer(kind,p,a,a),0.)
            if kind!='solution':
                self.assertLessEqual(abs(v-self.net.net.compare(kind,p,a,b)),.1000001)
        with self.assertRaises(ValueError):
            parse('no valid comparison')
        self.assertGreater(self.net.infer('entails','A child is running in the park.','A child is running.'),0)
        self.assertLess(self.net.infer('entails','A child is running in the park.','Nobody is running.'),0)

    # ------------------------=
    # FUNC: test_transfer
    # DESC: Reproduce experimental answers, including ties, and verify disjoint physical goal samples.
    # ------------------=
    def test_transfer(self):
        rows = trials()+sample()+physical()
        goals = [normalized(parse(q)[1]) for _,q,_ in rows if parse(q)[0]=='solution']
        self.assertEqual(len(set(goals)),len(goals))
        for domain,metric in self.report['transfer'].items():
            comparisons = [(q,t) for d,q,t in rows if d==domain]
            actual = self.net.batch([q for q,t in comparisons])
            np.testing.assert_allclose(actual,metric['margins'],atol=1e-6)
            hits = sum(m*(2*t-1)>0 for m,(_,t) in zip(actual,comparisons,strict=True))
            self.assertEqual(hits,metric['candidate']['correct'])

    # ------------------------=
    # FUNC: test_transfer_gate
    # DESC: Refuse loss against prior research even if the default parent abstained.
    # ------------------=
    def test_transfer_gate(self):
        panels = self.report['transfer']
        check_transfer(panels)
        for metric in ('answered','correct'):
            changed = deepcopy(panels)
            changed['physical']['candidate'][metric] -= 1
            with self.assertRaises(ValueError):
                check_transfer(changed)
        with self.assertRaises(ValueError):
            check_transfer({k:v for k,v in panels.items() if k!='replication'})

    # ------------------------=
    # FUNC: test_gate
    # DESC: Reject an index-only release, a forged score and a low-gain candidate.
    # ------------------=
    def test_gate(self):
        r = deepcopy(self.report)
        index_gain(PARENT,r,'0.11.0')
        r['frozen'] = [PARENT['model'],PARENT['bank']]*2
        registry = dict(promoted='0.11.0',versions={'0.11.0':PARENT})
        with self.assertRaises(ValueError):
            validate(registry,'0.12.0',dict(PARENT,parent='0.11.0'),r)
        row = r['forms'][0]
        row['after']['assisted']['human'] = deepcopy(row['before']['assisted']['human'])
        with self.assertRaises(ValueError):
            index_gain(PARENT,r,'0.11.0')
        row['after']['assisted']['human']['scores']['total']['norm_score'] = 145
        with self.assertRaises(ValueError):
            index_gain(PARENT,r,'0.11.0')

    # ------------------------=
    # FUNC: test_frozen
    # DESC: Reconstruct held-out decisions and all paired changes from the frozen inputs.
    # ------------------=
    def test_frozen(self):
        from frozen12 import new_rows,freeze
        from verbal_study import summarize
        data = read(RESULT/'frozen.json')
        rows = new_rows()
        from release_compat import current_pins
        expected = current_pins({'bench/frozen12.py':data['lock']['code']})
        self.assertEqual(freeze(rows),dict(data['lock'],code=expected['bench/frozen12.py']))
        self.assertEqual(set(data['results']),{name for name,_,_ in rows})
        for name,report in data['results'].items():
            qs,keys = zip(*[(q,y) for group,q,y in rows if group==name])
            self.assertEqual((len(qs),sum(keys)),(96,48))
            actual = np.array(self.net.batch(qs))
            np.testing.assert_allclose(actual,report['margins']['candidate'],atol=1e-6)
            for control,paired in report['paired'].items():
                before = np.array(report['margins'][control])
                self.assertEqual(summarize(np.array(keys),dict(parent=before,candidate=actual)),paired)

    # ------------------------=
    # FUNC: test_joint
    # DESC: Confirm identical serial and dual-worker outcomes and symmetric view exchange.
    # ------------------=
    def test_joint(self):
        qs = [q for t in panel()[0] if t.section=='R' for q in t.prompts]
        actual = self.net.batch(qs)
        serial = read(RESULT/'serial.json')['joint']['margins']
        self.assertEqual(actual,serial)
        self.assertEqual(actual,read(RESULT/'latency.json')['joint']['margins'])
        swapped = []
        for q in qs[:8]:
            start,rest = q.split('shading. ')
            images,suffix = rest.split('?',1)
            swapped.append(start+'shading. '+' vs '.join(reversed(images.split(' vs ')))+'?'+suffix)
        np.testing.assert_allclose(self.net.batch(swapped),actual[:8],atol=1e-5)

if __name__=='__main__':
    unittest.main()

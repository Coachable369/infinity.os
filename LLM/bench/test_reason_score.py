"""Behavioral tests for the frozen two-order, family-level comparison."""
from unittest import TestCase
from qa37_score import panel,paired,holm


class Pairing(TestCase):
    # ------------------------=
    # FUNC: test_invariance
    # DESC: An invariant position guess never earns a paired point, even when it gets half right.
    # ------------------=
    def test_invariance(self):
        keys=[('x','a',i,j) for i in range(3) for j in (0,1)]
        r=panel(keys,[1,1,0,-1,1,-1],'x')
        self.assertEqual([r[k] for k in ('both','individual','answered','n')],[1,4,5,3])
        self.assertEqual(r['families']['a'],1/3)

    # ------------------------=
    # FUNC: test_malformed
    # DESC: Reject duplicate presentations, one-sided truncation and nonfinite model outputs.
    # ------------------=
    def test_malformed(self):
        keys=[('x','f',0,i) for i in (1,0)]
        for rows,v in [(keys[:1],[1]),(keys[:1]*2,[1,-1]),(keys,[float('nan'),0]),(keys,[0])]:
            with self.assertRaises(ValueError):
                panel(rows,v,'x')

    # ------------------------=
    # FUNC: test_family_signs
    # DESC: Duplicating all items within the same family must not inflate statistical power.
    # ------------------=
    def test_family_signs(self):
        for count in (1,30):
            keys=[('x',f,i,j) for f in 'abcd' for i in range(count) for j in (0,1)]
            a=panel(keys,[1,-1]*(count*4),'x')
            b=panel(keys,[-1,1]*(count*4),'x')
            result=paired(a,b)
            self.assertEqual((result['pp'],result['p'],result['ci']),(100.,1/16,[100.,100.]))
            self.assertEqual(paired(b,a)['p'],1.)
            self.assertEqual(paired(a,a)['p'],1.)

    # ------------------------=
    # FUNC: test_adjusted
    # DESC: Include the pending composite when adjusting the two observed comparisons.
    # ------------------=
    def test_adjusted(self):
        r=holm({'primary':1.,'external':.04,'repeat':.03})
        self.assertEqual(r,{'primary':1.,'external':.09,'repeat':.09})

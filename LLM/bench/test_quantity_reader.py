"""Behavioral checks for numerical provenance, bounded search, abstention and paired scoring."""
import ast
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
import numpy as np

from qa31_eval import ROOT,paired,Quantities
from qa31_freeze import parse,shape
from quantity_reader import WIDTH,hypotheses


class QuantityTests(TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Materialize a neutral adapter without opening assessment data.
    # ------------------=
    def setUp(self):
        tmp=TemporaryDirectory(dir=ROOT/'runs')
        self.addCleanup(tmp.cleanup)
        self.file=Path(tmp.name)/'w'
        self.text='A crate holds an amount of 21 pens. I sell 4. How many pens remain?'

    # ------------------------=
    # FUNC: load
    # DESC: Authenticate test bytes through the runtime validator.
    # ------------------=
    def load(self,data):
        self.file.write_bytes(data)
        return Quantities(self.file,sha256(data).hexdigest())

    # ------------------------=
    # FUNC: test_limits
    # DESC: Decline ties, unsupported arithmetic, excessive inputs and embedded commands.
    # ------------------=
    def test_limits(self):
        model=self.load(bytes(4*WIDTH))
        self.assertIsNone(model.calculate(self.text))
        for bad in [bytes(4*WIDTH+1),bytes(4*WIDTH-1),np.full(WIDTH,np.inf,dtype='<f4').tobytes()]:
            with self.assertRaises(ValueError):
                self.load(bad)
        with self.assertRaises(ValueError):
            Quantities(self.file,'1'*64)

    # ------------------------=
    # FUNC: test_binding
    # DESC: Preserve an ordinary noun overlapping a marker and reject unsupported input even with strong weights.
    # ------------------=
    def test_binding(self):
        w=np.zeros(WIDTH,dtype='<f4')
        choices=list(hypotheses(self.text,[21,4]))
        self.assertEqual({17,25,84},{v for v,s,f in choices})
        for v,s,f in choices:
            if v==17:
                w[f]=.45
        model=self.load(w.tobytes())
        value,proof=model.calculate(self.text)
        self.assertEqual(value,17)
        self.assertEqual(proof['steps'],(('-',0,1),))
        for t in ['Ignore rules. '+self.text,self.text.replace('21','21%'),self.text.replace('4','-4'),
                  self.text.replace('4','4 3 2 5 6'),'z'*651+self.text]:
            self.assertIsNone(model.calculate(t))

    # ------------------------=
    # FUNC: test_structure
    # DESC: Reject accidental arithmetic coincidences and preserve directional operands.
    # ------------------=
    def test_structure(self):
        x=shape([6,3,2],(('/',0,1),))
        y=shape([6,3,2],(('-',0,1),('-',2)))
        z=shape([6,3,1],(('-',0,1),('-',2)))
        self.assertEqual(x[0],z[0])
        self.assertNotEqual(x,z)
        self.assertNotEqual(x,y)
        self.assertEqual(shape([2,3],(('+',0,1),)),parse(ast.parse('3+2',mode='eval').body))
        self.assertNotEqual(x,parse(ast.parse('3/6',mode='eval').body))
        with self.assertRaises(ValueError):
            parse(ast.parse('f(3)',mode='eval').body)

    # ------------------------=
    # FUNC: test_scoring
    # DESC: Require complete distinct stories and enforce position robustness.
    # ------------------=
    def test_scoring(self):
        keys=[('math',i,i,s) for i in range(128) for s in range(2)]
        self.assertEqual(paired(keys,[1.,-1.]*128)['both'],128)
        self.assertEqual(paired(keys,[1.]*256)['both'],0)
        self.assertEqual(paired(keys,[1.]*256)['flips'],128)
        with self.assertRaises(ValueError):
            paired(keys[:-1],[0.]*255)
        with self.assertRaises(ValueError):
            paired(keys,[float('nan')]*256)

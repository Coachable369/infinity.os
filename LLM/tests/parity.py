"""Check both payloads and ensure either stale kernel prevents acceptance."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import ROOT, verify

class Parity(unittest.TestCase):
    # ------------------------=
    # FUNC: test_both_payloads
    # DESC: Mutate one weight independently in each kernel fixture and require rejection.
    # ------------------=
    def test_both_payloads(self):
        weights = (ROOT/'artifacts/ariaes.bin').read_bytes()
        with tempfile.TemporaryDirectory(dir=ROOT.parent/'build/tmp') as folder:
            kernels = [Path(folder)/name for name in ['live','installed']]
            good = b'prefix'+weights+b'suffix'
            for path in kernels:
                path.write_bytes(good)
            verify(kernels)
            for path in kernels:
                damaged = bytearray(good)
                damaged[len(good)//2] ^= 1
                path.write_bytes(damaged)
                with self.assertRaises(ValueError):
                    verify(kernels)
                path.write_bytes(good)

if __name__ == '__main__':
    unittest.main()

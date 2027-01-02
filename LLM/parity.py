"""Validate the exact trained weights in kernel artifacts for live and installed boot."""
import hashlib
import json
import mmap
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent

# ------------------------=
# FUNC: verify
# DESC: Check provenance and compare embedded bytes without copying multi-gigabyte kernels into RAM.
# ------------------=
def verify(paths):
    record = json.loads((ROOT/'artifacts/training.json').read_text())
    weights = (ROOT/'artifacts/ariaes.bin').read_bytes()
    if len(weights) != record['bytes'] or hashlib.sha256(weights).hexdigest() != record['sha256']:
        raise ValueError('Ariaes weights do not match their training record')
    for path in paths:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as kernel:
            if kernel.find(weights) < 0:
                raise ValueError(f'Ariaes payload mismatch in {path}')

if __name__ == '__main__':
    if len(sys.argv) < 2:
        raise SystemExit('usage: parity.py KERNEL.ELF ...')
    verify([Path(arg) for arg in sys.argv[1:]])

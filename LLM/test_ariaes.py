"""Behavioral compatibility checks for the Ariaes identity transition."""
from pathlib import Path
import secrets
import tempfile
import unittest

from bench.archive_paths import run_file
from dam import RIGHTS, Store
from dam_learning import Learner, attest, observation
from release_compat import current_pins, TRANSITION


class AriaesCompatibility(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Isolate each test from real profiles and checkpoints.
    # ------------------=
    def setUp(self):
        folder = tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parent/'runs')
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.key = secrets.token_bytes(32)
        self.current = self.root/'ariaes-memory.sqlite3'
        self.previous = self.root/'orbit-memory.sqlite3'

    # ------------------------=
    # FUNC: test_restart
    # DESC: Reopen authenticated experience at the original path without copying or leaking records.
    # ------------------=
    def test_restart(self):
        verifier = secrets.token_bytes(32)
        journal = Store(self.root, 'owner', self.key, RIGHTS)
        try:
            learner = Learner(journal, {'verified':verifier}, lambda before,after:True)
            events = [observation('r:compare','s:17','study','causal',('mass',),True,'initial')]
            learner.learn(0, events, attest(verifier,'owner',0,events))
            expected = journal.snapshot()
            self.assertEqual(expected[0], 1)
        finally:
            journal.close()
        self.current.rename(self.root/'aries-memory.sqlite3')
        reopened = Store(self.root, 'owner', self.key)
        try:
            self.assertEqual(reopened.snapshot(), expected)
        finally:
            reopened.close()
        (self.root/'aries-memory.sqlite3').rename(self.previous)
        for user in ('owner', 'another'):
            store = Store(self.root, user, self.key)
            try:
                if user == 'owner':
                    self.assertEqual(store.snapshot(), expected)
                else:
                    self.assertEqual(store.snapshot()[0], 0)
            finally:
                store.close()
        self.assertFalse(self.current.exists())

    # ------------------------=
    # FUNC: test_conflicting_profiles
    # DESC: Refuse conflicting journals and dangling links without creating a new profile.
    # ------------------=
    def test_conflicting_profiles(self):
        self.previous.symlink_to(self.root/'absent')
        with self.assertRaises(OSError):
            Store(self.root, 'owner', self.key)
        self.assertFalse(self.current.exists())
        self.previous.unlink()
        self.previous.touch(mode=0o600)
        self.current.touch(mode=0o600)
        with self.assertRaises(ValueError):
            Store(self.root, 'owner', self.key)

    # ------------------------=
    # FUNC: test_archives
    # DESC: Resolve original records only in the absence of an Ariaes record.
    # ------------------=
    def test_archives(self):
        for ext in ('bin','json'):
            (self.root/('orbit.'+ext)).write_bytes(bytes([1]))
            self.assertEqual(run_file(self.root,ext).read_bytes(), bytes([1]))
            (self.root/('aries.'+ext)).write_bytes(bytes([3]))
            self.assertEqual(run_file(self.root,ext).read_bytes(), bytes([3]))
            (self.root/('ariaes.'+ext)).write_bytes(bytes([2]))
            self.assertEqual(run_file(self.root,ext).read_bytes(), bytes([2]))

    # ------------------------=
    # FUNC: test_source_pins
    # DESC: Only exact known source digests may transition. Data and unknown hashes must never advance.
    # ------------------=
    def test_source_pins(self):
        before,after = TRANSITION['src/orbit.rs']
        pins = {'src/orbit.rs':before,'weights.bin':before}
        self.assertEqual(current_pins(pins), {'src/ariaes.rs':after,'weights.bin':before})
        self.assertNotEqual(current_pins({'src/orbit.rs':'0'*64})['src/ariaes.rs'],after)
        with self.assertRaises(ValueError):
            current_pins(dict(pins, **{'src/ariaes.rs':after}))

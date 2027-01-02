"""Operational checks of the released host reader and the unchanged native release boundary."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

from reader_dispatch import request
from reader_release import ROOT,resolve,load,digest
from versions import read,REGISTRY


class Release(unittest.TestCase):
    # ------------------------=
    # FUNC: test_registry
    # DESC: Confirm that the active reader has independent evidence and never replaced the core.
    # ------------------=
    def test_registry(self):
        info = json.loads(subprocess.check_output([ROOT/'ariaes','versions']))
        folder,entry = resolve()
        self.assertEqual(info['readers']['promoted'],entry['version'])
        self.assertEqual(info['promoted'],entry['base'])
        self.assertNotIn(entry['version'],info['versions'])
        self.assertEqual(entry['native_registry'],digest(REGISTRY))
        self.assertEqual(entry['replay'],digest(ROOT/'runs'/entry['build']/'scores.json'))
        self.assertEqual(len(entry['indices']),4)
        self.assertEqual(len(read(folder/'training.json')['rows']),entry['rows'])
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as tmp:
            altered = Path(tmp)/'changed'
            altered.write_bytes((folder/'training.json').read_bytes()+b' ')
            with self.assertRaises(ValueError):
                load(altered,entry['profile'])

    # ------------------------=
    # FUNC: test_decisions
    # DESC: Exercise both release selectors and the signed training view through actual structured decisions.
    # ------------------=
    def test_decisions(self):
        task = dict(domain='math',cues=['scale','difference'],examples=[[[4,5,2],[7,9,3]],
                    [[9,2,5],[17,3,9]]],query=[10,9,8],depth=2)
        result = json.loads(subprocess.check_output([ROOT/'ariaes','--promoted','--problem',json.dumps(task)]))
        self.assertTrue(result['retry'])
        self.assertEqual(result['value'],[19,17,15])
        query = 'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) d42 B) c42 Answer A or B.'
        self.assertTrue(request([query]))
        answer = json.loads(subprocess.check_output([ROOT/'ariaes','--version','0.12.0','--choice',query]))
        self.assertEqual(answer['choice'],1)
        self.assertFalse(request(['--conversation',query]))
        self.assertFalse(request(['--stats','Hello']))
        for selector in (['--promoted'],['--version','0.11.0'],['--version','0.12.0']):
            subprocess.run([ROOT/'ariaes',*selector,'--conversation'],input=b'/quit\n',check=True,stdout=subprocess.PIPE)

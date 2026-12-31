"""Exercise the release decision on real native results and adversarial regression mutations."""
from copy import deepcopy
import unittest
from standard import ROOT, read
from versions import validate, semver, REGISTRY
from reason_gate import paired, challenge
import os

class Releases(unittest.TestCase):
    # ------------------------=
    # FUNC: test_registry
    # DESC: Exercise atomic publication and rejection in an isolated registry using actual artifacts.
    # ------------------=
    def test_registry(self):
        from unittest.mock import patch
        import versions
        import json
        actual=read(REGISTRY)
        proof=read(ROOT/'bench/results/releases/0.2.0/assessment.json')
        trial=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']/'registry'
        (trial/'runs').mkdir(parents=True)
        registry=trial/'versions.json'
        entry=actual['versions'].pop('0.2.0')
        actual['promoted']='0.1.0'
        registry.write_text(json.dumps(actual))
        (trial/'runs'/entry['build']).symlink_to(ROOT/'runs'/entry['build'],target_is_directory=True)
        with patch.object(versions,'ROOT',trial), patch.object(versions,'REGISTRY',registry):
            name=versions.reserve('0.2.0','rejected')
            versions.reject(name,'failed')
            self.assertEqual(versions.current(),actual['versions']['0.1.0'])
            entry['candidate']=versions.reserve('0.2.0',entry['build'])
            self.assertNotEqual(name,entry['candidate'])
            versions.publish('0.2.0',entry,proof)
            self.assertEqual(versions.current(),entry)
            self.assertIn(name,versions.read()['rejected'])
            with self.assertRaises(ValueError):
                versions.reserve('0.2.0',entry['build'])

    # ------------------------=
    # FUNC: test_versions
    # DESC: Check numeric ordering, strict identifiers, and reject path injection.
    # ------------------=
    def test_versions(self):
        self.assertGreater(semver('0.10.0'),semver('0.9.0'))
        for bad in ['1.0','1.00.0','../1.2.3','1.2.3-rc.1']:
            with self.assertRaises(ValueError):
                semver(bad)

    # ------------------------=
    # FUNC: test_decision
    # DESC: Neither larger weights, fewer measurements nor improved aggregates may excuse declines.
    # ------------------=
    def test_decision(self):
        data=read(REGISTRY)
        entry=data['versions'].pop('0.2.0')
        data['promoted']='0.1.0'
        report=read(ROOT/'bench/results/releases/0.2.0/assessment.json')
        validate(data,'0.2.0',entry,report)
        external=deepcopy(report)
        external['forms'][0]['after']['experimental']=True
        with self.assertRaises(ValueError):
            validate(data,'0.2.0',entry,external)
        for key,value in [('passed',False),('improved',False),('regressions',[['assisted','logic',3,2]])]:
            trial=deepcopy(report)
            trial['forms'][1]['gate'][key]=value
            trial['parameters']=10**12
            with self.assertRaises(ValueError):
                validate(data,'0.2.0',entry,trial)
        for version in ['0.1.0','0.0.9']:
            with self.assertRaises(ValueError):
                validate(data,version,entry,report)
        for key,value in [('parent','0.0.1'),('bank','0'*64)]:
            with self.assertRaises(ValueError):
                validate(data,'0.2.0',{**entry,key:value},report)
        with self.assertRaises(ValueError):
            validate(data,'0.2.0',entry,{**report,'forms':report['forms'][:3]})
        with self.assertRaises(ValueError):
            validate(data,'0.2.0',entry,{**report,'generation':dict(passed=True,elapsed_ms=[100,101],regressions=[])})
        sheet=challenge(ROOT/'runs'/os.environ['INFINITY_BUILD_ID'],report['seed'])
        last=report['forms'][-1]
        self.assertEqual(paired(sheet,last['before'],last['after']),last['gate'])
        self.assertFalse(paired(sheet,last['after'],last['after'])['improved'])
        damaged=deepcopy(last['after'])
        damaged['augmented']['transfer']['three_turns']['correct']-=1
        self.assertFalse(paired(sheet,last['after'],damaged)['passed'])

if __name__=='__main__':
    unittest.main()

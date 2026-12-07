#!/usr/bin/env python3
"""Behavioral proof of native team cancellation using host threads for CPU identity only."""
from pathlib import Path
import os,subprocess
r=Path(__file__).resolve().parents[2];w=r/'build/native-image/team-test';w.mkdir(parents=True,exist_ok=True)
assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE')=='1'
s=(r/'tools/native-image/parallel.c').read_text();a=s.index('static uint64_t cpu_identity(void) {');b=s.index('\n}',a)+2
s=s[:a]+'extern uint64_t image_test_identity(void);\nstatic uint64_t cpu_identity(void) {return image_test_identity();}'+s[b:]
s=s.replace('#define CONTROL __attribute__((section(".image_control")))','#define CONTROL')
(w/'parallel-host.c').write_text(s)
subprocess.run(['cc','-O2','-pthread','-I'+str(r/'tools/native-image'),str(w/'parallel-host.c'),str(r/'tools/native-image/team-test.c'),'-o',str(w/'team-test')],check=True)
subprocess.run([str(w/'team-test')],check=True,timeout=20)

"""Exercise runtime selection and launcher dispatch without touching a real VM."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

# ------------------------=
# FUNC: main
# DESC: Verify repaired engine launch, separate viewer, running reuse and explicit stock override using executable fixtures.
# ------------------=
def main():
    root = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(dir=root / 'build/tmp') as temporary:
        work = Path(temporary)
        scripts = work / 'builds'
        scripts.mkdir()
        for name in ('start-virtualbox-arm64.sh', 'configure-virtualbox-arm64.sh', 'resolve-vboxmanage.sh'):
            shutil.copy2(root / 'tools' / name, scripts / name)
        repair = work / 'VirtualBoxHost'
        engine = repair / 'VirtualBox.app/Contents/MacOS/VBoxManage'
        engine.parent.mkdir(parents=True)
        engine.write_text('#!/bin/sh\nexit 0\n')
        engine.chmod(0o700)
        engine.with_name('VBoxDD.dylib').write_bytes(b'fixture')
        manage = repair / 'manage'
        manage.write_text('#!' + sys.executable + '\n' + '''import json,os,sys
from pathlib import Path
p=Path(os.environ['TEST_STATE']);state=json.loads(p.read_text());args=sys.argv[1:]
state['calls'].append(args)
if args[0]=='showvminfo':
 if '--machinereadable' in args:
  print('UUID="fixture-uuid"\\nVMState="'+state['state']+'"\\nusb="off"')
 else: print('Pointing Device:             USB Mouse\\nKeyboard Device:             USB Keyboard\\nxHCI USB:                    enabled')
elif args[0]=='startvm': state['state']='running'
else: raise SystemExit(6)
p.write_text(json.dumps(state))
''')
        manage.chmod(0o700)
        viewer = work / 'viewer'
        viewer.write_text('#!' + sys.executable + '\n' + '''import json,os,sys
from pathlib import Path
Path(os.environ['TEST_VIEW']).write_text(json.dumps({'args':sys.argv[1:],'registry':os.environ.get('VBOX_USER_HOME'),'ipc':os.environ.get('VBOX_IPC_SOCKETID')}))
''')
        viewer.chmod(0o700)
        state = work / 'state.json'
        view = work / 'view.json'
        stock = work / 'stock-manage'
        shutil.copy2(manage, stock)
        for initial, override, frontend in (('poweroff', '', 'headless'), ('aborted', '', 'headless'), ('running', '', None), ('poweroff', str(stock), 'gui')):
            state.write_text(json.dumps({'state':initial, 'calls':[]}))
            view.unlink(missing_ok=True)
            env = dict(os.environ, INFINITY_VBOX_HOST=str(repair), INFINITY_VBOX_VIEWER=str(viewer),
                       INFINITY_VBOXMANAGE=override, TEST_STATE=str(state), TEST_VIEW=str(view))
            subprocess.run([str(scripts / 'start-virtualbox-arm64.sh'), 'fixture'], env=env, check=True,
                           capture_output=True, timeout=10)
            actual = json.loads(state.read_text())
            assert actual['state'] == 'running'
            launches = [c for c in actual['calls'] if c[0]=='startvm']
            assert launches == ([] if frontend is None else [['startvm','fixture','--type',frontend]])
            if not override:
                deadline = time.monotonic()+5
                while not view.exists() and time.monotonic()<deadline:
                    time.sleep(0.02)
                data=json.loads(view.read_text())
                assert data == {'args':['--separate','--startvm','fixture-uuid'],
                                'registry':str(repair/'registry'),'ipc':'infinityos-audio-fixed'}
            else:
                assert not view.exists()

if __name__ == '__main__':
    main()

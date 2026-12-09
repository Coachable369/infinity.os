"""Verify installer click transitions on a disposable VirtualBox ARM USB-mouse guest."""
import sys,time,json,io,argparse,os
from pathlib import Path
from PIL import Image,ImageChops,ImageStat
sys.path[:0]=['/Applications/VirtualBox.app/Contents/MacOS/sdk/installer/python/vboxapi/src','/Applications/VirtualBox.app/Contents/MacOS/sdk/bindings/xpcom/python','/Applications/VirtualBox.app/Contents/MacOS']
import vboxapi
assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE')=='1', 'Run through ./build-kit run'
p=argparse.ArgumentParser(description='Single-click installer navigation through real VirtualBox USB input; diskless private VM only.')
p.add_argument('--vm',required=True);p.add_argument('--evidence',type=Path,required=True);p.add_argument('--label',required=True)
p.add_argument('--press-ms',type=int,default=15)
a=p.parse_args();root=a.evidence.resolve();label=a.label
assert root.is_relative_to(Path(__file__).resolve().parents[1]) and root.is_dir()
assert label.replace('-','').isalnum() and 10<=a.press_ms<=500
assert a.vm.startswith('infinity-click-')
m=vboxapi.VirtualBoxManager(None,None); machine=m.getVirtualBox().findMachine(a.vm);s=m.getSessionObject();machine.lockMachine(s,m.constants.LockType_Shared)
assert all(x.type==m.constants.DeviceType_DVD for x in m.getArray(machine,'mediumAttachments')), 'No writable disk permitted'
# Stable artwork only: excludes all text, navigation, cursor and animation.
region=(1800,650,2300,1050)
refs={k:Image.open(root/f).convert('RGB').crop(region) for k,f in {'welcome':'baseline-welcome-ready.png','pool':'baseline-click1.png','disk':'baseline-click2.png'}.items()}
results=[]
# ------------------------=
# FUNC: frame
# DESC: Captures the actual VM framebuffer through the supported VirtualBox display API.
# ------------------=
def frame():
 return Image.open(io.BytesIO(bytes(s.console.display.takeScreenShotToArray(0,2560,1440,m.constants.BitmapFormat_PNG)))).convert('RGB')
# ------------------------=
# FUNC: wait
# DESC: Verifies installer navigation using stable artwork pixels, excluding text, cursor and animation.
# ------------------=
def wait(state,name,limit=3):
 start=time.monotonic();last=None
 while time.monotonic()-start<limit:
  last=frame();err=sum(ImageStat.Stat(ImageChops.difference(last.crop(region),refs[state])).mean)/3
  if err<1:
   last.save(root/f'{label}-{name}.png');results.append({'step':name,'state':state,'seconds':round(time.monotonic()-start,3),'artwork_error':err});return
  time.sleep(.08)
 last.save(root/f'{label}-{name}-failed.png');raise AssertionError((name,state,err))
# ------------------------=
# FUNC: click
# DESC: Sends exactly one USB press/release pair and requires the destination without retrying.
# ------------------=
def click(state,name):
 s.console.mouse.putMouseEvent(0,0,0,0,1);time.sleep(a.press_ms/1000);s.console.mouse.putMouseEvent(0,0,0,0,0);wait(state,name)
try:
 c=s.console
 c.keyboard.putScancodes([0x01,0x81]);time.sleep(2)
 c.keyboard.putScancodes([0x1c,0x9c]);wait('welcome','welcome',10)
 c.mouse.putMouseEvent(55,56,0,0,0);time.sleep(.001)
 click('pool','continue1');click('disk','continue2')
 c.mouse.putMouseEvent(-110,0,0,0,0);time.sleep(.001)
 click('pool','back1');click('welcome','back2')
 # Sustained movement followed by one click, without repeated activation.
 for n in range(300):
  c.mouse.putMouseEvent(1 if n%2 else -1,0,0,0,0);time.sleep(.002)
 c.mouse.putMouseEvent(110,0,0,0,0);time.sleep(.001)
 click('pool','after-motion');click('disk','after-motion-next')
finally:
 (root/f'{label}-result.json').write_text(json.dumps(results,indent=2));s.unlockMachine();m.deinit()

#!/usr/bin/env python3
"""Verify the pinned fast coding model in a private, disk-only native ARM system."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import runpy
import subprocess
import struct
import time

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('coder_fixture',ROOT/'tools/bonsai-installed-benchmark.py')
fixture=importlib.util.module_from_spec(spec);spec.loader.exec_module(fixture)
image,native=fixture.image,fixture.native
FAST=0x41491008
QUALITY=0x41491006

# ------------------------=
# FUNC: model_state
# DESC: Reads the actual admitted engine and bounded on-demand loading state through a versioned snapshot.
# ------------------=
def model_state(guest):
    value=native.read(guest,'INFINITY_CODING_MODEL_SNAPSHOT',10)
    assert value[:2]==(0x494e46434f443031,1) and value[2]==value[9] and not value[2]&1
    return value

# ------------------------=
# FUNC: choose
# DESC: Chooses a model through the real native picker without debugger mutation.
# ------------------=
def choose(guest,index):
    state=native.read(guest,'INFINITY_AI_MODEL_MENU_SNAPSHOT',24)
    x,y,w,h=state[8:12];native.adaptive_click(guest,x+w//2,y+h//2)
    deadline=time.monotonic()+20
    while time.monotonic()<deadline:
        state=native.read(guest,'INFINITY_AI_MODEL_MENU_SNAPSHOT',24)
        if state[3]==1:break
        time.sleep(.1)
    assert state[3]==1 and state[18]==7
    # Await actual highlighted rows; the input adapter's receipt alone can
    # precede application dispatch. End selects the appended fast model directly.
    if index==6:
        guest.key('end');steps=[6]
    else:
        guest.key('home');steps=list(range(index+1))
    for highlighted in steps:
        if highlighted and index!=6:guest.key('down')
        deadline=time.monotonic()+20
        while time.monotonic()<deadline:
            state=native.read(guest,'INFINITY_AI_MODEL_MENU_SNAPSHOT',24)
            if state[3]==1 and state[4]==highlighted:break
            time.sleep(.1)
        assert state[3]==1 and state[4]==highlighted,dict(highlight=list(state))
    guest.key('ret')
    deadline=time.monotonic()+20
    while time.monotonic()<deadline:
        state=native.read(guest,'INFINITY_AI_MODEL_MENU_SNAPSHOT',24)
        if state[3]==0 and state[5]==index:return
        time.sleep(.1)
    raise AssertionError({'selection':list(state)})

# ------------------------=
# FUNC: main
# DESC: Refreshes only a disposable clone's coding payload and loader, verifies installed identity, editor delivery and user-edit cancellation.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE')=='1'
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--kernel',type=Path,required=True);parser.add_argument('--name',required=True)
    parser.add_argument('--timeout',type=int,default=600);parser.add_argument('--switch-models',action='store_true');parser.add_argument('--resume-switches',action='store_true')
    parser.add_argument('--followup-ui',action='store_true',help='Create a Python terminal app, update it via the widget, then verify automatic restart and exercise the saved GUI revision')
    parser.add_argument('--resume-followup',action='store_true')
    parser.add_argument('--resume-launch',action='store_true',help='Reboot the stopped private disk and exercise its already generated updated GUI without regenerating source')
    parser.add_argument('--resume-runtime',action='store_true',help='Verify remaining saved-app pixels, lifetime and cleanup using retained arithmetic evidence')
    parser.add_argument('--followup-only',action='store_true',help='Exercise creation and update without repeating the independent throughput benchmark')
    args=parser.parse_args();assert 0<len(args.name)<=12 and all(c.isalnum() or c=='-' for c in args.name)
    kernel=args.kernel.resolve();assert kernel.is_relative_to(ROOT) and kernel.is_file()
    image.stopped(fixture.BASELINE);original=fixture.stamp(fixture.BASELINE)
    work=ROOT/'builds/validation/coder-installed'/args.name
    if args.resume_switches:
        return retry_switches(work,kernel,original)
    if args.resume_launch or args.resume_runtime:
        return retry_saved_launch(work,kernel,original,args.resume_runtime)
    if args.resume_followup:
        return retry_followup(work,kernel,original,args.timeout)
    assert not work.exists()
    (work/'node-1').mkdir(parents=True);(work/'artifacts').mkdir()
    disk=work/'node-1/installed.raw';subprocess.run(['/bin/cp','-c',str(fixture.BASELINE),str(disk)],check=True)
    target=work/'artifacts/installed-kernel.elf';subprocess.run(['/bin/cp','-c',str(kernel),str(target)],check=True)
    subprocess.run(['python3',str(ROOT/'tools/update-installed-clone.py'),str(disk),str(target),'--apply','--verify-write-ranges-only'],check=True)
    model=runpy.run_path(str(ROOT/'tools/coding-model.py'));stage=work/'coding-payload';model['package'](stage)
    esp=f"{disk}@@{image.read_gpt(disk)['ranges'][0][1]*512}"
    # The old fixture has a 16 GiB ESP. Only this private coding probe omits
    # image weights; canonical packaging retains them and this proves no image behavior.
    subprocess.run(['mdel','-i',esp,'::/EFI/INFINITY/PAYLOAD/P5-*.BIN'],check=True)
    subprocess.run(['mcopy','-o','-i',esp,*map(str,sorted(stage.iterdir())),'::/EFI/INFINITY/PAYLOAD/'],check=True)
    model['verify_esp'](esp)
    for item in ('::/EFI/BOOT/BOOTAA64.EFI','::/EFI/InfinityOS/infinity.efi'):
        subprocess.run(['mcopy','-o','-i',esp,str(ROOT/'build/aarch64/BOOTAA64.EFI'),item],check=True)
    # Discard only this run's duplicate staging; verified private disk owns the payload.
    for item in stage.iterdir():item.unlink()
    stage.rmdir()
    proof=dict(baseline=str(fixture.BASELINE),baseline_stamp=original,kernel=str(kernel),
        followup_only=args.followup_only,
        installed_acceptance=False,fresh_install=False,canonical_media=False,model_sha256=model['SHA256'],
        model_payload_verified=True,image_weights_omitted_in_private_fixture=True,audio_regression_tested=False)
    guest=image.ImageGuest(work,image.mode_configuration(True))
    try:
        guest.boot(False);state=guest.authenticate();assert state[3]==1 and state[4]==5 and state[9]&3==3
        guest.width,guest.height=state[11:13]
        assert not any(d.get('removable') and d.get('inserted') for d in guest.qmp('query-block'))
        proof['disk_only_authenticated']=True
        deadline=time.monotonic()+60
        while time.monotonic()<deadline:
            actual=model_state(guest)
            if actual[3]==FAST and actual[4]==0:break
            time.sleep(.2)
        assert actual[3]==FAST and actual[4]==0,dict(coding_model=list(actual))
        proof['boot_model']=list(actual)
        if not args.followup_only:
            result=native.benchmark_generation(guest,'Create a simple calculator application.',args.timeout,
                dict(expected_coding_model='Qwen2.5-Coder 7B Q4_K_M',runtime_coding_model_identity_verified=True,
                     model_id=FAST,source='verified installed P6 payload'),live_draft=True)
            proof['benchmark']=result
        if args.followup_ui or args.followup_only:
            proof['followup']=followup_ui(guest,args.timeout)
        if args.switch_models:
            native.editor_window_control(guest,'minimize')
            proof['switches']=[]
            for index,expected in ((4,QUALITY),(6,FAST)):
                choose(guest,index);began=time.monotonic();observed=[];last=-1
                while time.monotonic()-began<360:
                    actual=model_state(guest)
                    assert actual[7]==0,dict(load_failed=list(actual))
                    percent=actual[5]*100//max(1,actual[6])
                    if percent!=last:
                        observed.append(list(actual));last=percent
                        if percent%10==0:print(json.dumps({'model_loading':list(actual)}),flush=True)
                    if actual[3]==expected and actual[4]==0:break
                    time.sleep(.2)
                assert actual[3]==expected and actual[4]==0,dict(switch_timeout=list(actual))
                proof['switches'].append(dict(model=expected,seconds=time.monotonic()-began,observations=observed))
        proof['installed_acceptance']=True
    except BaseException as error:
        proof['failure']=repr(error);proof['benchmark']=getattr(guest,'benchmark_evidence',None)
        if guest.process is not None and guest.process.poll() is None:
            try:proof['failure_screenshot']=str(guest.screenshot('coder-failed'))
            except BaseException:pass
        raise
    finally:
        guest.stop();assert fixture.stamp(fixture.BASELINE)==original;image.stopped(fixture.BASELINE)
        (work/'result.json').write_text(json.dumps(proof,indent=2)+'\n')

# ------------------------=
# FUNC: followup_ui
# DESC: Reproduces the reported terminal-to-GUI update through real widget input, source versions and native validation while the original program remains alive.
# ------------------=
def followup_ui(guest,timeout):
    spec=importlib.util.spec_from_file_location('coding_followup',ROOT/'tools/native-source-workflow-installed.py')
    workflow=importlib.util.module_from_spec(spec);spec.loader.exec_module(workflow)
    directory=guest.work.parent/'terminal-ui-followup';directory.mkdir()
    created=workflow.request(guest,native,'Create a simple Python terminal calculator application.',
        1,True,timeout,directory/'01-create',python_live=True)
    parent=native.read(guest,'INFINITY_PYTHON_SNAPSHOT',10);assert parent[3]==1
    prompt=os.environ.get('INFINITY_CODER_FOLLOWUP','Update the application. Implement a UI.')
    updated=workflow.request(guest,native,prompt,
        1,True,timeout,directory/'02-update',created,intent_timeout=120,retained_terminal=parent)
    assert updated['source']==created['source'] and updated['version']>created['version']
    assert updated['editor_fingerprint']!=created['editor_fingerprint'], 'Update must change the requested app'
    assert updated['context'] and updated['context'] != created['context']
    workflow.wait_native_ui(guest,native,updated['context'])
    launched=dict(automatic=True,context=updated['context'],hooks=workflow.calculator_cases(guest,native))
    assert native.features(guest)[16] == updated['editor_fingerprint']
    parent=native.read(guest,'INFINITY_PYTHON_SNAPSHOT',10)
    revised=workflow.request(guest,native,'Update the calculator app. Add a modulo (%) operation.',
        1,True,timeout,directory/'03-update',updated,intent_timeout=120,retained_terminal=parent)
    assert revised['editor_fingerprint']!=updated['editor_fingerprint']
    workflow.wait_native_ui(guest,native,revised['context'])
    repeated=workflow.calculator_cases(guest,native,include_modulo=True)
    guest.key('ctrl','c')
    deadline=time.monotonic()+30
    while True:
        stopped=native.read(guest,'INFINITY_PYTHON_SNAPSHOT',10)
        if stopped[3]==3:break
        assert time.monotonic()<deadline,list(stopped)
        time.sleep(.1)
    assert stopped[7]==stopped[8] and native.interaction_state(guest)['instance']==0
    result=dict(created=created,updated=updated,automatic_restart=launched,
        repeated_update=revised,repeated_interactions=repeated,
        closed_snapshot=list(stopped),passed=True)
    (directory/'result.json').write_text(json.dumps(result,indent=2)+'\n')
    return result

# ------------------------=
# FUNC: retry_saved_launch
# DESC: Rechecks only failed installed GUI behavior against the persisted update and a corrected immutable native SDK, preserving generation evidence.
# ------------------=
def retry_saved_launch(work,kernel,original,runtime_only=False):
    before=json.loads((work/'result.json').read_text())
    assert before['baseline_stamp']==original and before['model_payload_verified']
    stage=json.loads((work/'terminal-ui-followup/02-update/result.json').read_text())
    assert stage['completed_tasks']==stage['tasks'] and stage['version']>=3
    image.stopped(work/'node-1/installed.raw')
    evidence=work/'launch-fix';assert not evidence.exists();(evidence/'artifacts').mkdir(parents=True)
    subprocess.run(['/bin/cp','-c',str(kernel),str(evidence/'artifacts/installed-kernel.elf')],check=True)
    subprocess.run(['python3',str(ROOT/'tools/update-installed-clone.py'),str(work/'node-1/installed.raw'),str(kernel),'--apply','--verify-write-ranges-only'],check=True)
    spec=importlib.util.spec_from_file_location('saved_gui',ROOT/'tools/native-source-workflow-installed.py')
    workflow=importlib.util.module_from_spec(spec);spec.loader.exec_module(workflow)
    guest=image.ImageGuest(work,image.mode_configuration(True),evidence=evidence)
    proof=dict(passed=False,prior_evidence=str(work/'result.json'),saved_update=stage,
               source_regenerated=False,iso_attached=False,kernel=str(kernel))
    try:
        guest.boot(False);state=guest.authenticate();assert state[4]==5 and state[9]&3==3
        guest.width,guest.height=state[11:13]
        assert not any(d.get('removable') and d.get('inserted') for d in guest.qmp('query-block'))
        guest.launch('command',5)
        if runtime_only:
            previous=work/'launch-before-progress/result.json'
            accepted=json.loads(previous.read_text())['launch']['hooks']
            assert len(accepted)==6 and accepted[-1]['division_by_zero_recovery']
            proof['arithmetic_evidence']=str(previous)
        proof['launch']=workflow.catalog_launch(guest,native,stage,
            cold_boot=True,python_gui_verifier=verify_saved_pixels if runtime_only else workflow.calculator_cases,exact_source=True)
        # Require the actual guest to outlive the previous cumulative slice cap.
        deadline=time.monotonic()+90
        while True:
            progress=struct.unpack('<10Q',native.diagnostic_bytes(guest,'INFINITY_NATIVE_PROCESS_PROGRESS',80))
            assert progress[0]==1
            running=native.read(guest,'INFINITY_PYTHON_SNAPSHOT',10)
            assert running[3]==1 and native.interaction_state(guest)['instance']
            if progress[2]>1_000_000:break
            assert time.monotonic()<deadline,dict(progress=list(progress))
            time.sleep(.2)
        proof['process_progress_beyond_old_limit']=list(progress)
        owner=native.features(guest);x,y,width,height=owner[21:25]
        native.adaptive_click(guest,x+width//2,y+24)
        guest.key('ctrl','c')
        deadline=time.monotonic()+30
        while True:
            stopped=native.read(guest,'INFINITY_PYTHON_SNAPSHOT',10)
            if stopped[3]==3:break
            assert time.monotonic()<deadline,list(stopped)
            time.sleep(.1)
        assert stopped[7]==stopped[8] and native.interaction_state(guest)['instance']==0
        proof['closed_snapshot']=list(stopped);proof['passed']=True
    except BaseException as error:
        proof['failure']=repr(error)
        if guest.process is not None and guest.process.poll() is None:guest.screenshot('saved-gui-failed')
        raise
    finally:
        guest.stop();assert fixture.stamp(fixture.BASELINE)==original
        (evidence/'result.json').write_text(json.dumps(proof,indent=2)+'\n')

# ------------------------=
# FUNC: verify_saved_pixels
# DESC: Confirms saved generated controls change both numerical state and actual display pixels through native pointer input.
# ------------------=
def verify_saved_pixels(guest,harness):
    owner=harness.ui.wait_feature(guest,lambda value:value[12]==1)
    x,y,width,height=owner[21:25]
    harness.adaptive_click(guest,x+width//2,y+24)
    display=next(e for e in harness.native_ui_state(guest)['elements'] if e['kind']==2)
    roi=(x+16+display['x'],y+144+display['y'],display['width'],display['height'])
    before=guest.stable_screenshot('calculator-before-pixel-update',roi)
    sw,sh,old=harness.desktop.read_pixels(before)
    for token in ('7','+','5','='):
        button=next(e for e in harness.native_ui_state(guest)['elements'] if e['kind']==3 and e['value']==token)
        harness.click_native_element(guest,button['id'])
    value=next(e for e in harness.native_ui_state(guest)['elements'] if e['kind']==2)['value']
    assert float(value)==12
    after=guest.stable_screenshot('calculator-after-pixel-update',roi)
    aw,ah,new=harness.desktop.read_pixels(after);assert (aw,ah)==(sw,sh)
    rx,ry,rw,rh=roi
    changed=sum(old[(row*sw+col)*3:(row*sw+col)*3+3]!=new[(row*sw+col)*3:(row*sw+col)*3+3]
        for row in range(ry,ry+rh) for col in range(rx,rx+rw))
    assert changed>0
    return dict(result=12,changed_display_pixels=changed,roi=roi,before=str(before),after=str(after))

# ------------------------=
# FUNC: retry_followup
# DESC: Reuses the verified stopped private disk for follow-up acceptance without repeating the passing generation benchmark.
# ------------------=
def retry_followup(work,kernel,original,timeout):
    before=json.loads((work/'result.json').read_text())
    assert before['baseline_stamp']==original and before['model_payload_verified']
    assert before.get('followup_only') or (before.get('benchmark') or {}).get('benchmark_completed')
    image.stopped(work/'node-1/installed.raw')
    evidence=work/'ui-fixed';assert not evidence.exists();(evidence/'artifacts').mkdir(parents=True)
    subprocess.run(['/bin/cp','-c',str(kernel),str(evidence/'artifacts/installed-kernel.elf')],check=True)
    subprocess.run(['python3',str(ROOT/'tools/update-installed-clone.py'),str(work/'node-1/installed.raw'),str(kernel),'--apply','--verify-write-ranges-only'],check=True)
    guest=image.ImageGuest(work,image.mode_configuration(True),evidence=evidence)
    proof=dict(passed=False,prior_evidence=str(work/'result.json'))
    try:
        guest.boot(False);state=guest.authenticate();assert state[4]==5 and state[9]&3==3
        guest.width,guest.height=state[11:13]
        proof['followup']=followup_ui(guest,timeout);proof['passed']=True
    except BaseException as error:
        proof['failure']=repr(error)
        if guest.process is not None and guest.process.poll() is None:guest.screenshot('followup-failed')
        raise
    finally:
        guest.stop();assert fixture.stamp(fixture.BASELINE)==original
        (evidence/'result.json').write_text(json.dumps(proof,indent=2)+'\n')

# ------------------------=
# FUNC: retry_switches
# DESC: Reuses only this stopped private disk and immutable kernel to repeat failed picker/switch acceptance without another generation benchmark.
# ------------------=
def retry_switches(work,kernel,original):
    before=json.loads((work/'result.json').read_text())
    assert before['baseline_stamp']==original and before['model_payload_verified']
    assert before['benchmark']['benchmark_completed'] and before['benchmark']['cancelled']['build_sequence_unchanged']
    image.stopped(work/'node-1/installed.raw')
    evidence=work/'switch-fixed';assert not evidence.exists();(evidence/'artifacts').mkdir(parents=True)
    subprocess.run(['/bin/cp','-c',str(kernel),str(evidence/'artifacts/installed-kernel.elf')],check=True)
    subprocess.run(['python3',str(ROOT/'tools/update-installed-clone.py'),str(work/'node-1/installed.raw'),str(kernel),'--apply','--verify-write-ranges-only'],check=True)
    guest=image.ImageGuest(work,image.mode_configuration(True),evidence=evidence)
    proof=dict(prior_evidence=str(work/'result.json'),kernel=str(kernel),switches=[],passed=False)
    try:
        guest.boot(False);state=guest.authenticate();assert state[4]==5 and state[9]&3==3
        guest.width,guest.height=state[11:13]
        for index,expected in ((4,QUALITY),(6,FAST)):
            choose(guest,index);began=time.monotonic();last=-1;observed=[]
            while time.monotonic()-began<360:
                actual=model_state(guest);assert actual[7]==0,dict(load_failed=list(actual))
                percent=actual[5]*100//max(1,actual[6])
                if percent!=last:
                    observed.append(list(actual));last=percent
                    if percent%10==0:print(json.dumps({'model_loading':list(actual)}),flush=True)
                if actual[3]==expected and actual[4]==0:break
                time.sleep(.2)
            assert actual[3]==expected and actual[4]==0,dict(switch_timeout=list(actual))
            proof['switches'].append(dict(model=expected,seconds=time.monotonic()-began,observations=observed))
            guest.screenshot('coding-model-'+str(index))
        proof['passed']=True
    except BaseException as error:
        proof['failure']=repr(error)
        if guest.process is not None and guest.process.poll() is None:guest.screenshot('switch-failed')
        raise
    finally:
        guest.stop();assert fixture.stamp(fixture.BASELINE)==original
        (evidence/'result.json').write_text(json.dumps(proof,indent=2)+'\n')

if __name__=='__main__':main()

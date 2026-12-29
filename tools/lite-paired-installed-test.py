"""Installed Lite-to-full-node AI acceptance through ordinary native input."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import argparse
import functools
import importlib.util
import json
import os
import runpy
import socket
import struct
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
base = runpy.run_path(str(ROOT / 'tools/ms9-installed-acceptance.py'))
base['Guest'].boot.__globals__['symbol'] = functools.lru_cache(maxsize=64)(base['symbol'])
spec = importlib.util.spec_from_file_location('lite_ssh', ROOT / 'tools/ssh-installed-test.py')
ssh = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ssh)
ssh.native.base.symbol = functools.lru_cache(maxsize=64)(ssh.native.base.symbol)

class Guest(base['Guest']):
    # ------------------------=
    # FUNC: return_to_desktop
    # DESC: Close a restored Settings surface through its title bar before desktop assertions.
    # ------------------=
    def return_to_desktop(self, state):
        if state[4] == 8:
            chrome = ssh.native.read(self, 'INFINITY_WINDOW_CONTROL_SNAPSHOT', 81)
            assert chrome[:2] == (0x494e465743545231, 1) and chrome[56]
            ssh.native.adaptive_click(self, chrome[66], chrome[67])
        else:
            super().return_to_desktop(state)

    # ------------------------=
    # FUNC: launch
    # DESC: Opens the searchable launcher through its native desktop keyboard shortcut, independent of authored dock geometry.
    # ------------------=
    def launch(self, query, mode, section=None):
        state = self.state()
        if state[4] in (9, 10):
            self.authenticate()
        self.key('esc')
        self.wait(lambda s: s[4] == 5, 'desktop before launcher')
        self.key('slash')
        self.wait(lambda s: s[4] == 6, 'keyboard launcher opened')
        self.text(query)
        self.key('ret')
        return self.wait(lambda s: s[4] == mode and (section is None or s[8] == section), 'selected app')

# ------------------------=
# FUNC: wait_value
# DESC: Observes structured native state until a predicate passes, recording the final failure value.
# ------------------=
def wait_value(read, predicate, label, timeout=120):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = read()
        if predicate(value):
            return value
        time.sleep(.15)
    raise AssertionError(dict(stage=label, state=value))

# ------------------------=
# FUNC: wait_auth
# DESC: Records content-free client and server transitions and stops immediately on a terminal authentication failure.
# ------------------=
def wait_auth(client, provider, target, label, proof):
    deadline = time.monotonic() + 120
    prior = None
    while time.monotonic() < deadline:
        state = ssh.client_state(client)
        server = ssh.state(provider)
        editor_length = client.state()[71]
        public = (state[2], editor_length, *server[6:12])
        if public != prior:
            record = dict(stage=label, elapsed=time.monotonic(), client=state, masked_editor_length=editor_length, server=server)
            proof.setdefault('authentication_trace', []).append(record)
            print(json.dumps(record), flush=True)
            prior = public
        if target == 2 and state[2] in (0, target):
            address, size = base['symbol'](client.work.parent / 'artifacts/installed-kernel.elf', 'INFINITY_PAIRED_CHAT_SNAPSHOT')
            assert size == 9 * 8
            admission = struct.unpack('<9Q', client.memory(address, size))
            assert admission[:2] == (0x494e465043483031, 1)
            proof['paired_chat_admission'] = admission
            proof.setdefault('admission_attempts', []).append(admission)
        if state[2] == target:
            return state
        if state[2] == 0:
            raise AssertionError(dict(stage=label, client=state, server=server, admission=proof.get('paired_chat_admission')))
        time.sleep(.1)
    raise AssertionError(dict(stage=label, client=state, server=server))

# ------------------------=
# FUNC: private_password
# DESC: Submits a fixture credential only into the verified private SSH password state, without per-character rendering delays or logging its contents.
# ------------------=
def private_password(guest):
    assert ssh.client_state(guest)[2] == 3
    secret = 'MeshProof901'
    for offset in range(0, len(secret), 4):
        events = []
        batch = secret[offset:offset+4]
        for char in batch:
            codes = (['shift'] if char.isupper() else []) + [char.lower()]
            for down, keys in ((True, codes), (False, list(reversed(codes)))):
                events.extend({'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': key}}} for key in keys)
        guest.qmp('input-send-event', {'events': events})
        accepted = guest.wait(lambda state: state[71] >= offset + len(batch) + 1, 'masked password input accepted', 15)
        assert accepted[71] == offset + len(batch) + 1
        assert ssh.client_state(guest)[2] == 3
    guest.qmp('send-key', {'keys': [{'type': 'qcode', 'data': 'ret'}], 'hold-time': 150})

# ------------------------=
# FUNC: remote_text
# DESC: Sends real keyboard events to the remote terminal and verifies exact outbound byte acceptance independently of the local command editor.
# ------------------=
def remote_text(guest, text):
    aliases = {' ': 'spc', '.': 'dot', '?': 'slash'}
    for offset in range(0, len(text), 4):
        batch = text[offset:offset+4]
        before = ssh.client_state(guest)
        events = []
        for char in batch:
            codes = (['shift'] if char.isupper() or char == '?' else []) + [aliases.get(char, char.lower())]
            for down, keys in ((True, codes), (False, list(reversed(codes)))):
                events.extend({'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': key}}} for key in keys)
        guest.qmp('input-send-event', {'events': events})
        after = wait_value(lambda: ssh.client_state(guest), lambda state: state[2] == 5 and state[4] >= before[4] + len(batch), 'remote keyboard bytes delivered', 30)
        assert after[4] == before[4] + len(batch), (before, after)

# ------------------------=
# FUNC: remote_advice
# DESC: Captures coherent content-free provider inference progress and terminal reasons without treating generated prose as a test oracle.
# ------------------=
def remote_advice(guest, proof):
    state = ssh.native.read(guest, 'INFINITY_REMOTE_ADVICE_SNAPSHOT', 16)
    if state[0] == 0x494e465241493031 and state[1] == 1 and state[2] == state[15] and state[2] % 2 == 0:
        key = [state[3], state[4], state[5], state[7] // 64, state[10]]
        trace = proof.setdefault('inference_trace', [])
        if not trace or trace[-1]['key'] != key:
            record = dict(key=key, elapsed=time.monotonic(), state=state)
            trace.append(record)
            print(json.dumps(dict(remote_inference=record)), flush=True)
        return state
    return (0,) * 16

# ------------------------=
# FUNC: await_remote_render
# DESC: Waits for received terminal bytes to stay unchanged across completed paint frames before capturing pixels; never uses a fixed render sleep.
# ------------------=
def await_remote_render(guest):
    deadline = time.monotonic() + 45
    previous = None
    baseline = 0
    while time.monotonic() < deadline:
        state = ssh.client_state(guest)
        assert state[2] in (0, 5), state
        frames = struct.unpack('<2Q', guest.memory(guest.frames_address, 16))
        assert frames[0] == 1
        if state[3] != previous:
            previous, baseline = state[3], frames[1]
        elif frames[1] >= baseline + 2:
            return dict(received_bytes=previous, first_frame=baseline, painted_frame=frames[1])
        time.sleep(.1)
    raise AssertionError(dict(stage='terminal paint completion', client=state, frames=frames))

# ------------------------=
# FUNC: clone
# DESC: Clones a private fixture without writing its original disk or allocating a full second copy.
# ------------------=
def clone(source, target):
    target.unlink(missing_ok=True)
    subprocess.run(['cp', '-c', str(source), str(target)], check=True)

# ------------------------=
# FUNC: route
# DESC: Samples the actual authenticated route, transaction and completed transcript fingerprint.
# ------------------=
def route(guest):
    return ssh.native.read(guest, 'INFINITY_PAIRED_WIDGET_SNAPSHOT', 16)

# ------------------------=
# FUNC: widget
# DESC: Reads widget focus, selection, turn and rendered control geometry.
# ------------------=
def widget(guest):
    return ssh.native.read(guest, 'INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT', 48)

# ------------------------=
# FUNC: settings
# DESC: Reads live Settings control selection and persisted AI provider choice.
# ------------------=
def settings(guest):
    return ssh.native.read(guest, 'INFINITY_SETTINGS_DIAGNOSTIC_SNAPSHOT', 128)

# ------------------------=
# FUNC: approve_ai
# DESC: Selects only the AI category through ordinary Nodes and Mesh settings on already paired test disks.
# ------------------=
def approve_ai(guest):
    assert guest.state()[27] == 1
    for _ in range(3):
        guest.key('right')
    for _ in range(3):
        guest.key('down')
    wait_value(lambda: settings(guest), lambda s: s[4:6] == (7, 4) and s[118] == 3, 'AI permission focus', 20)
    for previous, desired in ((1, 3), (3, 2)):
        if route(guest)[4] == previous:
            guest.key('ret')
            wait_value(lambda: route(guest), lambda s: s[4] == desired, 'explicit AI sharing choice', 20)
    assert route(guest)[4] == 2
    guest.key('esc')
    guest.wait(lambda s: s[4] == 5, 'desktop after permission')

# ------------------------=
# FUNC: widget_acceptance
# DESC: Sends two real desktop turns over authenticated Fabric and compares complete provider and transcript bytes.
# ------------------=
def widget_acceptance(a, b, proof, preauthorized=False):
    proof['surface'] = 'desktop_widget'
    proof['before'] = [route(g) for g in (a, b)]
    print('Before permission', proof['before'], flush=True)
    assert route(a)[9] == 0 and route(b)[9] == 1
    proof['preauthorized'] = preauthorized
    if not preauthorized:
        for g in (b, a):
            approve_ai(g)
    if route(a)[3] == 1:
        a.launch('ai & voice', 8, 3)
        assert settings(a)[117] == 1
        a.key('right')
        a.key('ret')
        wait_value(lambda: settings(a), lambda s: s[5] == 1, 'provider choices', 15)
        a.key('end')
        a.key('ret')
        wait_value(lambda: settings(a), lambda s: s[117] == 0, 'Prefer local persisted', 15)
    # Keep Settings active until closed. After Escape the desktop owns the same pixels.
    windows = lambda: ssh.native.read(a, 'INFINITY_WINDOW_CONTROL_SNAPSHOT', 81)
    chrome = windows()
    if chrome[56]:
        if a.state()[4] != 8:
            a.launch('ai & voice', 8, 3)
        a.return_to_desktop(a.state())
        wait_value(windows, lambda w: not w[56], 'Settings closed', 20)
    a.wait(lambda s: s[4] == 5 and s[71] == 0, 'desktop without Command Window', 30)
    proof['ready'] = wait_value(lambda: route(a), lambda s: s[3] == 3, 'automatic paired provider discovery', 90)
    for g in (a, b):
        assert g.state()[26] == 1 and ssh.client_state(g)[2] == 0
    print('Connected', proof['ready'], flush=True)
    proof['requests'] = []
    for index, prompt in enumerate(('What is the capital of France?', 'Name a river in that city.'), 1):
        a.key('ctrl', 'j')
        before = wait_value(lambda: widget(a), lambda w: w[4] == 2 and w[10] and w[42] == 3 and not w[5], 'Hermes composer focused', 20)
        a.text(prompt)
        composed = wait_value(lambda: widget(a), lambda w: w[5:7] == (len(prompt), len(prompt)), 'complete draft', 20)
        previous = remote_advice(b, proof)[3]
        if index == 1:
            a.key('ret')
        else:
            x, y, width, height = composed[24:28]
            ssh.native.adaptive_click(a, x + width // 2, y + height // 2)
        admitted = wait_value(lambda: widget(a), lambda w: w[14] == before[14] + 1 and w[5] == 0, 'desktop submission', 20)
        terminal = wait_value(lambda: remote_advice(b, proof), lambda r: r[3] > previous and r[12] == 0, 'provider completed inference', 165)
        assert terminal[5] == 2 and terminal[8] > 0 and terminal[10] == 0 and terminal[11] > 0, terminal
        result = wait_value(lambda: widget(a), lambda w: w[9] != 1, 'response delivered', 30)
        assert result[9] == 2 and result[14] == admitted[14] and not result[5], result
        client, provider = route(a), route(b)
        assert client[5] == provider[14] == index and client[6] == 0 and provider[7] == terminal[3]
        assert client[10:12] == provider[10:12] and client[10] == terminal[11] and client[11] != 0
        assert a.state()[71] == 0 and ssh.client_state(a)[2] == 0
        assert ssh.client_state(b)[2] == 0
        assert not windows()[56] and not windows()[20]
        proof['requests'].append(dict(submission='enter' if index == 1 else 'click', client=client,
            provider=provider, inference=terminal, widget=result, provider_mode=b.state()[4]))
        a.wait(lambda s: s[2] > result[2] + 2, 'desktop presentation after delivery')
        a.screenshot(f'paired-widget-{index}')
        print('Delivered', index, client[10], flush=True)
    b.screenshot('widget-provider')
    a.key('esc')
    a.select_peer('nodes')
    for key in ('right', 'right', 'right', 'down', 'down', 'down', 'ret'):
        a.key(key)
    proof['revoked'] = wait_value(lambda: route(a), lambda s: s[4] == 1 and s[3] == 2, 'revoked peer no longer ready', 25)
    assert widget(a)[10] == 0
    proof['automated_checks_passed'] = True
    proof['visual_review_required'] = True

# ------------------------=
# FUNC: main
# DESC: Boots installed nodes, pairs them with explicit consent, and verifies provider execution and reply delivery.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE') == '1'
    parser = argparse.ArgumentParser()
    parser.add_argument('--resume', type=Path)
    parser.add_argument('--paired-source', type=Path)
    parser.add_argument('--widget', action='store_true')
    parser.add_argument('--lite-disk', type=Path, required=True)
    parser.add_argument('--lite-kernel', type=Path, required=True)
    parser.add_argument('--provider-disk', type=Path, required=True)
    parser.add_argument('--provider-kernel', type=Path, required=True)
    args = parser.parse_args()
    work = args.resume.resolve() if args.resume else ROOT / 'builds/validation/lite-paired' / os.environ['INFINITY_BUILD_ID']
    assert work.is_relative_to(ROOT / 'builds/validation/lite-paired')
    work.mkdir(parents=True, exist_ok=bool(args.resume))
    previous = {}
    if args.widget:
        assert bool(args.paired_source) != bool(args.resume)
    if args.paired_source:
        assert args.widget and not args.resume
        previous = json.loads((args.paired_source / 'result.json').read_text())
        assert previous['accepted']
        for i, disk in enumerate((args.lite_disk, args.provider_disk), 1):
            assert disk.resolve() == (args.paired_source / str(i) / f'node-{i}/installed.raw').resolve()
    if args.resume and (work / 'result.json').exists():
        previous = json.loads((work / 'result.json').read_text())
        if args.widget:
            assert previous.get('widget_fixture') and not previous.get('accepted')
        (work / 'result.json').rename(work / ('prior-' + os.environ['INFINITY_BUILD_ID'] + '.json'))
    proof = dict(accepted=False, installed=True, provider_fixture_reused=True, build_id=os.environ['INFINITY_BUILD_ID'])
    proof['widget_fixture'] = args.widget
    guests = []
    with socket.socket() as port:
        port.bind(('127.0.0.1', 0))
        mesh_port = port.getsockname()[1]
    try:
        for number, arch, disk, kernel, ram in ((1, 'x86_64', args.lite_disk, args.lite_kernel, 8192),
                (2, 'aarch64', args.provider_disk, args.provider_kernel, 20480)):
            folder = work / str(number)
            artifacts = folder / 'artifacts'
            if not args.resume:
                artifacts.mkdir(parents=True)
                clone(kernel.resolve(), artifacts / 'installed-kernel.elf')
                (artifacts / 'kernel.elf').symlink_to(artifacts / 'installed-kernel.elf')
            guest = Guest(folder, number, f'/opt/homebrew/share/qemu/edk2-{arch}-code.fd',
                                  reuse=bool(args.resume), memory_mb=ram, width=1024, height=768, arch=arch,
                                  acceleration='hvf' if arch == 'aarch64' else 'tcg', cpu_count=4 if arch == 'aarch64' else 1)
            if not args.resume:
                clone(disk.resolve(), guest.disk)
            if args.resume and args.widget:
                assert work != disk.resolve().parents[2]
                clone(kernel.resolve(), artifacts / 'installed-kernel.elf')
            if args.widget or (number == 2 and not args.resume):
                subprocess.run(['python3', 'tools/update-installed-clone.py', str(guest.disk),
                                str(artifacts / 'installed-kernel.elf'), '--apply',
                                '--verify-write-ranges-only'], cwd=ROOT, check=True)
            if args.widget or number == 1 or args.resume:
                subprocess.run(['python3', 'tools/update-installed-clone.py', str(guest.disk),
                                str(artifacts / 'installed-kernel.elf'), '--verify-only'], cwd=ROOT, check=True)
            proof.setdefault('resources', {})[str(number)] = dict(architecture=arch, memory_mib=ram, cpus=guest.cpu_count)
            guest.boot_timeout_seconds = 600
            guest.fast_commands = True
            guests.append(guest)
        # Initial onboarding uses NAT. Existing identities are preserved on both clones.
        for guest in guests:
            identity = previous.get(f'node{guest.number}')
            if args.widget:
                assert identity and identity.get('cold_boot_identity')
            if not identity or not identity.get('cold_boot_identity'):
                identity = guest.onboard()
                guest.stop()
            proof[f'node{guest.number}'] = identity
            guest.mesh_port = mesh_port
        assert proof['node1']['node_id'] != proof['node2']['node_id']
        for guest in guests:
            guest.boot(False)
        for guest in guests:
            guest.authenticate()
            assert guest.state()[3] == 1
            if args.widget and guest.state()[71]:
                # A previously authenticated test disk may restore its old terminal at sign-in.
                chrome = ssh.native.read(guest, 'INFINITY_WINDOW_CONTROL_SNAPSHOT', 81)
                assert chrome[20] == 1
                ssh.native.adaptive_click(guest, chrome[30], chrome[31])
                guest.wait(lambda s: s[71] == 0, 'dismiss restored terminal without running any command', 20)
            devices = guest.qmp('query-block')
            assert not any(d.get('removable') and d.get('inserted') for d in devices)
        a, b = guests
        retained_trust = all(g.state()[25] == 1 for g in guests)
        if retained_trust:
            for guest in guests:
                guest.wait(lambda s: s[24] == 1 and s[29] == 1, 'persisted peer reconnected')
            proof['retained_trust'] = True
            if args.widget and all(route(g)[4] == 2 for g in guests) and route(a)[3] != 1:
                widget_acceptance(a, b, proof, preauthorized=True)
                return
            for guest in guests:
                guest.select_peer('nodes')
            if args.widget:
                widget_acceptance(a, b, proof)
                return
        else:
            assert not args.widget, "Widget test requires existing trusted membership"
            with ThreadPoolExecutor(max_workers=2) as workers:
                list(workers.map(lambda g: g.configure_peer('network', False), guests))
            a, b = guests
            for guest in guests:
                guest.wait(lambda s: s[24] == 1 and s[22] == 0, 'peer discovered')
                guest.select_peer('nodes')
                guest.key('right')
            a.key('down'); a.key('ret')
            states = [g.wait(lambda s: s[36] != 0, 'pairing transaction') for g in guests]
            assert states[0][37] == states[1][37] and states[0][40:48] == states[1][40:48]
            with ThreadPoolExecutor(max_workers=2) as workers:
                list(workers.map(lambda item: item[0].confirm_peer(item[1], item[2]),
                                 [(a, states[0], 2), (b, states[1], 3)]))
            for guest in guests:
                guest.wait(lambda s: s[25] == 1, 'trusted pairing')
        if not retained_trust:
            a.key('left')
        for _ in range(3): a.key('down')
        a.key('ret')
        for guest in guests:
            guest.wait(lambda s: s[26] == 1, 'established session')
        with ThreadPoolExecutor(max_workers=2) as workers:
            list(workers.map(lambda item: item[0].approve_membership(item[1]), [item for item in [(a, 0), (b, 0 if retained_trust else 1)] if item[0].state()[27] != 1]))
        for guest in guests:
            guest.wait(lambda s: s[27] == 1 and s[28] == 0 and s[22] == 0, 'enabled mesh membership')
            guest.key('esc')
            guest.launch('command', 5)
        b.command('ssh enable')
        ssh.wait_state(b, lambda s: s[3:5] == (1, 1))
        connect_command = 'fabric chat ms9node01@' + proof['node2']['node_id']
        a.command(connect_command)
        for attempt in range(8):
            wait_auth(a, b, 2, 'provider host key', proof)
            if attempt == 7:
                break
            a.key('esc')
            wait_value(lambda: ssh.client_state(a), lambda s: s[2] == 0, 'cancelled unaccepted host key')
            a.key('up')
            a.wait(lambda s: s[71] == len(connect_command) + 1, 'recall exact connection command')
            a.key('ret')
            a.wait(lambda s: s[71] == 1, 'connection command consumed')
        a.key('y')
        wait_auth(a, b, 3, 'provider authentication', proof)
        private_password(a)
        wait_auth(a, b, 5, 'authenticated provider', proof)
        proof['requests'] = []
        proof['provider_mode_before_requests'] = b.state()[4]
        for prompt in ('ai ask Explain why the sky appears blue in one short sentence.',
                       'ai ask What causes a rainbow? Reply in one short sentence.'):
            before = ssh.console_state(b)
            incoming = ssh.client_state(a)
            previous_turn = remote_advice(b, proof)[3]
            remote_text(a, prompt); a.key('ret')
            running = wait_value(lambda: remote_advice(b, proof),
                                 lambda s: s[3] > previous_turn and s[12] == 1, 'provider acquired remote inference lease')
            done = wait_value(lambda: ssh.console_state(b),
                lambda s: s[3] > before[3] and any(s[12+i*9] > before[12+i*9] for i in range(4)),
                'provider AI command admitted', 120)
            received = wait_value(lambda: ssh.client_state(a),
                                  lambda s: s[2] == 5 and s[3] > incoming[3], 'reply delivered')
            finished = [i for i in range(4) if done[12+i*9] > before[12+i*9]]
            assert all(done[13+i*9] == 0 for i in finished), done
            released = wait_value(lambda: remote_advice(b, proof),
                                  lambda s: s[3] == running[3] and s[12] == 0, 'provider inference terminal state', 180)
            assert released[5] == 2 and released[10] == 0 and released[11] > 0, dict(stage='nonempty completed native reply', state=released)
            delivered = wait_value(lambda: ssh.client_state(a),
                                   lambda s: s[2] == 5 and s[3] > received[3], 'post-inference output delivered')
            rendered = await_remote_render(a)
            proof['requests'].append(dict(rendered=rendered, provider_desktop_mode=b.state()[4], provider_before=before, provider_after=done,
                                          inference_running=running, inference_released=released,
                                          client_before=incoming, client_admitted=received, client_after=delivered))
            a.screenshot('paired-ai-response-' + str(len(proof['requests'])))
        assert proof['requests'][-1]['provider_desktop_mode'] in (9, 10), 'provider must remain locked during remote completion'
        if proof['provider_mode_before_requests'] not in (9, 10):
            assert proof['requests'][-1]['inference_released'][14] > 0, 'desktop cancellation boundary must be exercised'
        b.screenshot('locked-provider-after-remote-reply')
        if ssh.client_state(a)[2] == 5:
            a.key('ctrl', 'bracket_right')
            wait_value(lambda: ssh.client_state(a), lambda s: s[2] == 0, 'clean disconnect')
            proof['session_end'] = 'operator_disconnect'
        else:
            ended = ssh.state(b)
            assert ended[6] == 0 and ended[10] >= 1 and ended[11] == 5, ended
            proof['session_end'] = 'documented_authenticated_lifetime'
            proof['session_end_state'] = ended
        proof['automated_checks_passed'] = True
        proof['visual_review_required'] = True
    except BaseException as error:
        proof['failure'] = str(error)
        for guest in guests:
            if guest.process is not None and guest.process.poll() is None:
                try:
                    proof[f'node{guest.number}_state'] = guest.state()
                    guest.screenshot('failed-transition')
                    if args.widget:
                        proof[f'node{guest.number}_route'] = route(guest)
                        proof[f'node{guest.number}_widget'] = widget(guest)
                        proof[f'node{guest.number}_settings'] = settings(guest)
                    proof[f'node{guest.number}_ssh'] = ssh.state(guest)
                    proof[f'node{guest.number}_local_operation'] = ssh.native.read(guest, 'INFINITY_NODE_LOCAL_DIAGNOSTIC_SNAPSHOT', 32)
                except Exception:
                    pass
        raise
    finally:
        for guest in guests: guest.stop()
        (work / 'result.json').write_text(json.dumps(proof, indent=2) + '\n')
        print(json.dumps(dict(evidence=str(work), accepted=proof['accepted'], automated_checks_passed=proof.get('automated_checks_passed', False), visual_review_required=proof.get('visual_review_required', False))), flush=True)

if __name__ == '__main__':
    main()

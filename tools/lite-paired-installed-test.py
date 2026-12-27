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
# FUNC: private_password
# DESC: Submits a fixture credential only into the verified private SSH password state, without per-character rendering delays or logging its contents.
# ------------------=
def private_password(guest):
    assert ssh.client_state(guest)[2] == 3
    events = []
    for char in 'MeshProof901':
        codes = (['shift'] if char.isupper() else []) + [char.lower()]
        for down, keys in ((True, codes), (False, list(reversed(codes)))):
            events.extend({'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': key}}} for key in keys)
    events.extend({'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': 'ret'}}} for down in (True, False))
    guest.qmp('input-send-event', {'events': events})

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
# FUNC: clone
# DESC: Clones a private fixture without writing its original disk or allocating a full second copy.
# ------------------=
def clone(source, target):
    target.unlink(missing_ok=True)
    subprocess.run(['cp', '-c', str(source), str(target)], check=True)

# ------------------------=
# FUNC: main
# DESC: Boots installed nodes, pairs them with explicit consent, and verifies provider execution and reply delivery.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE') == '1'
    parser = argparse.ArgumentParser()
    parser.add_argument('--resume', type=Path)
    parser.add_argument('--lite-disk', type=Path, required=True)
    parser.add_argument('--lite-kernel', type=Path, required=True)
    parser.add_argument('--provider-disk', type=Path, required=True)
    parser.add_argument('--provider-kernel', type=Path, required=True)
    args = parser.parse_args()
    work = args.resume.resolve() if args.resume else ROOT / 'builds/validation/lite-paired' / os.environ['INFINITY_BUILD_ID']
    assert work.is_relative_to(ROOT / 'builds/validation/lite-paired')
    work.mkdir(parents=True, exist_ok=bool(args.resume))
    previous = {}
    if args.resume and (work / 'result.json').exists():
        previous = json.loads((work / 'result.json').read_text())
        (work / 'result.json').rename(work / ('prior-' + os.environ['INFINITY_BUILD_ID'] + '.json'))
    proof = dict(accepted=False, installed=True, provider_fixture_reused=True)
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
                                  acceleration='hvf' if arch == 'aarch64' else 'tcg')
            if not args.resume:
                clone(disk.resolve(), guest.disk)
            if number == 2 and not args.resume:
                subprocess.run(['python3', 'tools/update-installed-clone.py', str(guest.disk),
                                str(artifacts / 'installed-kernel.elf'), '--apply',
                                '--verify-write-ranges-only'], cwd=ROOT, check=True)
            else:
                subprocess.run(['python3', 'tools/update-installed-clone.py', str(guest.disk),
                                str(artifacts / 'installed-kernel.elf'), '--verify-only'], cwd=ROOT, check=True)
            guest.boot_timeout_seconds = 600
            guest.fast_commands = True
            guests.append(guest)
        # Initial onboarding uses NAT. Existing identities are preserved on both clones.
        for guest in guests:
            identity = previous.get(f'node{guest.number}')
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
            devices = guest.qmp('query-block')
            assert not any(d.get('removable') and d.get('inserted') for d in devices)
        a, b = guests
        retained_trust = all(g.state()[25] == 1 for g in guests)
        if retained_trust:
            for guest in guests:
                guest.wait(lambda s: s[24] == 1 and s[29] == 1, 'persisted peer reconnected')
                guest.select_peer('nodes')
            proof['retained_trust'] = True
        else:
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
        a.command('fabric chat ms9node01@' + proof['node2']['node_id'])
        wait_value(lambda: ssh.client_state(a), lambda s: s[2] == 2, 'provider host key')
        a.key('y')
        wait_value(lambda: ssh.client_state(a), lambda s: s[2] == 3, 'provider authentication')
        private_password(a)
        wait_value(lambda: ssh.client_state(a), lambda s: s[2] == 5, 'authenticated provider')
        proof['requests'] = []
        for prompt in ('ai ask Explain why the sky appears blue in one short sentence.',
                       'ai ask What causes a rainbow? Reply in one short sentence.'):
            before = ssh.console_state(b)
            incoming = ssh.client_state(a)
            remote_text(a, prompt); a.key('ret')
            done = wait_value(lambda: ssh.console_state(b),
                lambda s: s[3] > before[3] and any(s[12+i*9] > before[12+i*9] for i in range(4)),
                'provider AI command completed', 900)
            received = wait_value(lambda: ssh.client_state(a),
                                  lambda s: s[2] == 5 and s[3] > incoming[3], 'reply delivered')
            finished = [i for i in range(4) if done[12+i*9] > before[12+i*9]]
            assert all(done[13+i*9] == 0 for i in finished), done
            proof['requests'].append(dict(provider_before=before, provider_after=done,
                                          client_before=incoming, client_after=received))
            a.screenshot('paired-ai-response-' + str(len(proof['requests'])))
        a.key('ctrl', 'bracket_right')
        wait_value(lambda: ssh.client_state(a), lambda s: s[2] == 0, 'clean disconnect')
        proof['accepted'] = True
    except BaseException as error:
        proof['failure'] = str(error)
        for guest in guests:
            if guest.process is not None and guest.process.poll() is None:
                try:
                    proof[f'node{guest.number}_state'] = guest.state()
                    guest.screenshot('failed-transition')
                    proof[f'node{guest.number}_local_operation'] = ssh.native.read(guest, 'INFINITY_NODE_LOCAL_DIAGNOSTIC_SNAPSHOT', 32)
                except Exception:
                    pass
        raise
    finally:
        for guest in guests: guest.stop()
        (work / 'result.json').write_text(json.dumps(proof, indent=2) + '\n')
        print(json.dumps(dict(evidence=str(work), accepted=proof['accepted'])), flush=True)

if __name__ == '__main__':
    main()

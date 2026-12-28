"""Installed-OS acceptance through real input and read-only binary debugger state.

Never parses guest terminal text. Only fresh, harness-owned disks are modified.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import hashlib
import pathlib
import re
import shutil
import socket
import struct
import subprocess
import time

CONSOLE_COMMAND_CAPACITY = 512

ROOT = pathlib.Path(__file__).resolve().parents[1]

# ------------------------=
# FUNC: symbol
# DESC: Resolves debugger addresses from ELF metadata, not from guest prose or source assertions.
# ------------------=
def symbol(elf, name):
    data = elf.read_bytes()
    assert data[:6] == b"\x7fELF\x02\x01"
    offset = struct.unpack_from("<Q", data, 40)[0]
    size, count = struct.unpack_from("<HH", data, 58)
    sections = [struct.unpack_from("<IIQQQQIIQQ", data, offset + i * size) for i in range(count)]
    for section in sections:
        if section[1] != 2:
            continue
        strings = sections[section[6]]
        table = data[strings[4]:strings[4] + strings[5]]
        for at in range(section[4], section[4] + section[5], section[9]):
            label, _, _, _, address, length = struct.unpack_from("<IBBHQQ", data, at)
            if table[label:table.index(0, label)] == name.encode():
                return address, length
    raise AssertionError({"missing_debug_metadata": name, "elf": str(elf)})

class Guest:
    # ------------------------=
    # FUNC: __init__
    # DESC: Creates one isolated machine with a unique blank disk and independently booted installed generation.
    # ------------------=
    def __init__(self, work, number, firmware, reuse=False, width=2048, height=2048, memory_mb=4096,
                 arch="x86_64", acceleration="tcg", apple_gpu=False, cpu_count=None):
        assert arch in ("x86_64", "aarch64") and acceleration in ("tcg", "hvf")
        if apple_gpu and (arch, acceleration) != ("aarch64", "hvf"):
            raise ValueError("Apple paravirtual graphics requires an ARM HVF guest")
        self.apple_gpu = apple_gpu
        self.arch, self.acceleration = arch, acceleration
        self.cpu_count = cpu_count if cpu_count is not None else (2 if arch == "aarch64" else 1)
        assert 1 <= self.cpu_count <= 16
        self.work = work / f"node-{number}"
        if not reuse:
            self.work.mkdir()
        self.number = number
        self.firmware = firmware
        self.disk = self.work / "installed.raw"
        if reuse:
            assert self.disk.is_file() and self.disk.stat().st_size in (32 * 1024**3, 64 * 1024**3)
        else:
            with self.disk.open("xb") as stream:
                stream.truncate(32 * 1024**3)
        self.process = None
        self.channel = None
        self.capture = 0
        self.mesh_port = None
        self.mesh_connect = False
        self.width, self.height = width, height
        assert 512 <= memory_mb <= 32768
        self.memory_mb = memory_mb
        self.last_pairing = None
        self.last_remote = None
        self.input_latency_ns = []
        self.fast_commands = False
        self.boot_timeout_seconds = 120

    # ------------------------=
    # FUNC: boot
    # DESC: Boots either original installer media or disk alone; cold boot always creates a new emulator process.
    # ------------------=
    def boot(self, installer):
        assert self.process is None
        self.installer = installer
        elf = self.work.parent / "artifacts" / ("kernel.elf" if installer else "installed-kernel.elf")
        self.address, self.length = symbol(elf, "INFINITY_DIAGNOSTIC_SNAPSHOT")
        try:
            self.compute_address, self.compute_length = symbol(elf, "INFINITY_COMPUTE_DIAGNOSTIC_SNAPSHOT")
        except AssertionError:
            self.compute_address, self.compute_length = None, 0
        self.frames_address, self.frames_length = symbol(elf, "INFINITY_DIAGNOSTIC_FRAMES")
        qmp = self.work / "qmp.sock"
        qmp.unlink(missing_ok=True)
        self.log = (self.work / ("installer.log" if installer else "installed.log")).open("ab")
        command = ["qemu-system-x86_64", "-machine", "pc", "-cpu", "max", "-smp", str(self.cpu_count), "-m", f"{self.memory_mb}M",
                   "-vga", "none", "-device", f"VGA,xres={self.width},yres={self.height},xmax={self.width},ymax={self.height}",
                   "-drive", f"if=pflash,format=raw,readonly=on,file={self.firmware}",
                   "-drive", f"if=ide,index=0,format=raw,file={self.disk}",
                   "-netdev", (f"socket,id=net,{'listen' if self.number == 1 and not self.mesh_connect else 'connect'}=127.0.0.1:{self.mesh_port}" if self.mesh_port else "user,id=net"), "-device", f"e1000,netdev=net,mac=02:00:00:00:09:{self.number:02x}",
                   "-object", "rng-random,id=rng0,filename=/dev/urandom", "-device", "virtio-rng-pci,rng=rng0",
                   "-qmp", f"unix:{qmp},server=on,wait=off", "-display", "none", "-serial", "stdio", "-no-reboot"]
        if self.arch == "aarch64":
            command = ["qemu-system-aarch64", "-machine", "virt", "-accel", self.acceleration,
                       "-cpu", "host" if self.acceleration == "hvf" else "max", "-smp", str(self.cpu_count),
                       "-m", f"{self.memory_mb}M", "-bios", self.firmware,
                       "-device", "ramfb", "-device", "virtio-rng-pci",
                       "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-mouse",
                       "-device", "virtio-scsi-pci", "-drive", f"if=none,id=disk,format=raw,file={self.disk}",
                       "-device", "scsi-hd,drive=disk,bootindex=1",
                       "-netdev", (f"socket,id=net,connect=127.0.0.1:{self.mesh_port}" if self.mesh_port else "user,id=net"),
                       "-device", f"e1000,netdev=net,mac=02:00:00:00:09:{self.number:02x}",
                       "-qmp", f"unix:{qmp},server=on,wait=off", "-display", "none",
                       "-serial", "stdio", "-monitor", "none", "-no-reboot"]
            if self.apple_gpu:
                command += ["-device", "apple-gfx-pci,id=fabric_gpu"]
            if installer:
                command += ["-drive", f"if=none,id=cd,format=raw,media=cdrom,file={self.work.parent / 'artifacts/installer.iso'}",
                            "-device", "scsi-cd,drive=cd,bootindex=0"]
        elif installer:
            command += ["-cdrom", str(self.work.parent / "artifacts/installer.iso"), "-boot", "order=d"]
        else:
            command += ["-boot", "order=c"]
        self.process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log)
        deadline = time.monotonic() + 15
        while not qmp.exists():
            assert self.process.poll() is None and time.monotonic() < deadline
            time.sleep(.1)
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(20)
        self.sock.connect(str(qmp))
        self.channel = self.sock.makefile("rwb")
        json.loads(self.channel.readline())
        self.qmp("qmp_capabilities")
        if self.apple_gpu:
            devices = [device for bus in self.qmp("query-pci") for device in bus["devices"]
                       if device.get("qdev_id") == "fabric_gpu"]
            assert len(devices) == 1
            identity = devices[0]["id"]
            assert (identity["vendor"], identity["device"]) == (0x106B, 0xEEEE)
            (self.work / "paravirtual-gpu.json").write_text(json.dumps({
                "pci_identity": identity,
                "installer_attached": installer,
                "guest_compute_verified": False,
            }, indent=2))

    # ------------------------=
    # FUNC: qmp
    # DESC: Uses structured QEMU management results for input and read-only memory capture.
    # ------------------=
    def qmp(self, command, arguments=None):
        self.channel.write(json.dumps({"execute": command, "arguments": arguments or {}}).encode() + b"\n")
        self.channel.flush()
        while True:
            response = json.loads(self.channel.readline())
            if "error" in response:
                raise AssertionError(response)
            if "return" in response:
                return response["return"]

    # ------------------------=
    # FUNC: memory
    # DESC: Reads a fixed exported diagnostic region without writing guest memory or granting guest authority.
    # ------------------=
    def memory(self, address, size):
        target = self.work / "capture.bin"
        self.qmp("pmemsave", {"val": address, "size": size, "filename": str(target)})
        result = target.read_bytes()
        assert len(result) == size
        return result

    # ------------------------=
    # FUNC: state
    # DESC: Rejects incomplete snapshots and decodes actual UI and service values.
    # ------------------=
    def state(self):
        values = struct.unpack("<512Q", self.memory(self.address, self.length))
        if values[0] != 0x494e464449414731 or values[1] != 1 or values[2] & 1 or values[2] != values[511]:
            return None
        lifecycle = values[32:37] + values[56:68]
        if lifecycle != self.last_pairing:
            self.last_pairing = lifecycle
            with (self.work / "pairing-lifecycle.jsonl").open("a") as trace:
                trace.write(json.dumps({"clock": values[10], "flags": values[9], "editor": values[54:56], "view": values[32:48], "lifecycle": values[56:68]}) + "\n")
        remote = (values[4], values[26], *values[50:54], *values[72:77], *values[87:91])
        if remote != self.last_remote:
            self.last_remote = remote
            with (self.work / "remote-lifecycle.jsonl").open("a") as trace:
                trace.write(json.dumps({"clock": values[10], "mode": values[4],
                    "local_node_suffix": f"{values[19]:016x}", "peer_suffix": f"{values[35]:016x}",
                    "secure_sessions": values[26], "transport_errors": values[50:54],
                    "submitted_request": values[72], "collected_request": values[73],
                    "correlation": values[74], "causation": values[75], "completion": values[76],
                    "grant": values[87], "revoked": values[88], "grant_deadline": values[89],
                    "grant_operation": values[90]}) + "\n")
        return values

    # ------------------------=
    # FUNC: compute_state
    # DESC: Decodes the read-only authoritative compute lifecycle snapshot without parsing Console or GUI prose.
    # ------------------=
    def compute_state(self):
        if self.compute_address is None:
            return None
        values = struct.unpack("<256Q", self.memory(self.compute_address, self.compute_length))
        if values[0] != 0x494e46434f4d3131 or values[1] != 1 or values[2] & 1 or values[2] != values[255]:
            return None
        return values

    # ------------------------=
    # FUNC: wait_compute
    # DESC: Waits on a bounded structured compute predicate and captures visual/runtime evidence on failure.
    # ------------------=
    def wait_compute(self, predicate, label, timeout=120):
        deadline = time.monotonic() + timeout
        last = None
        while time.monotonic() < deadline:
            assert self.process.poll() is None, {"stage": label, "exit": self.process.returncode}
            last = self.compute_state()
            if last is not None and predicate(last):
                print(json.dumps({"node": self.number, "stage": label, "snapshot": last[2]}), flush=True)
                return last
            time.sleep(.25)
        self.screenshot("compute-failure")
        raise AssertionError({"stage": label, "compute_state": last})

    # ------------------------=
    # FUNC: wait
    # DESC: Waits on a bounded behavioral predicate and records the exact final binary state on failure.
    # ------------------=
    def wait(self, predicate, label, timeout=120):
        deadline = time.monotonic() + timeout
        last = None
        while time.monotonic() < deadline:
            assert self.process.poll() is None, {"stage": label, "exit": self.process.returncode}
            last = self.state()
            if last is not None and predicate(last):
                if label != "guest input-loop progress":
                    print(json.dumps({"node": self.number, "stage": label, "snapshot": last[2]}), flush=True)
                return last
            time.sleep(.25)
        self.screenshot("failure")
        self.frame_report("failure")
        # Preserve the actual failed predicate before any optional diagnostics.
        # HVF register inspection can block indefinitely on a running vCPU.
        (self.work / "failure-state.json").write_text(json.dumps({
            "stage": label, "state": last}))
        raise AssertionError({"stage": label, "state": last})

    # ------------------------=
    # FUNC: frame_report
    # DESC: Captures measured guest frame samples without treating telemetry availability as performance acceptance.
    # ------------------=
    def frame_report(self, label):
        self.qmp("stop")
        try:
            values = struct.unpack("<10802Q", self.memory(self.frames_address, self.frames_length))
        finally:
            self.qmp("cont")
        if values[0] != 1:
            return {"sample_count": 0, "available": False, "performance_acceptance": False}
        latest = values[1]
        samples = []
        for index in range(3600):
            sequence, duration, timestamp = values[2 + index * 3:5 + index * 3]
            if max(1, latest - 3599) <= sequence <= latest and (sequence - 1) % 3600 == index and duration != 0xffffffffffffffff:
                samples.append(duration)
        samples.sort()
        report = {"boundary": "LIVE INSTALLER QEMU OBSERVATION" if self.installer else "INSTALLED QEMU OBSERVATION", "latest_sequence": latest,
                  "sample_count": len(samples), "performance_acceptance": False}
        if samples:
            report.update({"average_ns": sum(samples) // len(samples),
                           "p95_ns": samples[(len(samples) * 95 + 99) // 100 - 1],
                           "worst_ns": samples[-1]})
        (self.work / f"{label}-frames.json").write_text(json.dumps(report, indent=2))
        return report

    # ------------------------=
    # FUNC: key
    # DESC: Sends a real make/break event and applies backpressure against actual guest event-loop progress.
    # ------------------=
    def key(self, *codes):
        before = self.state()
        self.qmp("send-key", {"keys": [{"type": "qcode", "data": code} for code in codes], "hold-time": 150})
        animation_submission = (before is not None and before[4] in (9, 10)
                                and before[8] == 1 and codes == ("ret",))
        if before is not None and not animation_submission and not (before[4] == 3 and before[5] == 6 and codes == ("ret",)):
            self.wait(lambda state: state[2] >= before[2] + 4, "guest input-loop progress", timeout=30)
        else:
            time.sleep(.5)

    # ------------------------=
    # FUNC: text
    # DESC: Types a bounded ASCII operator command through the actual guest keyboard path.
    # ------------------=
    def text(self, value):
        aliases = {" ": "spc", "-": "minus", ".": "dot", "=": "equal", "/": "slash"}
        shifted = {"@": "2", ":": "semicolon", "?": "slash", "%": "5", "&": "7", "_": "minus"}
        initial = self.state()
        fast = self.fast_commands and initial is not None and initial[4] == 5 and initial[71] != 0
        if fast:
            assert len(value) <= CONSOLE_COMMAND_CAPACITY - initial[71]
        batch = []
        batch_codes = set()
        for index, character in enumerate(value):
            if character in shifted:
                codes = ("shift", shifted[character])
            elif character.isupper():
                codes = ("shift", character.lower())
            else:
                codes = (aliases.get(character, character),)
            if fast:
                for down, ordered in ((True, codes), (False, tuple(reversed(codes)))):
                    batch.extend({"type": "key", "data": {"down": down,
                                 "key": {"type": "qcode", "data": code}}} for code in ordered)
                batch_codes.update(codes)
                if (index + 1) % 4 != 0 and index + 1 != len(value):
                    continue
                try:
                    self.qmp("input-send-event", {"events": batch})
                    expected = initial[71] + index + 1
                    accepted = self.wait(lambda state: state[71] >= expected,
                                         "acknowledged command batch", timeout=30)
                    assert accepted[71] == expected and accepted[4] == initial[4]
                finally:
                    self.qmp("input-send-event", {"events": [
                        {"type": "key", "data": {"down": False, "key": {"type": "qcode", "data": code}}}
                        for code in sorted(batch_codes)]})
                batch.clear()
                batch_codes.clear()
                continue
            before = self.state()
            if before is None or before[71] == 0:
                self.key(*codes)
                continue
            started = time.monotonic_ns()
            self.qmp("send-key", {"keys": [{"type": "qcode", "data": code} for code in codes], "hold-time": 150})
            accepted = self.wait(lambda state: state[71] > before[71], "accepted non-secret input", timeout=30)
            assert accepted[71] == before[71] + 1 and accepted[4] == before[4]
            self.input_latency_ns.append(time.monotonic_ns() - started)
        if fast:
            expected = initial[71] + len(value)
            accepted = self.wait(lambda state: state[71] >= expected, "bounded rapid command accepted", timeout=30)
            assert accepted[71] == expected and accepted[4] == initial[4]

    # ------------------------=
    # FUNC: screenshot
    # DESC: Captures the actual display for manual visual review, not a rendered-text success oracle.
    # ------------------=
    def screenshot(self, label):
        target = self.work / f"{label}.ppm"
        self.qmp("screendump", {"filename": str(target)})
        return target

    # ------------------------=
    # FUNC: install
    # DESC: Navigates the unmodified installer and verifies destructive focus and completion from actual state transitions.
    # ------------------=
    def install(self):
        self.boot(True)
        self.wait(lambda state: state[4] == 0 and state[3] == 0, "live startup", self.boot_timeout_seconds)
        self.text("1")
        self.key("ret")
        self.wait(lambda state: state[4] == 3 and state[5] == 0, "wizard welcome")
        for step in range(7):
            state = self.wait(lambda state: state[5] == step, f"installer step {step}")
            if step == 6:
                assert state[6] == 0, "Destructive confirmation must default to Cancel"
                self.screenshot("erase-confirmation")
            for _ in range(5):
                if state[6] == 1:
                    break
                self.key("tab")
                state = self.wait(lambda value: value[6] != state[6], "focus advanced")
            assert state[6] == 1
            if getattr(self, "installer_clicks", False):
                self.installer_click(step)
            else:
                self.key("ret")
            # TCG verification reads the complete installed kernel. This is a
            # host acceptance bound, not a guest protocol/authority deadline.
            # ------------------------=
            # FUNC: advanced
            # DESC: Rejects terminal installer failure immediately rather than repeatedly polling an impossible success transition.
            # ------------------=
            def advanced(state):
                assert state[5] != 9, {"installer_failed_at_step": step, "state": state}
                return state[5] > step
            self.wait(advanced, f"advance {step}", getattr(self,"install_timeout_seconds",900) if step == 6 else 300)
        terminal = self.wait(lambda state: state[5] in (8, 9), "installation finished", getattr(self,"install_timeout_seconds",300))
        assert terminal[5] == 8, {"installer_failed_after_copy_started": terminal}
        self.screenshot("installed-complete")
        self.stop()
        self.boot(False)
        self.wait(lambda state: state[3] == 1 and state[4] == 4, "detached-media installed onboarding", max(180, self.boot_timeout_seconds))
        self.screenshot("detached-onboarding")

    # ------------------------=
    # FUNC: installer_click
    # DESC: Moves the real PS/2 pointer to a primary action and verifies exactly one transition on press, even without release.
    # ------------------=
    def installer_click(self, step):
        target = (655, 838) if step == 0 else (680, 848) if step == 1 else (660, 857)
        if step == 6:
            target = (625, 568)
        for _ in range(45):
            state = self.state()
            dx, dy = target[0] - state[13], target[1] - state[14]
            if abs(dx) < 6 and abs(dy) < 6:
                break
            events = [{"type": "rel", "data": {"axis": axis, "value": max(-60, min(60, int(delta / 3) or (1 if delta > 0 else -1)))}}
                      for axis, delta in [("x", dx), ("y", dy)] if abs(delta) >= 6]
            self.qmp("input-send-event", {"events": events})
            self.wait(lambda value: value[13:15] != state[13:15], "pointer moved")
        else:
            raise AssertionError("pointer did not reach installer control")
        self.qmp("input-send-event", {"events": [{"type": "btn", "data": {"button": "left", "down": True}}]})
        if step == 6:
            address, size = symbol(self.work.parent / "artifacts/kernel.elf", "INFINITY_INSTALL_PROGRESS")
            assert size == 32
            samples = []
            deadline = time.monotonic() + 900
            captured = False
            while True:
                current = struct.unpack("<4Q", self.memory(address, size))
                if current[1] and current[1] == current[3] and not current[1] & 1:
                    assert current[0] == 0x494e46494e535431 and current[2] <= 100
                    if not samples or current[1] != samples[-1][0]:
                        assert not samples or current[2] >= samples[-1][1]
                        samples.append((current[1], current[2]))
                    if 43 < current[2] < 56 and not captured:
                        self.screenshot("measured-kernel-install-progress")
                        captured = True
                after = self.state()
                if after and after[5] == 8:
                    break
                assert time.monotonic() < deadline and (after is None or after[5] != 9)
                time.sleep(.25)
            assert samples[-1][1] == 100 and len(samples) >= 15
            (self.work / "measured-install-progress.json").write_text(json.dumps(samples))
        else:
            after = self.wait(lambda value: value[5] > step and value[5] != 9, "single press advanced installer")
        self.qmp("input-send-event", {"events": [{"type": "rel", "data": {"axis": "x", "value": 1}}]})
        held = self.wait(lambda value: value[2] > after[2], "held pointer processed")
        assert held[5] == after[5]
        self.qmp("input-send-event", {"events": [{"type": "btn", "data": {"button": "left", "down": False}}]})
        released = self.wait(lambda value: value[15] == 0, "pointer release processed")
        assert released[5] == after[5]

    # ------------------------=
    # FUNC: stop
    # DESC: Powers off only this harness-owned machine and closes its management channel.
    # ------------------=
    def stop(self):
        if self.process is not None:
            if self.input_latency_ns:
                (self.work / "input-observations.json").write_text(json.dumps({
                    "boundary": "QEMU keyboard submission to accepted-length snapshot",
                    "poll_resolution_ms": 250, "samples_ns": self.input_latency_ns,
                    "performance_acceptance": False}))
            if self.process.poll() is None:
                try:
                    self.qmp("quit")
                except (OSError, EOFError, ValueError, AssertionError):
                    self.process.terminate()
            try:
                self.process.wait(timeout=20)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=20)
            self.channel.close()
            self.sock.close()
            self.log.close()
            self.process = None

    # ------------------------=
    # FUNC: onboard
    # DESC: Configures a synthetic local operator through real first-boot fields and verifies a cold-boot authenticated desktop.
    # ------------------=
    def onboard(self):
        self.boot(False)
        initial = self.wait(lambda state: state[3] == 1 and state[4] in (4, 9), "installed local UI", self.boot_timeout_seconds)
        if initial[4] == 9:
            before = self.authenticate()
            return self.cold_boot_proof(before)
        assert 0 <= initial[7] <= 8, "Expected a configuration step"
        # Interrupted onboarding restores durable identity, but not the secret
        # or transient form fields. Revisit all fields through ordinary Back
        # navigation so final validation sees the same data as a fresh setup.
        for target in range(initial[7] - 1, -1, -1):
            self.key("esc")
            self.wait(lambda state: state[7] == target, "previous configuration step")
        self.key("ret")
        for step in range(1, 5):
            self.wait(lambda state: state[7] == step, f"configuration input {step}")
            self.text("MeshProof901" if step == 4 else f"ms9node0{self.number}")
            self.key("ret")
            if step == 4:
                self.wait(lambda state: state[7] == 4 and state[8] == 2, "password confirmation focused")
                self.text("MeshProof900")
                self.key("ret")
                self.wait(lambda state: state[7] == 4 and state[9] & 8, "mismatch blocks configuration")
                self.key("backspace")
                self.text("1")
                self.key("ret")
            self.wait(lambda state: state[7] == step + 1 and not state[9] & 8, f"configuration commit {step}")
        self.key("ret")
        state = self.wait(lambda state: state[7] == 6, "network configuration")
        # NAT presents a wired adapter. Select the real wired operation, not Offline.
        while state[8] != 2:
            self.key("down")
            state = self.wait(lambda value: value[8] != state[8], "wired focus")
        self.key("ret")
        self.wait(lambda state: state[8] == 1 and not state[9] & 8, "wired selected")
        self.key("ret")
        # The next screen can immediately report unavailable optional camera
        # hardware. Its validation flag does not undo committed networking.
        state = self.wait(lambda state: state[7] == 7, "network committed")
        # Enrollment is optional and these guests have no attached camera.
        # Select Skip using keyboard focus, then finish the actual Ready page.
        while state[8] != 3:
            previous_focus = state[8]
            self.key("tab")
            state = self.wait(lambda value: value[8] != previous_focus, "camera skip focus")
        self.key("ret")
        state = self.wait(lambda state: state[7] in (8, 9), "camera enrollment skipped")
        if state[7] == 9:
            # This fixture has no biometric input; use the real optional Skip control.
            while state[8] != 2:
                previous_focus = state[8]
                self.key("tab")
                state = self.wait(lambda value: value[8] != previous_focus, "voice skip focus")
            self.key("ret")
            self.wait(lambda value: value[7] == 8, "voice enrollment skipped")
        self.key("ret")
        before = self.wait(lambda state: state[4] == 5 and state[9] & 3 == 3, "authenticated desktop")
        assert any(before[16:20]), "Node identity must exist on the installed system"
        self.screenshot("first-desktop")
        return self.cold_boot_proof(before)

    # ------------------------=
    # FUNC: return_to_desktop
    # DESC: Dismisses the restored foreground surface through its normal keyboard action.
    # ------------------=
    def return_to_desktop(self, state):
        if state[4] != 5:
            self.key("esc")

    # ------------------------=
    # FUNC: authenticate
    # DESC: Authenticates the actual password field, then returns a legitimately restored application to Desktop through normal input.
    # ------------------=
    def authenticate(self):
        state = self.wait(lambda state: state[3] == 1 and state[4] in (9, 10), "local authentication", self.boot_timeout_seconds)
        for _ in range(11):
            if state[8] == 1:
                break
            self.key("tab")
            state = self.wait(lambda value: value[8] != state[8], "password focus")
        assert state[8] == 1
        self.text("MeshProof901")
        self.key("ret")
        state = self.wait(lambda state: state[4] not in (9, 10) and state[9] & 3 == 3,
                          "authenticated installed session")
        self.return_to_desktop(state)
        return self.wait(lambda state: state[4] == 5 and state[9] & 3 == 3, "authenticated desktop")

    # ------------------------=
    # FUNC: cold_boot_proof
    # DESC: Verifies authentication and identity preservation across termination and a new emulator process without media.
    # ------------------=
    def cold_boot_proof(self, before):
        self.stop()
        self.boot(False)
        after = self.authenticate()
        assert after[16:20] == before[16:20], "Cold boot must preserve the public node identity"
        self.screenshot("cold-boot-desktop")
        return {"node_id": struct.pack("<4Q", *after[16:20]).hex(), "cold_boot_identity": True, "authenticated_desktop": True}

    # ------------------------=
    # FUNC: click
    # DESC: Requires observed pointer motion and paired button transitions before accepting a desktop click.
    # ------------------=
    def click(self, x, y, press=True, button="left"):
        width, height = self.state()[11:13]
        target = (x * 1000 // width, y * 1000 // height)
        previous=(0,0)
        divisor=[3,3]
        for _ in range(80):
            state = self.state()
            assert state is not None
            deltas = (target[0] - state[13], target[1] - state[14])
            if max(map(abs, deltas)) <= 4:
                break
            for axis in range(2):
                if deltas[axis]*previous[axis]<0:
                    divisor[axis]*=2
            previous=deltas
            events = [{"type": "rel", "data": {"axis": axis,
                "value": max(-40, min(40, int(delta / divisor[index]) or (1 if delta > 0 else -1)))}}
                for index,(axis, delta) in enumerate(zip(("x", "y"), deltas)) if abs(delta) > 4]
            self.qmp("input-send-event", {"events": events})
            sent_at=time.monotonic()
            retries=0
            # ------------------------=
            # FUNC: moved
            # DESC: Resends at most two unacknowledged startup gestures while still requiring observed native pointer movement.
            # ------------------=
            def moved(current):
                nonlocal retries
                if current[13:15]!=state[13:15]:
                    return True
                if retries<2 and time.monotonic()-sent_at>=retries+1:
                    self.qmp("input-send-event", {"events": events})
                    retries+=1
                return False
            self.wait(moved, "desktop pointer moved", timeout=30)
        else:
            raise AssertionError({"pointer_target":target,"pointer_actual":state[13:15]})
        if not press:return
        mask={"left":1,"right":2}[button]
        for down in (True, False):
            self.qmp("input-send-event", {"events": [
                {"type": "btn", "data": {"button": button, "down": down}}]})
            self.wait(lambda s: bool(s[15] & mask) == down, "desktop pointer button", timeout=30)

    # ------------------------=
    # FUNC: launch
    # DESC: Uses the real searchable application launcher and verifies its resulting native surface.
    # ------------------=
    def launch(self, query, mode, section=None):
        # Installed sessions restore their focused app. Return focus to the
        # desktop through its normal Escape action before using its launcher.
        state = self.state()
        if state is not None and state[4] in (9, 10):
            state = self.authenticate()
        assert state is not None
        self.key("esc")
        state = self.wait(lambda state: state[4] in (5, 9, 10), "desktop or authentication before launcher")
        # Idle locking can race the initial snapshot and Escape. Use ordinary
        # authentication rather than waiting for a locked session to unlock itself.
        if state[4] in (9, 10):
            state = self.authenticate()
        assert state[4] == 5
        width, height = state[11:13]
        scale = 2 if width >= 2560 and height >= 1440 else 1
        dock_width = width * 54 // 100
        self.click((width - dock_width) // 2 + dock_width // 16, height - 46 * scale)
        self.wait(lambda state: state[4] == 6, "launcher opened")
        self.text(query)
        self.key("ret")
        return self.wait(lambda state: state[4] == mode and (section is None or state[8] == section), f"launch {query}")

    # ------------------------=
    # FUNC: configure_peer
    # DESC: Uses native network Settings and Console IOP to provision one explicit endpoint on the installed system.
    # ------------------=
    def configure_peer(self, network_label, rapid_input=True):
        self.launch(network_label, 8, 6)
        self.key("right")
        self.key("right")
        self.key("down")
        self.key("ret")
        self.wait(lambda state: state[9] & 4, "static address editor")
        self.text(f"10.42.0.{self.number}")
        self.key("ret")
        self.wait(lambda state: not state[9] & 12, "static address committed")
        self.key("esc")
        self.wait(lambda state: state[4] == 5, "return to desktop")
        self.launch("command", 5)
        if rapid_input:
            self.fast_input_probe()
            self.key("esc")
            self.launch("command", 5)
        before = self.state()[20]
        self.text(f"node link-configure 1 local=10.42.0.{self.number} remote=10.42.0.{3-self.number} local-port=49152 remote-port=49152")
        self.key("ret")
        self.wait(lambda state: state[20] > before and state[29] == 1 and state[48] > 0, "durable native peer connection")
        self.key("esc")
        self.wait(lambda state: state[4] == 5, "command window closed")

    # ------------------------=
    # FUNC: fast_input_probe
    # DESC: Sends a real rapid keyboard burst and checks exact editor length without executing a command or using rendered prose as evidence.
    # ------------------=
    def fast_input_probe(self):
        before = self.wait(lambda state: state[71] == 1, "empty command editor")
        started = time.monotonic_ns()
        for code in "1234567890":
            self.qmp("send-key", {"keys": [{"type": "qcode", "data": code}], "hold-time": 35})
            time.sleep(.06)
        after = self.wait(lambda state: state[71] >= 11, "rapid input accepted", timeout=15)
        assert after[71] == 11 and after[4] == before[4]
        (self.work / "rapid-input.json").write_text(json.dumps({
            "keys": 10, "spacing_ms": 60, "accepted_length": after[71] - 1,
            "elapsed_to_completion_snapshot_ns": time.monotonic_ns() - started,
            "boundary": "installed QEMU keyboard/editor behavior"}, indent=2))

    # ------------------------=
    # FUNC: select_peer
    # DESC: Opens the native node inspector and selects an actually discovered peer.
    # ------------------=
    def select_peer(self, nodes_label):
        self.launch(nodes_label, 8, 7)
        self.key("ret")
        return self.wait(lambda state: any(state[32:36]), "selected discovered node")

    # ------------------------=
    # FUNC: confirm_peer
    # DESC: Enters each public verification digit through normal key events and waits for its actual acceptance within unchanged security leases.
    # ------------------=
    def confirm_peer(self, state, moves, delay_last=0):
        for _ in range(moves):
            self.key("down")
        self.key("ret")
        ready = self.wait(lambda value: value[9] & 4, "trusted confirmation input")
        assert ready[54] == 0 and ready[55] > ready[10]
        for count, digit in enumerate(f"{state[37]:06d}", 1):
            self.qmp("send-key", {"keys": [{"type": "qcode", "data": digit}], "hold-time": 150})
            accepted = self.wait(lambda value: value[54] >= count or value[9] & 8, "accepted confirmation digit", timeout=15)
            assert accepted[54] == count and not accepted[9] & 8
            assert accepted[10] < accepted[55] and accepted[36] == state[36], {"lost_pairing_during_input": accepted[:68]}
            if count == 5 and delay_last:
                resumed = self.wait(lambda value: value[10] >= accepted[10] + delay_last or value[36] != state[36], "normal runtime before final digit", timeout=30)
                assert resumed[36] == state[36] and resumed[10] < resumed[55], {"lost_pairing_during_review": resumed[:68]}
        self.qmp("send-key", {"keys": [{"type": "qcode", "data": "ret"}], "hold-time": 150})
        result = self.wait(lambda value: not value[9] & 4 or value[9] & 8, "explicit operator confirmation", timeout=15)
        assert not result[9] & 12, {"confirmation_failure": result[:56]}
        assert result[32:36] == state[32:36], "Confirmation changed selected peer"
        assert result[64:68] == state[44:48] and any(result[64:68]), "Confirmation changed wire transaction"
        assert result[57] & 1 and result[10] < result[58], "Local approval was not committed within the ceremony lease"

    # ------------------------=
    # FUNC: approve_membership
    # DESC: Grants node-control policy through existing Settings controls and submits explicit local join consent.
    # ------------------=
    def approve_membership(self, page):
        for _ in range(3 - page):
            self.key("right")
        self.key("down")
        for _ in range(2):
            before = self.state()[20]
            self.key("ret")
            changed = self.wait(lambda value: value[20] > before or value[9] & 8, "node-control policy commit")
            assert not changed[9] & 8
        self.key("left")
        self.key("down")
        self.key("ret")
        assert not self.state()[9] & 8

    # ------------------------=
    # FUNC: command
    # DESC: Submits a normal operator command and verifies the native input buffer was consumed, never its rendered output.
    # ------------------=
    def command(self, value):
        state = self.wait(lambda state: state[3] == 1, "installed command context")
        if state[4] in (9, 10):
            # The other peer can take longer than the normal inactivity policy
            # to configure under TCG. Authenticate normally; never disable the
            # lock, synthesize keepalive input, or type commands into credentials.
            self.authenticate()
            self.launch("command", 5)
        self.wait(lambda state: state[4] == 5 and state[71] == 1,
                  "empty authenticated command editor")
        self.text(value)
        self.key("ret")
        return self.wait(lambda state: state[71] == 1, "operator command consumed")

    # ------------------------=
    # FUNC: peer_policy
    # DESC: Changes an explicit peer policy through native Console and checks the shared authoritative projection.
    # ------------------=
    def peer_policy(self, peer, category, choice):
        index = {"object": 0, "namespace": 1}[category]
        expected = {"deny": 0, "allow": 1}[choice]
        before = self.state()[20]
        self.command(f"node policy-update node:{peer} name={category} value={choice}")
        return self.wait(lambda state: state[20] > before and not state[22]
                         and any(struct.pack("<4Q", *state[128 + row * 16:132 + row * 16]).hex() == peer
                                 and struct.pack("<16Q", *state[128 + row * 16:144 + row * 16])[86 + index] == expected
                                 for row in range(min(state[24], 16))),
                         "committed peer policy projection")

    # ------------------------=
    # FUNC: peer_grant
    # DESC: Issues one explicitly consented expiring peer operation and reads its actual native grant handle.
    # ------------------=
    def peer_grant(self, peer, operation):
        before = self.state()[87]
        self.command(f"node capability-grant node:{peer} name={operation} seconds=3600 confirm=true")
        return self.wait(lambda state: state[87] > before and state[88] == 0
                         and state[89] > state[10], "scoped peer grant committed")[87]

    # ------------------------=
    # FUNC: remote_call
    # DESC: Exercises the installed asynchronous operator broker and asserts the actual correlated wire result code.
    # ------------------=
    def remote_call(self, peer, grant, expected, mutation=False, domain=False):
        before = self.state()[72]
        action = "remote-policy-update" if mutation else "remote-domain" if domain else "remote-read"
        suffix = " name=object value=deny" if mutation else ""
        self.command(f"node {action} node:{peer} grant={grant}{suffix}")
        request = self.wait(lambda state: state[72] > before, "remote request admitted")[72]
        # Collection may precede the asynchronous wire completion. Re-query
        # the same owned result; never retry or resubmit the remote operation.
        deadline = time.monotonic() + 120
        result = self.state()
        while result is None or result[73] != request:
            assert time.monotonic() < deadline, {"uncollected_remote_request": request}
            self.command(f"node remote-result {request}")
            result = self.state()
        assert result[76] == expected, {"remote_request": request, "actual": result[76], "expected": expected}
        assert result[74] != 0 and result[75] != 0
        print(json.dumps({"node": self.number, "remote_request": request,
                          "completion_status": result[76], "correlation": result[74],
                          "causation": result[75]}), flush=True)
        return result

# ------------------------=
# FUNC: installed_remote_acceptance
# DESC: Requires genuine installed operator grants, peer-authorized remote inspection/mutation, scope denial, policy denial and live revocation.
# ------------------=
def installed_remote_acceptance(a, b, nodes_label):
    aid = struct.pack("<4Q", *a.state()[16:20]).hex()
    bid = struct.pack("<4Q", *b.state()[16:20]).hex()
    for guest in (a, b):
        guest.key("esc")
        guest.launch("command", 5)
    inspection = b.peer_grant(aid, "inspect")
    b.peer_policy(aid, "object", "allow")
    result = a.remote_call(bid, inspection, 1)
    response = struct.pack("<10Q", *result[77:87])
    assert response[:32].hex() == aid
    assert struct.unpack_from("<I", response, 56)[0] == 0xd002
    assert result[91] == 128
    detail = struct.pack("<16Q", *result[92:108])
    authoritative = struct.pack("<16Q", *b.state()[128:144])
    assert detail[:76] == authoritative[:76] and detail[84:118] == authoritative[84:118]
    # Diagnostic status 1 is success; error discriminants are encoded plus one.
    a.remote_call(bid, inspection, 13, mutation=True)  # CapabilityScopeDenied
    mutation = b.peer_grant(aid, "policy-update")
    b.peer_policy(aid, "namespace", "allow")
    before = b.state()[20]
    a.remote_call(bid, mutation, 1, mutation=True)
    b.wait(lambda state: state[20] > before and not state[22]
           and struct.pack("<16Q", *state[128:144])[86] == 0, "remote mutation reached peer state")
    a.remote_call(bid, inspection, 14)  # PolicyDenied
    b.peer_policy(aid, "object", "allow")
    b.command(f"node capability-revoke {inspection}")
    a.remote_call(bid, inspection, 12)  # CapabilityRevoked
    b.peer_policy(aid, "namespace", "deny")
    for guest in (a, b):
        guest.screenshot("remote-operator-result")
        guest.key("esc")
        guest.select_peer(nodes_label)

# ------------------------=
# FUNC: installed_domain_inspection
# DESC: Collects the complete installed peer domain through authenticated native pages and compares it with the peer's authoritative Settings projection.
# ------------------=
def installed_domain_inspection(a, b, nodes_label):
    aid = struct.pack("<4Q", *a.state()[16:20]).hex()
    bid = struct.pack("<4Q", *b.state()[16:20]).hex()
    for guest in (a, b):
        guest.key("esc")
        guest.launch("command", 5)
    grant = b.peer_grant(aid, "domain-inspect")
    result = a.remote_call(bid, grant, 1, domain=True)
    assert result[91] == 104
    detail = struct.pack("<16Q", *result[92:108])[:104]
    current = b.wait(lambda state: not state[22] and state[27] == 1, "authoritative joined domain")
    assert detail == struct.pack("<13Q", *current[384:397])
    assert detail[80] == 1 and any(detail[:32]) and any(detail[32:64])
    a.screenshot("remote-domain-inspection")
    for guest in (a, b):
        guest.key("esc")
        guest.select_peer(nodes_label)
        guest.key("right")
        guest.key("right")
        guest.key("down")

# ------------------------=
# FUNC: installed_membership_acceptance
# DESC: Exercises consensual join, authenticated domain inspection, synchronized leave and ISO-detached cold recovery on the same installed identities.
# ------------------=
def installed_membership_acceptance(guests, nodes_label, remote, report, report_path, peer_page=0):
    a, b = guests
    with ThreadPoolExecutor(max_workers=2) as workers:
        list(workers.map(lambda item: item[0].approve_membership(item[1]),
                         [(a, 0), (b, peer_page)]))
    joined = [guest.wait(lambda state: state[27] == 1 and state[28] == 0 and state[22] == 0,
                         "installed synchronized join") for guest in guests]
    assert joined[0][384:394] == joined[1][384:394]
    for guest in guests:
        guest.screenshot("synchronized-join")
    if remote:
        installed_domain_inspection(a, b, nodes_label)
        report["installed_remote_domain_inspection"] = True
        report_path.write_text(json.dumps(report, indent=2))
    for _ in range(3):
        a.key("down")
    a.key("ret")
    left = [guest.wait(lambda state: state[27] == 0 and state[28] == 0
                       and state[392] > joined[index][392], "installed synchronized leave")
            for index, guest in enumerate(guests)]
    assert left[0][384:394] == left[1][384:394]
    report["installed_join_leave"] = True
    report_path.write_text(json.dumps(report, indent=2))
    for guest in guests:
        guest.stop()
    for guest in guests:
        guest.boot(False)
    for index, guest in enumerate(guests):
        state = guest.authenticate()
        assert state[16:20] == joined[index][16:20]
        restored = guest.wait(lambda value: value[25] == 1 and value[29] == 1
                              and value[48] > 0 and value[22] == 0,
                              "installed trusted state restored")
        assert restored[26] == 0 and restored[384:394] == left[index][384:394]
    report["installed_trust_membership_cold_boot"] = True
    report_path.write_text(json.dumps(report, indent=2))

# ------------------------=
# FUNC: main
# DESC: Runs two independent fresh installs; artifacts and evidence remain in a newly created output directory.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--firmware", default="/opt/homebrew/share/qemu/edk2-x86_64-code.fd")
    parser.add_argument("--resume-installed", action="store_true")
    parser.add_argument("--mesh-installed", action="store_true")
    parser.add_argument("--network-label", default="network")
    parser.add_argument("--nodes-label", default="nodes")
    parser.add_argument("--width", type=int, default=2048)
    parser.add_argument("--height", type=int, default=2048)
    parser.add_argument("--confirmation-delay", type=int, default=5)
    parser.add_argument("--remote-installed", action="store_true")
    parser.add_argument("--resume-remote", action="store_true",
                        help="Continue remote acceptance on already independently installed, paired nodes")
    parser.add_argument("--resume-membership", action="store_true",
                        help="Continue membership after a recorded passing installed remote-operation run")
    parser.add_argument("--focus-pairing", action="store_true", help="Run protocol acceptance only; explicitly excludes rapid-input acceptance")
    parser.add_argument("--installer-clicks", action="store_true")
    parser.add_argument("--pool-installed", action="store_true", help="Reuse the first two independently installed MS10 recipients and verify authenticated remote Pool operations")
    args = parser.parse_args()
    assert not args.pool_installed or (args.mesh_installed and args.remote_installed)
    assert not args.resume_remote or (args.mesh_installed and args.remote_installed)
    assert not args.resume_membership or (args.mesh_installed and args.remote_installed and not args.resume_remote)
    assert 640 <= args.width <= 4096 and 480 <= args.height <= 4096
    assert 0 <= args.confirmation_delay <= 10
    work = args.output.resolve()
    if args.resume_installed or args.mesh_installed:
        receipt = json.loads((work / ("result.json" if args.pool_installed else "install-result.json")).read_text())
        assert receipt["independent_installs"] >= 2
    else:
        work.mkdir(parents=True, exist_ok=False)
        artifacts = work / "artifacts"
        artifacts.mkdir()
        hashes = {}
        for source, name in [(ROOT / "builds/InfinityOS-x86_64.iso", "installer.iso"),
                             (ROOT / "build/x86_64/kernel.elf", "kernel.elf"),
                             (ROOT / "build/x86_64/installed-kernel.elf", "installed-kernel.elf")]:
            target = artifacts / name
            shutil.copyfile(source, target)
            with target.open("rb") as stream:
                hashes[name] = hashlib.file_digest(stream, "sha256").hexdigest()
        (artifacts / "sha256.json").write_text(json.dumps(hashes, indent=2))
    guests = []
    results = []
    try:
        if args.mesh_installed:
            known = receipt["nodes"] if args.pool_installed else json.loads((work / "onboarding-result.json").read_text())
            with socket.socket() as reserve:
                reserve.bind(("127.0.0.1", 0))
                port = reserve.getsockname()[1]
            for number in [1, 2]:
                guest = Guest(work, number, args.firmware, reuse=True, width=args.width, height=args.height)
                guests.append(guest)
                guest.mesh_port = port
                guest.boot(False)
            with ThreadPoolExecutor(max_workers=2) as workers:
                authenticated = list(workers.map(lambda guest: guest.authenticate(), guests))
            for guest, current in zip(guests, authenticated):
                assert struct.pack("<4Q", *current[16:20]).hex() == known[guest.number - 1]["node_id"]
            if args.resume_remote or args.resume_membership:
                if args.resume_membership:
                    assert json.loads((work / "remote-continuation-result.json").read_text())["installed_remote_allow_deny_revoke"] is True
                for guest in guests:
                    guest.wait(lambda state: state[25] == 1 and state[29] == 1,
                               "persisted peer authority and link")
                    guest.select_peer(args.nodes_label)
                a, b = guests
                for _ in range(3):
                    a.key("down")
                a.key("ret")
                for guest in guests:
                    guest.wait(lambda state: state[26] == 1, "installed secure session")
                if args.resume_membership:
                    installed_membership_acceptance(guests, args.nodes_label, True,
                        {"full_ms9_lifecycle": False, "boundary": "installed QEMU membership continuation"},
                        work / "membership-continuation-result.json")
                    return
                installed_remote_acceptance(a, b, args.nodes_label)
                (work / "remote-continuation-result.json").write_text(json.dumps({
                    "installed_remote_allow_deny_revoke": True,
                    "full_ms9_lifecycle": False}, indent=2))
                return
            with ThreadPoolExecutor(max_workers=2) as workers:
                list(workers.map(lambda guest: guest.configure_peer(args.network_label, not args.focus_pairing), guests))
            for guest in guests:
                guest.wait(lambda state: state[24] == 1 and state[22] == 0, "installed discovery")
                guest.select_peer(args.nodes_label)
                guest.key("right")
            a, b = guests
            a.key("down")
            a.key("ret")
            av = a.wait(lambda state: state[36] != 0, "local authenticated pairing transcript")
            bv = b.wait(lambda state: state[36] != 0, "peer authenticated pairing transcript")
            assert av[37] == bv[37] and av[40:48] == bv[40:48]
            assert av[32:36] == bv[16:20] and bv[32:36] == av[16:20]
            # Snapshot publication precedes rendering; allow the preceding refresh
            # to finish before capturing its visible result, without another UI action.
            for guest, state in [(a, av), (b, bv)]:
                guest.wait(lambda value: value[2] >= state[2] + 2, "pairing presentation refresh", timeout=15)
            a.screenshot("pairing-verification")
            b.screenshot("pairing-verification")
            with ThreadPoolExecutor(max_workers=2) as workers:
                list(workers.map(lambda item: item[0].confirm_peer(item[1], item[2], item[3]), [(a, av, 2, 0), (b, bv, 3, args.confirmation_delay)]))
            for guest in guests:
                guest.wait(lambda state: state[25] == 1, "dual-confirmed installed trust")
            a.key("left")
            for _ in range(3):
                a.key("down")
            a.key("ret")
            for guest in guests:
                guest.wait(lambda state: state[26] == 1, "installed secure session")
                guest.screenshot("secure-session")
                guest.frame_report("secure-session")
            report = {"installed_discovery": True, "installed_dual_confirmation": True, "installed_secure_session": True, "full_ms9_lifecycle": False,
                      "rapid_input_excluded_for_focused_pairing": args.focus_pairing}
            (work / "mesh-result.json").write_text(json.dumps(report, indent=2))
            if args.remote_installed:
                installed_remote_acceptance(a, b, args.nodes_label)
                report["installed_remote_allow_deny_revoke"] = True
                (work / "mesh-result.json").write_text(json.dumps(report, indent=2))
            if args.pool_installed:
                import ms10_installed_remote_pool
                ms10_installed_remote_pool.verify(a, b)
                return
            installed_membership_acceptance(guests, args.nodes_label, args.remote_installed,
                report, work / "mesh-result.json", 0 if args.remote_installed else 1)
            return
        for number in [1, 2]:
            guest = Guest(work, number, args.firmware, reuse=args.resume_installed, width=args.width, height=args.height)
            guest.installer_clicks = args.installer_clicks
            guests.append(guest)
        with ThreadPoolExecutor(max_workers=2) as workers:
            results = list(workers.map(lambda guest: guest.onboard() if args.resume_installed else guest.install(), guests))
        for guest in guests:
            guest.stop()
        if args.resume_installed:
            assert results[0]["node_id"] != results[1]["node_id"]
            (work / "onboarding-result.json").write_text(json.dumps(results, indent=2))
        else:
            (work / "install-result.json").write_text(json.dumps({"independent_installs": 2, "detached_onboarding": True, "full_ms9_lifecycle": False}, indent=2))
    except Exception:
        for guest in guests:
            if guest.process is not None and guest.process.poll() is None:
                try:
                    state = guest.state()
                    (guest.work / "failure-state.json").write_text(json.dumps(state))
                    guest.screenshot("failure")
                except Exception:
                    pass
        raise
    finally:
        for guest in guests:
            guest.stop()

if __name__ == "__main__":
    main()

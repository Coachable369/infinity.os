"""Three-node detached-media Milestone 11 behavioral acceptance.

The fixture forwards Ethernet frames only. Guest commands are operator input;
all acceptance assertions read structured binary state, never rendered prose.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
import pathlib
import os
import subprocess
import tempfile
import shutil
import struct
import time

from ms10_ethernet_hub import EthernetHub

ROOT = pathlib.Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "installed", pathlib.Path(__file__).with_name("ms9-installed-acceptance.py"))
INSTALLED = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(INSTALLED)


# ------------------------=
# FUNC: installed_guest
# DESC: Creates a current-kernel guest with sufficient addressable RAM and bounded boot/install deadlines.
# ------------------=
def installed_guest(work, number, firmware, reuse=False):
    config = json.loads((work / "artifacts/environment.json").read_text())
    guest = INSTALLED.Guest(work, number, firmware, reuse=reuse,
                            width=1280, height=800, memory_mb=config.get("memory_mib_per_node", 16384),
                            arch=config["arch"], acceleration=config["acceleration"],
                            apple_gpu=number == config.get("apple_gpu_node"))
    guest.boot_timeout_seconds = 1200
    guest.install_timeout_seconds = 1800
    return guest


# ------------------------=
# FUNC: node_id
# DESC: Decodes the public node identity from the structured installed-runtime snapshot.
# ------------------=
def node_id(state):
    return struct.pack("<4Q", *state[16:20]).hex()


# ------------------------=
# FUNC: projected_peer
# DESC: Returns the deterministic Settings projection row for one complete peer identity.
# ------------------=
def projected_peer(state, peer):
    for index in range(min(state[24], 16)):
        at = 128 + index * 16
        if struct.pack("<4Q", *state[at:at + 4]).hex() == peer:
            return index, struct.pack("<16Q", *state[at:at + 16])
    raise AssertionError({"missing_peer": peer, "discovered": state[24]})


# ------------------------=
# FUNC: live_peers
# DESC: Reads reachable node identities after network traffic starts on this boot.
# ------------------=
def live_peers(state):
    peers = set()
    if state[70]:
        for index in range(min(state[24], 16)):
            at = 128 + index * 16
            row = struct.pack("<16Q", *state[at:at + 16])
            if row[84] == 1:
                peers.add(row[:32].hex())
    return peers


# ------------------------=
# FUNC: task
# DESC: Decodes one authoritative task slot from the fixed compute diagnostic ABI.
# ------------------=
def task(values, index):
    at = 16 + index * 26
    return {
        "id": values[at], "epoch": values[at + 1], "state": values[at + 2],
        "error": values[at + 3], "node": struct.pack("<4Q", *values[at + 4:at + 8]).hex(),
        "resource": struct.pack("<2Q", *values[at + 8:at + 10]).hex(),
        "correlation": values[at + 10], "kind": values[at + 11],
        "locality": values[at + 12], "durability": values[at + 13],
        "private": values[at + 14], "deadline": values[at + 15],
        "context": values[at + 16], "cpu_reserved": values[at + 17],
        "memory_reserved": values[at + 18], "cpu_ticks": values[at + 19],
        "started": values[at + 20], "finished": values[at + 21],
        "restarts": values[at + 22], "digest": values[at + 23:at + 25],
    }


# ------------------------=
# FUNC: assert_fixture_result
# DESC: Checks the complete remote result against the submitted zero-reference workload contract.
# ------------------=
def assert_fixture_result(result, provider, work, scope, prior_ticks=None):
    submitted_at = result["correlation"] ^ scope
    expected = bytearray(struct.pack("<QQ", scope, submitted_at))
    for index, byte in enumerate(expected):
        shift = index % 7
        expected[index] = ((byte << shift) | (byte >> (8 - shift))) & 255
    for index, byte in enumerate(struct.pack("<II", work, result["epoch"])):
        expected[index] ^= byte
        expected[15 - index] = (expected[15 - index] + byte) & 255
    assert result["node"] == provider
    if prior_ticks is None:
        assert result["cpu_ticks"] == work
    else:
        assert work + prior_ticks <= result["cpu_ticks"] < 2 * work
    assert struct.pack("<QQ", *result["digest"]) == expected, result


# ------------------------=
# FUNC: tasks
# DESC: Returns every published authoritative task without inferring state from Console output.
# ------------------=
def tasks(values):
    return [task(values, index) for index in range(min(values[3], 6))]


# ------------------------=
# FUNC: task_by_id
# DESC: Finds an exact task identity in the bounded authoritative snapshot.
# ------------------=
def task_by_id(values, identity):
    return next((entry for entry in tasks(values) if entry["id"] == identity), None)


# ------------------------=
# FUNC: latest_task
# DESC: Selects the newest nonzero task identity after a submitted operator request.
# ------------------=
def latest_task(values):
    result = max(tasks(values), key=lambda entry: entry["id"], default=None)
    assert result is not None and result["id"] != 0
    return result


# ------------------------=
# FUNC: capability_for_target
# DESC: Reads an exact active operator capability from the fixed compute diagnostic ABI.
# ------------------=
def capability_for_target(values, target):
    matches = []
    for index in range(4):
        at = 226 + index * 7
        if values[at] and values[at + 2] == target and values[at + 5] == 0:
            matches.append(values[at])
    return max(matches, default=0)


# ------------------------=
# FUNC: wait_task
# DESC: Waits for an exact authoritative task predicate on one installed coordinator.
# ------------------=
def wait_task(guest, identity, predicate, label, timeout=180):
    state = guest.wait_compute(
        lambda values: (current := task_by_id(values, identity)) is not None and predicate(current, values),
        label, timeout)
    return task_by_id(state, identity), state


# ------------------------=
# FUNC: select_peer
# DESC: Selects one exact discovered peer through the native Settings UI.
# ------------------=
def select_peer(guest, peer):
    state = guest.state()
    projected_peer(state, peer)
    guest.launch("nodes", 8, 7)
    for _ in range(state[24] + 1):
        current = guest.state()
        if struct.pack("<4Q", *current[32:36]).hex() == peer:
            return current
        previous = current[32:36]
        # A held Enter can repeat after the intended peer was already selected.
        guest.qmp("input-send-event", {"events": [
            {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": "ret"}}}
            for down in (True, False)
        ]})
        guest.wait(lambda values: values[32:36] != previous,
                   "peer selection advanced after Enter")
    raise AssertionError({"unable_to_select_peer": peer, "state": guest.state()})


# ------------------------=
# FUNC: pair
# DESC: Performs mutual visual verification, dual trusted confirmation, and native session establishment for one pair.
# ------------------=
def pair(a, b):
    aid, bid = node_id(a.state()), node_id(b.state())
    _, a_projection = projected_peer(a.state(), bid)
    _, b_projection = projected_peer(b.state(), aid)
    if a_projection[85] == 3 and b_projection[85] == 3:
        a.launch("command", 5)
        before_a, before_b = a.state()[26], b.state()[26]
        a.command(f"node session-open node:{bid}")
        a.wait(lambda state: state[26] > before_a, "initiator secure session")
        b.wait(lambda state: state[26] > before_b, "peer secure session")
        return
    for guest, peer in [(a, bid), (b, aid)]:
        _, projection = projected_peer(guest.state(), peer)
        if projection[85] not in (0, 1):
            guest.launch("command", 5)
            before = guest.state()[20]
            guest.command(f"node trust-update node:{peer} name=state value=untrusted")
            guest.wait(lambda state: state[20] > before and projected_peer(state, peer)[1][85] == 1,
                       "peer returned to explicit untrusted state")
    select_peer(a, bid)
    select_peer(b, aid)
    a.key("right")
    b.key("right")
    a.key("down")
    a.key("ret")
    av = a.wait(lambda state: state[36] != 0, "local authenticated pairing transcript")
    bv = b.wait(lambda state: state[36] != 0, "peer authenticated pairing transcript")
    assert av[37] == bv[37] and av[40:48] == bv[40:48]
    with ThreadPoolExecutor(max_workers=2) as workers:
        list(workers.map(lambda item: item[0].confirm_peer(item[1], item[2]),
                         [(a, av, 2), (b, bv, 3)]))
    a.wait(lambda state: state[25] >= 1, "pair trusted locally")
    b.wait(lambda state: state[25] >= 1, "pair trusted remotely")
    a.key("esc")
    a.launch("command", 5)
    before_a, before_b = a.state()[26], b.state()[26]
    a.command(f"node session-open node:{bid}")
    a.wait(lambda state: state[26] > before_a, "initiator secure session")
    b.wait(lambda state: state[26] > before_b, "peer secure session")


# ------------------------=
# FUNC: policy
# DESC: Commits and verifies one exact scoped peer policy category through structured projection state.
# ------------------=
def policy(guest, peer, name, scope):
    category = {"object": 0, "compute": 2}[name]
    before = guest.state()[20]
    guest.command(f"node policy-update node:{peer} name={name} value=allow scope={scope}")
    return guest.wait(
        lambda state: state[20] > before and not state[22]
        and (projection := projected_peer(state, peer))[1][86 + category] == 1
        and struct.unpack_from("<Q", projection[1], 98)[0] == scope,
        "scoped peer policy committed")


# ------------------------=
# FUNC: grant
# DESC: Issues one exact expiring remote-operation grant and returns its structured handle.
# ------------------=
def grant(guest, peer, operation, scope):
    before = guest.state()[87]
    guest.command(
        f"node capability-grant node:{peer} name={operation} scope={scope} seconds=3600 confirm=true")
    return guest.wait(lambda state: state[87] > before and state[88] == 0
                      and state[89] > state[10], "scoped compute grant committed")[87]


# ------------------------=
# FUNC: authorize_compute
# DESC: Obtains an explicit session-owned Compute.Use authority and verifies its exact target.
# ------------------=
def authorize_compute(guest, scope):
    before = guest.compute_state()[8]
    guest.command(f"compute authorize scope={scope} seconds=3600 confirm=true")
    state = guest.wait_compute(lambda values: values[8] > before and capability_for_target(values, scope) != 0,
                               "compute use authority committed")
    return capability_for_target(state, scope)


# ------------------------=
# FUNC: authorize_cancel
# DESC: Obtains an explicit task-scoped Compute.Cancel authority and verifies its exact target.
# ------------------=
def authorize_cancel(guest, identity):
    before = guest.compute_state()[9]
    guest.command(f"compute authorize-cancel task={identity} seconds=3600 confirm=true")
    state = guest.wait_compute(lambda values: values[9] > before and capability_for_target(values, identity) != 0,
                               "compute cancel authority committed")
    return capability_for_target(state, identity)


# ------------------------=
# FUNC: submit
# DESC: Submits one explicit remote compute contract and returns its authoritative task identity.
# ------------------=
def submit(a, capability, kind, durability, work, deadline, primary, primary_grants,
           fallback=None, fallback_grants=None):
    before = a.compute_state()[3]
    command = (f"compute submit scope=11 capability={capability} kind={kind} locality=remote "
               f"durability={durability} work={work} memory=65536 cpu=2 deadline={deadline} "
               f"node={primary} request-grant={primary_grants[0]} cancel-grant={primary_grants[1]}")
    if fallback is not None:
        command += (f" fallback={fallback} fallback-request-grant={fallback_grants[0]} "
                    f"fallback-cancel-grant={fallback_grants[1]}")
    a.command(command)
    state = a.wait_compute(lambda values: values[3] > before, "distributed task admitted")
    return latest_task(state)["id"]


# ------------------------=
# FUNC: configure_network
# DESC: Configures all pair-specific native endpoints for one independently installed node.
# ------------------=
def configure_network(guest, count):
    if guest.state()[29] >= count - 1:
        return
    guest.launch("network", 8, 6)
    guest.key("right")
    guest.key("right")
    guest.key("down")
    guest.key("ret")
    guest.wait(lambda state: state[9] & 4, "static address editor")
    guest.text(f"10.42.0.{guest.number}")
    guest.key("ret")
    guest.wait(lambda state: not state[9] & 12, "static address committed")
    guest.key("esc")
    guest.launch("command", 5)
    slot = 0
    for peer in range(1, count + 1):
        if peer == guest.number:
            continue
        slot += 1
        before = guest.state()[20]
        guest.command(
            f"node link-configure {slot} local=10.42.0.{guest.number} remote=10.42.0.{peer} "
            f"local-port={49152 + peer} remote-port={49152 + guest.number}")
        guest.wait(lambda state: state[20] > before and state[29] == slot,
                   "native endpoint committed")


# ------------------------=
# FUNC: prepare
# DESC: Creates three independent fresh installs and proves each identity survives cold detached-media boot.
# ------------------=
def prepare(work, firmware, arch, acceleration, source, apple_gpu_node=None):
    work.mkdir(parents=True, exist_ok=False)
    artifacts = work / "artifacts"
    artifacts.mkdir()
    hashes = {}
    source = source.resolve()
    source.relative_to(ROOT)
    (artifacts / "environment.json").write_text(json.dumps({
        "arch": arch, "acceleration": acceleration, "source_media": str(source),
        "memory_mib_per_node": 16384, "apple_gpu_node": apple_gpu_node,
        "firmware": str(pathlib.Path(firmware).resolve()),
    }, indent=2))
    target = artifacts / "installer.iso"
    if os.uname().sysname == "Darwin":
        subprocess.run(["cp", "-c", str(source), str(target)], check=True)
    else:
        shutil.copyfile(source, target)
    # Debug metadata must come from the actual media, never loose ELF files
    # that may have changed since the installer was published.
    with tempfile.TemporaryDirectory(prefix="fabric-media-", dir=ROOT / "build/tmp") as temporary:
        temporary = pathlib.Path(temporary)
        subprocess.run(["xorriso", "-osirrox", "on", "-indev", str(target),
                        "-extract", "/efi.img", str(temporary / "boot.img")], check=True)
        subprocess.run(["mcopy", "-i", str(temporary / "boot.img"),
                        "::/EFI/INFINITY/KERNEL.ELF", str(artifacts / "kernel.elf")], check=True)
        subprocess.run(["mcopy", "-i", str(temporary / "boot.img"),
                        "::/EFI/INFINITY/PAYLOAD/P1-*.BIN", str(temporary)], check=True)
        parts = sorted(temporary.glob("P1-*.BIN"))
        assert parts and len(parts) <= 8
        assert [part.name for part in parts] == [f"P1-{i:03}.BIN" for i in range(len(parts))]
        with (artifacts / "installed-kernel.elf").open("wb") as output:
            for part in parts:
                with part.open("rb") as source_stream:
                    shutil.copyfileobj(source_stream, output, 1024 * 1024)
    for name in ("installer.iso", "kernel.elf", "installed-kernel.elf"):
        with (artifacts / name).open("rb") as stream:
            if name.endswith(".elf"):
                header = stream.read(64)
                assert header[:6] == b"\x7fELF\x02\x01" and int.from_bytes(header[18:20], "little") == (183 if arch == "aarch64" else 62)
                if arch == "aarch64":
                    offset = struct.unpack_from("<Q", header, 32)[0]
                    size, count = struct.unpack_from("<HH", header, 54)
                    assert size >= 56 and 0 < count <= 64
                    loads = []
                    for index in range(count):
                        stream.seek(offset + index * size)
                        segment = struct.unpack("<IIQQQQQQ", stream.read(56))
                        if segment[0] == 1 and segment[6]:
                            loads.append((segment[4], segment[4] + segment[6]))
                    assert loads and all(0x40000000 <= start < end <= 0x440000000
                                         for start, end in loads), {
                        "incompatible_qemu_load_ranges": loads, "media": str(source),
                        "required": "package-aarch64-qemu",
                    }
                stream.seek(0)
            hashes[name] = hashlib.file_digest(stream, "sha256").hexdigest()
    (artifacts / "sha256.json").write_text(json.dumps(hashes, indent=2))
    results = []
    for number in range(1, 4):
        guest = installed_guest(work, number, firmware)
        try:
            guest.install()
            guest.stop()
            results.append(guest.onboard())
        finally:
            guest.stop()
    assert len({result["node_id"] for result in results}) == 3
    (work / "result.json").write_text(json.dumps({
        "independent_installs": 3, "iso_detached": True, "nodes": results,
        "media_sha256": hashes,
        "environment": {
            "architecture": arch, "emulator": f"QEMU {acceleration}",
            "source_media": str(source),
            "vcpus_per_node": 2 if arch == "aarch64" else 1, "memory_mib_per_node": 16384,
            "disk_bytes_per_node": 32 * 1024**3,
            "network": "independent e1000 devices through EthernetHub",
            "apple_gpu_node": apple_gpu_node, "gpu_compute_verified": False,
            "execution_under_test": "native bounded counter and checksum workloads",
        },
    }, indent=2))


# ------------------------=
# FUNC: installed_acceptance
# DESC: Executes the mandatory distributed CPU, authority, cancellation, deadline, recovery, fencing, and persistence transitions.
# ------------------=
def installed_acceptance(work, firmware):
    receipt = json.loads((work / "result.json").read_text())
    assert receipt["independent_installs"] == 3 and receipt["iso_detached"] is True
    expected = [entry["node_id"] for entry in receipt["nodes"]]
    hub = EthernetHub(3, metadata_limit=8192).start()
    guests = []
    evidence = {"boundary": "three independently installed detached-media QEMU guests",
                "installation": receipt}
    try:
        # Configure the third endpoint in advance, but keep C powered off while
        # exercising the two-member pool. B is the consumer in this phase so
        # the later A/C colliding-task-ID check still starts from fresh counters.
        for number in (1, 2):
            guest = installed_guest(work, number, firmware, reuse=True)
            guest.mesh_port, guest.mesh_connect = hub.port, True
            guests.append(guest)
            guest.boot(False)
            assert node_id(guest.authenticate()) == expected[number - 1]
            guest.fast_commands = True
            configure_network(guest, 3)
        a, b = guests
        aid, bid, cid = expected
        for guest, peer in ((a, bid), (b, aid)):
            guest.wait(lambda state: live_peers(state) >= {peer},
                       "two installed nodes discovered", timeout=180)
        pair(a, b)
        b.launch("command", 5)
        policy(b, aid, "object", 0)
        advert = grant(b, aid, "resource-advertise", 0)
        a.launch("command", 5)
        a.command(f"pool advertise peer=node:{bid} grant={advert}")
        b.wait_compute(lambda values: values[10] >= 2 and values[11] >= 2,
                       "two-node compute and memory inventory")
        policy(a, bid, "compute", 11)
        rights = (grant(a, bid, "compute-request", 11), grant(a, bid, "compute-cancel", 11))
        b.launch("command", 5)
        job = submit(b, authorize_compute(b, 11), "checksum", "restartable", 4096, 600, aid, rights)
        result, state = wait_task(b, job, lambda t, _: t["state"] == 4, "two-node result")
        assert_fixture_result(result, aid, 4096, 11)
        assert state[12] == 0 and state[13] == 0
        evidence["two_node_pool"] = result
        (work / "two-node-result.json").write_text(json.dumps(result, indent=2))

        c = installed_guest(work, 3, firmware, reuse=True)
        c.mesh_port, c.mesh_connect = hub.port, True
        guests.append(c)
        c.boot(False)
        assert node_id(c.authenticate()) == cid
        c.fast_commands = True
        configure_network(c, 3)
        for guest, peers in ((a, {bid, cid}), (b, {aid, cid}), (c, {aid, bid})):
            guest.wait(lambda state: live_peers(state) >= peers, "third node discovered", timeout=180)
        pair(a, c)
        assert a.state()[25] == 2 and b.state()[25] >= 1 and c.state()[25] >= 1

        # A accepts B/C resource observations at scope zero before those peers
        # independently authorize A's scope-11 compute requests.
        a.launch("command", 5)
        policy(a, bid, "object", 0)
        advertise_b = grant(a, bid, "resource-advertise", 0)
        policy(a, cid, "object", 0)
        advertise_c = grant(a, cid, "resource-advertise", 0)
        for guest, peer, peer_grant in [(b, aid, advertise_b), (c, aid, advertise_c)]:
            guest.launch("command", 5)
            guest.command(f"pool advertise peer=node:{peer} grant={peer_grant}")
            publication = guest.wait(
                lambda values: values[494] > 0 or values[495] != 0,
                "authenticated resource publication result",
                timeout=90,
            )
            assert publication[495] == 0, {
                "stage": "authenticated resource publication result",
                "node": guest.number,
                "completed": publication[494],
                "error": publication[495],
            }
        a.wait_compute(lambda values: values[10] >= 3 and values[11] >= 3,
                       "remote compute and memory advertisements", timeout=180)

        grants = {}
        for guest, peer, label in [(b, aid, "b"), (c, aid, "c")]:
            policy(guest, peer, "compute", 11)
            grants[label] = (grant(guest, peer, "compute-request", 11),
                             grant(guest, peer, "compute-cancel", 11))

        a.launch("command", 5)
        compute_capability = authorize_compute(a, 11)
        # Two independently installed consumers start at task ID 1. Both must
        # execute concurrently on B without sharing context ownership.
        pair(b, c)
        c.launch("command", 5)
        policy(c, bid, "object", 0)
        advertise_to_c = grant(c, bid, "resource-advertise", 0)
        b.launch("command", 5)
        b.command(f"pool advertise peer=node:{cid} grant={advertise_to_c}")
        c.wait_compute(lambda values: values[10] >= 2 and values[11] >= 2,
                       "B resources published to second consumer", timeout=180)
        policy(b, cid, "compute", 11)
        c_grants = (grant(b, cid, "compute-request", 11),
                    grant(b, cid, "compute-cancel", 11))
        c.launch("command", 5)
        c_authority = authorize_compute(c, 11)
        a.launch("command", 5)
        a_job = submit(a, compute_capability, "counter", "restartable", 1_000_000, 900,
                       bid, grants["b"])
        c_job = submit(c, c_authority, "counter", "restartable", 1_000_000, 900,
                       bid, c_grants)
        assert a_job == c_job, {"first_consumer": a_job, "second_consumer": c_job}
        b.wait_compute(lambda values: values[5] == 2, "independent colliding jobs active", timeout=180)
        a_cancel = authorize_cancel(a, a_job)
        a.command(f"compute cancel {a_job} {a_cancel}")
        wait_task(a, a_job, lambda task, _: task["state"] == 6, "first consumer cancelled")
        b.wait_compute(lambda values: values[5] == 1, "second consumer remains active")
        wait_task(c, c_job, lambda task, _: task["state"] == 3, "other consumer unaffected")
        c_cancel = authorize_cancel(c, c_job)
        c.command(f"compute cancel {c_job} {c_cancel}")
        wait_task(c, c_job, lambda task, _: task["state"] == 6, "second consumer cancelled")
        b.wait_compute(lambda values: values[5] == 0, "both provider contexts released")
        evidence["concurrent_consumer_task_ids"] = {"task_id": a_job, "independent_cancel": True}

        first = submit(a, compute_capability, "checksum", "restartable", 4096, 600,
                       bid, grants["b"])
        wait_task(a, first, lambda current, _: current["node"] == bid and current["state"] in (2, 3),
                  "work placed on node B")
        completed, completed_state = wait_task(
            a, first, lambda current, _: current["state"] == 4 and any(current["digest"]),
            "typed remote result completed", timeout=300)
        assert_fixture_result(completed, bid, 4096, 11)
        assert completed_state[12] == 0 and completed_state[13] == 0
        evidence["remote_cpu"] = completed

        before_tasks = a.compute_state()[3]
        a.command(f"compute revoke {compute_capability}")
        a.command(f"compute submit scope=11 capability={compute_capability} kind=checksum locality=remote "
                  f"durability=restartable work=64 memory=65536 cpu=2 deadline=60 node={bid} "
                  f"request-grant={grants['b'][0]} cancel-grant={grants['b'][1]}")
        denied = a.wait_compute(lambda values: values[3] == before_tasks, "revoked compute denied")
        assert denied[12] == 0 and denied[13] == 0 and b.compute_state()[5] == 0
        evidence["revoked_authority_denied"] = True

        compute_capability = authorize_compute(a, 11)
        cancel_task = submit(a, compute_capability, "counter", "restartable", 1_000_000, 600,
                             bid, grants["b"])
        b.wait_compute(lambda values: values[5] > 0, "cancellable remote context active")
        cancel_capability = authorize_cancel(a, cancel_task)
        a.command(f"compute cancel {cancel_task} {cancel_capability}")
        cancelled, cancel_state = wait_task(
            a, cancel_task, lambda current, values: current["state"] == 6 and values[12] == 0 and values[13] == 0,
            "authoritative cancellation and reservation release")
        b.wait_compute(lambda values: values[5] == 0, "remote cancellation cleanup")
        evidence["cancelled"] = cancelled

        deadline_task = submit(a, compute_capability, "counter", "restartable", 1_000_000, 1,
                               bid, grants["b"])
        deadline, _ = wait_task(
            a, deadline_task, lambda current, values: current["state"] == 5 and current["error"] == 4
            and values[12] == 0 and values[13] == 0,
            "deadline failure and cleanup", timeout=180)
        evidence["deadline"] = deadline
        b.wait_compute(lambda state: state[5] == 0, "expired provider context reclaimed", timeout=180)

        recovery_task = submit(a, compute_capability, "counter", "restartable", 32_768, 900,
                               bid, grants["b"], cid, grants["c"])
        providers = {bid: b, cid: c}
        running, _ = wait_task(
            a, recovery_task, lambda t, _: t["state"] == 3 and t["epoch"] == 1
            and t["node"] in providers, "scheduler selected a running provider")
        owner = running["node"]
        alternate = cid if owner == bid else bid
        victim = providers[owner]
        victim.wait_compute(lambda state: state[5] == 1, "single provider context executing")
        assert providers[alternate].compute_state()[5] == 0
        before_loss = task_by_id(a.compute_state(), recovery_task)
        assert (before_loss["state"], before_loss["epoch"], before_loss["node"]) == (3, 1, owner)
        process = victim.process
        assert process.poll() is None
        victim.stop()
        assert process.poll() is not None
        recovered, released = wait_task(
            a, recovery_task, lambda t, state: t["state"] == 4 and t["epoch"] == 2
            and t["node"] == alternate and t["restarts"] == 1 and not any(state[12:14]),
            "same job completed on surviving provider with reservations released", timeout=360)
        assert_fixture_result(recovered, alternate, 32_768, 11, before_loss["cpu_ticks"])
        evidence["restartable_recovery"] = {"before_loss": before_loss, "result": recovered,
                                            "powered_off_guest": victim.number,
                                            "exit_status": process.returncode}

        last_seen = struct.unpack_from("<Q", projected_peer(a.state(), owner)[1], 76)[0]
        returned = installed_guest(work, victim.number, firmware, reuse=True)
        returned.mesh_port, returned.mesh_connect = hub.port, True
        guests[victim.number - 1] = returned
        returned.boot(False)
        assert node_id(returned.authenticate()) == owner
        a.wait(lambda state: owner in live_peers(state) and
               struct.unpack_from("<Q", projected_peer(state, owner)[1], 76)[0] > last_seen,
               "fresh advertisement from returned provider", timeout=180)
        stable, _ = wait_task(a, recovery_task,
                              lambda t, _: t["epoch"] == 2 and t["node"] == alternate
                              and t["state"] == 4, "recovered result stable after provider return")
        assert stable["digest"] == recovered["digest"]
        evidence["result_stable_after_return"] = True

        a.screenshot("compute-console-authoritative")
        a.key("esc")
        a.launch("task", 5)
        a.screenshot("compute-task-manager-authoritative")
        gui_state = a.compute_state()
        assert task_by_id(gui_state, first) == task_by_id(completed_state, first)
        evidence["gui_console_shared_state"] = True

        persisted = {entry["id"]: (entry["epoch"], entry["state"], entry["node"], entry["digest"])
                     for entry in tasks(a.compute_state())}
        a.stop()
        a = installed_guest(work, 1, firmware, reuse=True)
        a.mesh_port, a.mesh_connect = hub.port, True
        a.boot(False)
        guests[0] = a
        a.authenticate()
        restored = {entry["id"]: (entry["epoch"], entry["state"], entry["node"], entry["digest"])
                    for entry in tasks(a.compute_state())}
        assert all(restored.get(identity) == value for identity, value in persisted.items())
        evidence["installed_reboot_persistence"] = True
        evidence["ethernet"] = hub.traffic_snapshot()
        evidence["iso_attached_during_runtime"] = False
        (work / "ms11-result.json").write_text(json.dumps(evidence, indent=2))
    except Exception as error:
        evidence["failure"] = {"type": type(error).__name__, "detail": str(error)}
        evidence["ethernet"] = hub.traffic_snapshot()
        (work / "ms11-failure.json").write_text(json.dumps(evidence, indent=2))
        raise
    finally:
        for guest in guests:
            guest.stop()
        hub.close()


# ------------------------=
# FUNC: main
# DESC: Runs fresh installation and/or detached-media three-node compute acceptance in explicit phases.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True, type=pathlib.Path)
    parser.add_argument("--arch", choices=("aarch64", "x86_64"), default="aarch64")
    parser.add_argument("--accel", choices=("hvf", "tcg"), default="tcg")
    parser.add_argument("--firmware")
    parser.add_argument("--apple-gpu-node", type=int, choices=(1, 2, 3),
                        help="Attach Apple paravirtual graphics to this installed ARM HVF node")
    parser.add_argument("--iso", type=pathlib.Path,
                        help="Repository-local machine-compatible installer media; preserved in the receipt")
    parser.add_argument("--prepare-only", action="store_true")
    parser.add_argument("--run-only", action="store_true")
    args = parser.parse_args()
    assert not (args.prepare_only and args.run_only)
    if args.apple_gpu_node and (args.run_only or (args.arch, args.accel) != ("aarch64", "hvf")):
        parser.error("--apple-gpu-node is set during ARM HVF pool preparation")
    work = args.output.resolve()
    work.relative_to(ROOT / "builds/validation")
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1":
        raise SystemExit("Run through build-kit")
    if args.firmware is None:
        args.firmware = f"/opt/homebrew/share/qemu/edk2-{args.arch}-code.fd"
    if args.iso is None:
        args.iso = ROOT / ("build/test-media/InfinityOS-aarch64-qemu-models.bootmedia"
                          if args.arch == "aarch64" else "builds/InfinityOS-x86_64.iso")
    if not args.run_only:
        prepare(work, args.firmware, args.arch, args.accel, args.iso, args.apple_gpu_node)
    if not args.prepare_only:
        installed_acceptance(work, args.firmware)


if __name__ == "__main__":
    main()

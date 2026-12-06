#!/usr/bin/env python3
"""Bounded desktop observations on a new private installed ARM disk clone."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "builds/validation/desktop-repaint-dec06"
PRESERVED = ROOT / "builds/validation/image-generation/preserved-installed-dec05"
BASELINE = PRESERVED / "node-1/installed-after-reboot.raw"
spec = importlib.util.spec_from_file_location("desktop_repaint_image_guest", ROOT / "tools/image-installed-test.py")
image = importlib.util.module_from_spec(spec)
spec.loader.exec_module(image)
native = image.native


# ------------------------=
# FUNC: stamp
# DESC: Identifies a stopped immutable input without reading or changing its contents.
# ------------------=
def stamp(path):
    value = path.stat()
    return [value.st_dev, value.st_ino, value.st_size, value.st_mtime_ns]


# ------------------------=
# FUNC: prepare
# DESC: Clones only the preserved private installation, verifies its old kernel, and applies the current kernel through the existing bounded updater.
# ------------------=
def prepare(work, kernel):
    assert platform.system() == "Darwin" and platform.machine() == "arm64"
    assert BASELINE.is_file() and not BASELINE.is_symlink()
    assert kernel.resolve() == kernel and kernel.is_relative_to(ROOT) and kernel.is_file()
    image.stopped(BASELINE)
    before = stamp(BASELINE)
    old_kernel = PRESERVED / "attempts/final-reboot/artifacts/installed-kernel.elf"
    assert old_kernel.is_file()
    needed = kernel.stat().st_size * 3 + 2 * image.GIB
    assert shutil.disk_usage(work.parent).free >= needed, {"required_free_bytes": needed}
    work.mkdir()
    (work / "node-1").mkdir()
    artifacts = work / "artifacts"
    artifacts.mkdir()
    disk = work / "node-1/installed.raw"
    subprocess.run(["/bin/cp", "-c", str(BASELINE), str(disk)], check=True)
    assert not os.path.samefile(BASELINE, disk) and disk.stat().st_size == 64 * image.GIB
    updater = ROOT / "tools/update-installed-clone.py"
    subprocess.run(["python3", str(updater), str(disk), str(old_kernel), "--verify-only"], check=True)
    target = artifacts / "installed-kernel.elf"
    subprocess.run(["/bin/cp", "-c", str(kernel), str(target)], check=True)
    subprocess.run(["python3", str(updater), str(disk), str(target), "--apply"], check=True)
    subprocess.run(["python3", str(updater), str(disk), str(target), "--verify-only"], check=True)
    assert stamp(BASELINE) == before
    image.stopped(BASELINE)
    return {"baseline": str(BASELINE), "baseline_stamp": before, "disk": str(disk),
            "kernel": str(target), "kernel_source": str(kernel), "kernel_bytes": target.stat().st_size,
            "existing_loader_retained": True, "fresh_install": False, "canonical_media": False}


# ------------------------=
# FUNC: completed_frames
# DESC: Reads a coherent completed-frame ring while all guest CPUs remain running; retries a racing publication rather than pausing the VM.
# ------------------=
def completed_frames(guest):
    assert guest.frames_length == 10802 * 8
    for _ in range(12):
        header = struct.unpack("<2Q", guest.memory(guest.frames_address, 16))
        values = struct.unpack("<10802Q", guest.memory(guest.frames_address, guest.frames_length))
        after = struct.unpack("<2Q", guest.memory(guest.frames_address, 16))
        if header == after == values[:2] and header[0] == 1:
            latest = header[1]
            frames = []
            for index in range(3600):
                sequence, duration, timestamp = values[2 + index * 3:5 + index * 3]
                if max(1, latest - 3599) <= sequence <= latest and (sequence - 1) % 3600 == index:
                    frames.append([sequence, duration, timestamp])
            return sorted(frames)
        time.sleep(.005)
    raise AssertionError("Could not observe a coherent completed frame ring without pausing")


class LiveGuest(image.ImageGuest):
    # ------------------------=
    # FUNC: frame_report
    # DESC: Keeps inherited timeout diagnostics observational; even a failed setup never pauses the guest to sample frame history.
    # ------------------=
    def frame_report(self, label):
        frames = completed_frames(self)
        result = {"frames": frames, "guest_paused": False, "performance_acceptance": False}
        (self.work / f"{label}-frames.json").write_text(json.dumps(result, indent=2) + "\n")
        return result


# ------------------------=
# FUNC: summary
# DESC: Reports measured guest durations separately from host input-observation intervals, without inventing a smoothness acceptance threshold.
# ------------------=
def summary(values):
    values = sorted(values)
    if not values:
        return {"samples": 0}
    return {"samples": len(values), "median_ns": values[len(values) // 2],
            "p95_ns": values[(len(values) * 95 + 99) // 100 - 1], "max_ns": values[-1]}


# ------------------------=
# FUNC: live_state
# DESC: Reads a coherent pointer/session snapshot with a bounded deadline and no guest stop or clock manipulation.
# ------------------=
def live_state(guest, timeout=5):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        assert guest.process.poll() is None
        state = guest.state()
        if state is not None:
            return state
        time.sleep(.005)
    raise AssertionError("No coherent live UI snapshot")


# ------------------------=
# FUNC: observe
# DESC: Samples quiet desktop or real USB motion, recording delivered pointer transitions and complete guest frame timings separately.
# ------------------=
def observe(guest, label, movements, quiet_seconds=6):
    initial = completed_frames(guest)
    first_sequence = initial[-1][0] if initial else 0
    observations = []
    if movements:
        for index in range(movements):
            before = live_state(guest)
            assert before[4] == 5 and before[9] & 3 == 3 and before[15] == 0
            delta = 9 if before[13] < 650 else -9
            sent = time.monotonic_ns()
            guest.qmp("input-send-event", {"events": [{"type": "rel", "data": {"axis": "x", "value": delta}}]})
            accepted = time.monotonic_ns()
            deadline = accepted + 5_000_000_000
            polls = 0
            last_poll_ns = accepted
            while time.monotonic_ns() < deadline:
                current = guest.state()
                seen = time.monotonic_ns()
                polls += 1
                if current is not None and current[13:15] != before[13:15]:
                    assert current[4] == 5 and current[15] == 0
                    assert (current[13] - before[13]) * delta > 0
                    observations.append({"index": index, "before": list(before[13:16]),
                        "after": list(current[13:16]), "host_sent_ns": sent,
                        "host_qmp_accepted_ns": accepted, "host_observed_ns": seen,
                        "host_observation_interval_ns": seen - sent, "polls": polls,
                        "last_poll_gap_ns": seen - last_poll_ns})
                    break
                last_poll_ns = seen
                time.sleep(.005)
            else:
                raise AssertionError({"undelivered_pointer": index, "before": before[13:16]})
            time.sleep(.025)
    else:
        deadline = time.monotonic() + quiet_seconds
        while time.monotonic() < deadline:
            current = live_state(guest)
            assert current[4] == 5 and current[9] & 3 == 3
            time.sleep(.1)
    final = completed_frames(guest)
    samples = [frame for frame in final if frame[0] > first_sequence]
    durations = [frame[1] for frame in samples if frame[1] != 0xffffffffffffffff]
    return {"label": label, "quiet_seconds": quiet_seconds if not movements else 0,
            "first_frame_sequence": first_sequence, "frames": samples,
            "guest_frame_durations": summary(durations), "pointer_observations": observations,
            "host_input_observation_intervals": summary([v["host_observation_interval_ns"] for v in observations]),
            "timing_boundary": "Host QMP submission to live pointer snapshot; includes host transport and polling",
            "guest_paused": False, "smoothness_acceptance": False}


# ------------------------=
# FUNC: pixels
# DESC: Captures unmodified display pixels and extracts an explicitly bounded review region without text matching.
# ------------------=
def pixels(guest, label, roi):
    path = guest.screenshot(label)
    width, height, data = native.desktop.read_pixels(path)
    x, y, w, h = roi
    assert 0 <= x < x + w <= width and 0 <= y < y + h <= height
    return path, b"".join(data[(row * width + x) * 3:(row * width + x + w) * 3] for row in range(y, y + h))


# ------------------------=
# FUNC: exercise
# DESC: Authenticates the cloned installation, observes idle/motion, and optionally captures the existing saved image in its real translucent Preview window.
# ------------------=
def exercise(guest, proof, preview_path, preview_only):
    guest.boot(False)
    state = guest.authenticate()
    assert state[3] == 1 and state[4] == 5 and state[9] & 3 == 3
    guest.width, guest.height = state[11:13]
    blocks = guest.qmp("query-block")
    assert not any(block.get("removable") and block.get("inserted") for block in blocks)
    proof.update(disk_only_authenticated=True, devices=blocks, display=list(state[11:13]))
    if not preview_only:
        proof["stages"].append(observe(guest, "desktop-idle", 0))
        proof["stages"].append(observe(guest, "desktop-pointer", 24))
        proof["desktop_screenshot"] = str(guest.screenshot("desktop-pointer"))
    if preview_path:
        import zlib

        # ------------------------=
        # FUNC: navigator_state
        # DESC: Waits for a coherent native Navigator transition without pausing the guest.
        # ------------------=
        def navigator_state(predicate):
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline:
                value = native.read(guest, "INFINITY_NAVIGATOR_DIAGNOSTIC_SNAPSHOT", 64)
                assert value[:2] == (0x494e464e41563131, 1)
                if predicate(value):
                    return value
                time.sleep(.2)
            raise AssertionError(("Navigator transition timed out", value))

        # This private fixture's production screenshot places the Infinity
        # launcher at (221,720). The inherited 54%-dock helper targets Files.
        assert (guest.width, guest.height) == (1024, 768)
        native.adaptive_click(guest, 221, 720)
        guest.wait(lambda s: s[4] == 6, "launcher opened", timeout=30)
        guest.text("command")
        guest.key("ret")
        guest.wait(lambda s: s[4] == 5 and s[71] > 0, "Command Window opened", timeout=30)
        parent = str(Path(preview_path).parent)
        guest.text("navigator " + parent)
        guest.key("ret")
        state = navigator_state(lambda s: s[3] and s[14] == zlib.crc32(parent.encode()))
        x, y, width, height = state[4:8]
        scale = state[8]
        # Shared files.main.list is right/top anchored at width-100,85 with
        # size42x28. files.main.contents is left/top anchored at216,118.
        # These are the packaged fixture's authored native screen bindings.
        native.adaptive_click(guest, x + width - 79 * scale, y + 99 * scale)
        state = navigator_state(lambda s: s[21] == 0)
        assert state[22] == 0, "Expected newly navigated list at its origin"
        visible_rows = max(0, (height - 208 * scale) // (34 * scale))
        for row in range(2, min(state[15] + 2, visible_rows)):
            native.adaptive_click(guest, x + 271 * scale,
                                  y + (166 + row * 34) * scale, button="right")
            state = navigator_state(lambda s: s[17] and s[16] == row)
            if state[27] == zlib.crc32(preview_path.encode()):
                break
            guest.key("esc")
            navigator_state(lambda s: not s[17])
        else:
            raise AssertionError("Saved Preview object was not in the bounded visible list")
        assert any(state[28:30]), "Preview must target an actual stored object"
        preview_object = list(state[28:30])
        context_bounds = list(state[23:27])
        context_path = guest.screenshot("preview-native-context")
        # The existing native preview default is centered at 800x560 at this
        # fixture's scale. The inset glass-side strip avoids title text, content,
        # cursor motion at mid-screen, and the command caret behind the sheet.
        w = min(800, guest.width - 32)
        h = min(560, guest.height - 48)
        roi = ((guest.width - w) // 2 + 8, (guest.height - h) // 2 + 85, 8, 100)
        before_path, before = pixels(guest, "before-preview", roi)
        # ContextAction::Preview is the second object action, using the real
        # clamped menu geometry (6px inset and28px rows), not the CLI resolver.
        mx, my, mw, mh = context_bounds
        native.adaptive_click(guest, mx + 70 * scale, my + 48 * scale)
        navigator_state(lambda s: not s[17])
        time.sleep(1)
        opened_path, opened = pixels(guest, "preview-opened", roi)
        assert opened != before, "Preview must change actual overlay pixels"
        proof["stages"].append(observe(guest, "preview-idle", 0))
        after_path, after = pixels(guest, "preview-after-idle", roi)
        proof["preview"] = {"path": preview_path, "roi": list(roi),
            "object_id_words": preview_object, "native_context_screenshot": str(context_path),
            "before_screenshot": str(before_path), "opened_screenshot": str(opened_path),
            "after_idle_screenshot": str(after_path),
            "changed_channel_bytes": sum(a != b for a, b in zip(opened, after)),
            "visual_review_pending": True}
        proof["stages"].append(observe(guest, "preview-pointer", 24))
        proof["preview"]["motion_screenshot"] = str(guest.screenshot("preview-after-pointer"))
        guest.key("esc")
    proof["pointer_delivery_passed"] = True


# ------------------------=
# FUNC: main
# DESC: Runs only through build-kit on a new named private fixture, preserving baseline identity and stopping only this helper's guest on every exit.
# ------------------=
def main():
    assert os.environ.get("INFINITY_BUILD_KIT_ACTIVE") == "1", "Use ./build-kit run python3 tools/desktop-repaint-installed-test.py"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name", required=True, help="New short evidence directory name; never reused")
    parser.add_argument("--kernel", type=Path, default=ROOT / "build/aarch64/installed-kernel-qemu.elf")
    parser.add_argument("--preview-path", default="/home/ms9node01/documents/image-375fa14.bmp")
    parser.add_argument("--prepare-only", action="store_true")
    parser.add_argument("--preview-only", action="store_true", help="Retry only Preview observations after desktop checks already passed")
    args = parser.parse_args()
    assert args.name and len(args.name) <= 16 and all(c.isalnum() or c in "-_" for c in args.name)
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    work = EVIDENCE / args.name
    assert not work.exists() and len(str(work / "node-1/qmp.sock").encode()) < 104
    kernel = args.kernel.absolute()
    proof = {"version": 1, "stages": [], "pointer_delivery_passed": False,
             "fresh_install": False, "canonical_media": False, "guest_paused": False}
    guest = None
    try:
        proof["preparation"] = prepare(work, kernel)
        if not args.prepare_only:
            guest = LiveGuest(work, image.mode_configuration(True))
            exercise(guest, proof, args.preview_path, args.preview_only)
    except BaseException as error:
        proof["failure"] = repr(error)
        if guest is not None and guest.process is not None and guest.process.poll() is None:
            try:
                proof["failure_screenshot"] = str(guest.screenshot("failure"))
            except BaseException as capture_error:
                proof["capture_failure"] = repr(capture_error)
        raise
    finally:
        if guest is not None:
            guest.stop()
        image.stopped(BASELINE)
        if "preparation" in proof:
            assert stamp(BASELINE) == proof["preparation"]["baseline_stamp"]
        if work.exists():
            (work / "result.json").write_text(json.dumps(proof, indent=2) + "\n")


if __name__ == "__main__":
    main()

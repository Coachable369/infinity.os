#!/usr/bin/env python3
"""Measure real Bonsai source streaming on an isolated, disk-only ARM installation."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / 'builds/validation/image-generation/preserved-installed-dec05/node-1/installed-after-reboot.raw'
spec = importlib.util.spec_from_file_location('bonsai_image_guest', ROOT / 'tools/image-installed-test.py')
image = importlib.util.module_from_spec(spec)
spec.loader.exec_module(image)
native = image.native

# ------------------------=
# FUNC: stamp
# DESC: Records immutable baseline identity without rereading model or disk contents.
# ------------------=
def stamp(path):
    value = path.stat()
    return [value.st_dev, value.st_ino, value.st_size, value.st_mtime_ns]

# ------------------------=
# FUNC: main
# DESC: Updates only a new private APFS clone, authenticates without installation media, and measures real input/output counters.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE') == '1', 'Use ./build-kit run python3 tools/bonsai-installed-benchmark.py'
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--kernel', type=Path, required=True)
    parser.add_argument('--name', required=True)
    parser.add_argument('--timeout', type=int, default=900)
    parser.add_argument('--widget-picker', action='store_true', help='Verify model picker interaction before the measured request')
    args = parser.parse_args()
    assert 0 < len(args.name) <= 16 and all(c.isalnum() or c in '-_' for c in args.name)
    assert 60 <= args.timeout <= 1800
    kernel = args.kernel.resolve()
    assert kernel.is_relative_to(ROOT) and kernel.is_file()
    image.stopped(BASELINE)
    original = stamp(BASELINE)
    work = ROOT / 'builds/validation/bonsai-installed' / args.name
    work.parent.mkdir(parents=True, exist_ok=True)
    assert not work.exists()
    assert shutil.disk_usage(work.parent).free > 3 * kernel.stat().st_size + 2 * image.GIB
    work.mkdir(); (work / 'node-1').mkdir(); (work / 'artifacts').mkdir()
    disk = work / 'node-1/installed.raw'
    subprocess.run(['/bin/cp', '-c', str(BASELINE), str(disk)], check=True)
    assert not os.path.samefile(BASELINE, disk)
    target = work / 'artifacts/installed-kernel.elf'
    subprocess.run(['/bin/cp', '-c', str(kernel), str(target)], check=True)
    subprocess.run(['python3', str(ROOT / 'tools/update-installed-clone.py'), str(disk), str(target), '--apply', '--verify-write-ranges-only'], check=True)
    proof = dict(baseline=str(BASELINE), baseline_stamp=original, kernel=str(kernel),
                 installed_acceptance=False, fresh_install=False, canonical_media=False,
                 model_payload_changed=False, audio_regression_tested=False,
                 clone_verification="boot records and written kernel ranges; no full-disk comparison")
    guest = image.ImageGuest(work, image.mode_configuration(True))
    try:
        guest.boot(False)
        state = guest.authenticate()
        assert state[3] == 1 and state[4] == 5 and state[9] & 3 == 3
        guest.width, guest.height = state[11:13]
        devices = guest.qmp('query-block')
        assert not any(d.get('removable') and d.get('inserted') for d in devices)
        proof['devices'] = devices
        proof['disk_only_authenticated'] = True
        if args.widget_picker:
            proof['widget_picker']=image.widget.verify_model_picker(guest,native)
        result = native.benchmark_generation(guest, 'Create a simple calculator application.', args.timeout,
            dict(expected_coding_model='Ternary Bonsai 2 27B', source='preserved full-model installed fixture',
                 runtime_coding_model_identity_verified=False), live_draft=True)
        result['hardware']['command'] = json.loads((guest.work / 'qemu-command.json').read_text())
        (Path(result['evidence_directory']) / 'evidence.json').write_text(json.dumps(result, indent=2) + '\n')
        proof['benchmark'] = result
        proof['installed_acceptance'] = result['benchmark_completed']
    except BaseException as error:
        proof['failure'] = repr(error)
        proof['benchmark'] = getattr(guest, 'benchmark_evidence', None)
        if guest.process is not None and guest.process.poll() is None:
            try:
                proof['failure_screenshot'] = str(guest.screenshot('bonsai-benchmark-failed'))
            except BaseException as capture_error:
                proof['capture_failure'] = repr(capture_error)
        raise
    finally:
        guest.stop()
        assert stamp(BASELINE) == original
        image.stopped(BASELINE)
        (work / 'result.json').write_text(json.dumps(proof, indent=2) + '\n')

if __name__ == '__main__':
    main()

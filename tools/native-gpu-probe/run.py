"""Disposable native SVGA3 compute proof; never boots or modifies a user VM.

This is an EFI protocol/numerical harness, not installed InfinityOS inference
acceptance. CPU source extraction below constructs a benchmark comparator;
acceptance is actual GPU readback versus an independent arithmetic oracle.
"""
from pathlib import Path
import argparse
import hashlib
import json
import os
import shutil
import statistics
import struct
import subprocess
import sys
import time
import uuid
import zlib

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(__file__).resolve().parent

# ------------------------=
# FUNC: run
# DESC: Executes a bounded diagnostic command while retaining its output in the owned run directory.
# ------------------=
def run(work, *args, timeout=60):
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True, timeout=timeout)
    with (work / 'commands.log').open('ab') as log:
        log.write((str(args) + '\n').encode())
        log.write(result.stdout + result.stderr)
    result.check_returncode()
    return result.stdout.decode(errors='replace')

# ------------------------=
# FUNC: header
# DESC: Creates one checksummed GPT header for disposable probe media.
# ------------------=
def header(here, other, table, sectors, entries, guid):
    data = bytearray(512)
    struct.pack_into('<8sIIIIQQQQ16sQIII', data, 0, b'EFI PART', 0x10000, 92,
                     0, 0, here, other, 34, sectors - 34, guid, table,
                     128, 128, zlib.crc32(entries))
    struct.pack_into('<I', data, 16, zlib.crc32(data[:92]))
    return data

# ------------------------=
# FUNC: media
# DESC: Constructs an isolated 64 MiB EFI boot disk with no installed-system payload or user data.
# ------------------=
def media(work):
    raw = work / 'boot.raw'
    size = 64 * 1024**2
    sectors = size // 512
    mbr = bytearray(512)
    mbr[450] = 0xee
    struct.pack_into('<II', mbr, 454, 1, sectors - 1)
    mbr[510:] = b'\x55\xaa'
    entries = bytearray(128 * 128)
    entries[:16] = uuid.UUID('c12a7328-f81f-11d2-ba4b-00a0c93ec93b').bytes_le
    entries[16:32] = uuid.uuid4().bytes_le
    struct.pack_into('<QQQ', entries, 32, 2048, sectors - 34, 0)
    guid = uuid.uuid4().bytes_le
    with raw.open('wb') as file:
        file.truncate(size)
        for offset, data in [(0, mbr), (512, header(1, sectors-1, 2, sectors, entries, guid)),
                             (1024, entries), ((sectors-33)*512, entries),
                             ((sectors-1)*512, header(sectors-1, 1, sectors-33, sectors, entries, guid))]:
            file.seek(offset)
            file.write(data)
    image = str(raw) + '@@1048576'
    run(work, 'mformat', '-i', image, '-T', sectors-2081, '-h', 64, '-s', 32, '::')
    run(work, 'mmd', '-i', image, '::/EFI', '::/EFI/BOOT')
    run(work, 'mcopy', '-i', image, work/'BOOTAA64.EFI', '::/EFI/BOOT/BOOTAA64.EFI')
    return raw

# ------------------------=
# FUNC: cpu_comparator
# DESC: Extracts unchanged native dot-product functions for timing without linking unrelated inference or audio operations.
# ------------------=
def cpu_comparator(work):
    path = ROOT / 'kernel/runtime/ai/qwen/bonsai_math.c'
    text = path.read_text()
    result = '#include <stdint.h>\n#include <stddef.h>\n#include <arm_neon.h>\n'
    for name in ['bonsai_batch_load', 'bonsai_batch_half', 'bonsai_planar_dotprod']:
        start = text.index('// ------------------------=\n// FUNC: ' + name)
        end = text.index('{', start) + 1
        depth = 1
        while depth:
            depth += (text[end] == '{') - (text[end] == '}')
            end += 1
        part = text[start:end]
        if name == 'bonsai_planar_dotprod':
            part = part.replace('static void bonsai_planar_dotprod', 'void cpu_planar')
            part = part.replace('FUNC: bonsai_planar_dotprod', 'FUNC: cpu_planar')
        result += part + '\n'
    (work/'cpu-subset.c').write_text(result)
    return hashlib.sha256(path.read_bytes()).hexdigest()

# ------------------------=
# FUNC: evidence
# DESC: Verifies structured command completions and both numerical oracles; reports throughput without asserting an inference speedup.
# ------------------=
def evidence(work, disabled):
    raw = (work/'gpu-caps.bin').read_bytes()
    assert len(raw) % 8 == 0
    data = struct.unpack('<' + 'Q'*(len(raw)//8), raw)
    assert data[0] == 0x494e464750553031 and data[1] == 1 and data[2] == len(data)
    assert data[3] == 0 and data[4] == 0x040615ad
    result = dict(device='SVGA3', device_id=data[4], command_caps=data[13],
                  shader_model_5=data[26], installed_os_acceptance=False,
                  inference_acceleration=False, matrix_width=5120, matrix_rows=16384)
    marker = 0x42415443484d4154
    if disabled:
        assert data[26] == 0 and marker not in data and 0x434d4450524f4245 not in data
        result['unsupported_device_skipped'] = True
        return result
    assert data[26] == 1
    start = data.index(0x434f4d5055544531) + 1
    batch = data.index(marker)
    for i in range(start, batch, 3):
        assert data[i+1:i+3] == (1, 0), (data[i], data[i+1:i+3])
    frequency = data[batch+1]
    assert frequency > 0
    gpu = []
    for n in range(11):
        at = batch + 2 + n*3
        assert data[at:at+2] == (1, 0)
        gpu.append(data[at+2] * 1000 / frequency)
    assert data[batch+35] == 0, 'independent arithmetic mismatch'
    cpu_at = data.index(0x4350554d41543031)
    cpu = [value*1000/frequency for value in data[cpu_at+1:cpu_at+11]]
    assert data[cpu_at+11] == 0, 'production arithmetic mismatch'
    result.update(numerical_mismatches=0, cold_gpu_ms=gpu[0], warm_gpu_ms=gpu[1:],
                  single_cpu_ms=cpu, gpu_median_ms=statistics.median(gpu[1:]),
                  cpu_median_ms=statistics.median(cpu))
    result['single_cpu_over_gpu'] = result['cpu_median_ms']/result['gpu_median_ms']
    return result

# ------------------------=
# FUNC: main
# DESC: Builds and boots only a newly created private ARM probe VM; guarantees bounded shutdown and never selects an existing VM.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--disable-3d', action='store_true')
    args = parser.parse_args()
    if os.environ.get('INFINITY_BUILD_KIT_ACTIVE') != '1':
        raise SystemExit('Run through ./build-kit run python3 tools/native-gpu-probe/run.py')
    work = ROOT/'builds/validation/native-gpu'/str(time.time_ns())
    work.mkdir(parents=True)
    name = 'infinity-gpu-probe-' + work.name
    (work/'owner.json').write_text(json.dumps(dict(name=name, purpose='disposable native compute probe')))
    cpu_hash = cpu_comparator(work)
    run(work, sys.executable, SOURCE/'shader.py', work/'shader.h')
    clang = '/opt/homebrew/opt/llvm/bin/clang'
    linker = '/opt/homebrew/opt/lld/bin/lld-link'
    for source, target in [(SOURCE/'probe.c', 'probe.obj'), (work/'cpu-subset.c', 'math.obj')]:
        run(work, clang, '--target=aarch64-pc-windows-msvc', '-ffreestanding', '-fshort-wchar',
            '-fno-stack-protector', '-fno-builtin', '-O3', '-ffp-contract=off', '-mstrict-align',
            '-I'+str(work), '-c', source, '-o', work/target)
    run(work, linker, '/subsystem:efi_application', '/entry:efi_main', '/nodefaultlib', '/machine:arm64',
        '/out:'+str(work/'BOOTAA64.EFI'), work/'probe.obj', work/'math.obj')
    raw = media(work)
    vdi = work/'boot.vdi'
    run(work, 'VBoxManage', 'convertfromraw', raw, vdi, '--format', 'VDI')
    created = False
    try:
        run(work, 'VBoxManage', 'createvm', '--name', name, '--platform-architecture', 'arm',
            '--ostype', 'Other_arm64', '--basefolder', work, '--register')
        created = True
        run(work, 'VBoxManage', 'modifyvm', name, '--memory', 2048, '--cpus', 2, '--firmware', 'efi',
            '--graphicscontroller', 'vmsvga', '--accelerate-3d', 'off' if args.disable_3d else 'on',
            '--vram', 128, '--audio-enabled', 'off', '--nic1', 'none', '--boot1', 'disk', '--boot2', 'none')
        run(work, 'VBoxManage', 'storagectl', name, '--name', 'VirtioSCSI', '--add', 'virtio-scsi', '--controller', 'VirtIO')
        run(work, 'VBoxManage', 'storageattach', name, '--storagectl', 'VirtioSCSI', '--port', 0,
            '--device', 0, '--type', 'hdd', '--medium', vdi)
        run(work, 'VBoxManage', 'startvm', name, '--type', 'headless')
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            state = run(work, 'VBoxManage', 'showvminfo', name, '--machinereadable')
            if 'VMState="poweroff"' in state:
                break
            time.sleep(1)
        else:
            raise TimeoutError('Private probe exceeded its 90-second deadline')
        exported = work/'result.raw'
        run(work, 'VBoxManage', 'clonemedium', 'disk', vdi, exported, '--format', 'RAW')
        run(work, 'mcopy', '-i', str(exported)+'@@1048576', '::/gpu-caps.bin', work/'gpu-caps.bin')
        result = evidence(work, args.disable_3d)
        result.update(cpu_source_sha256=cpu_hash, vbox_version=run(work,'VBoxManage','--version').strip(),
                      source_revision=run(work,'git','rev-parse','HEAD').strip())
        (work/'result.json').write_text(json.dumps(result, indent=2)+'\n')
        print(json.dumps(dict(evidence=str(work/'result.json'), **result)), flush=True)
    finally:
        if created:
            state = run(work, 'VBoxManage', 'showvminfo', name, '--machinereadable')
            if 'VMState="running"' in state:
                run(work, 'VBoxManage', 'controlvm', name, 'poweroff')
            run(work, 'VBoxManage', 'unregistervm', name)
        run(work, 'VBoxManage', 'closemedium', 'disk', vdi)

if __name__ == '__main__':
    main()

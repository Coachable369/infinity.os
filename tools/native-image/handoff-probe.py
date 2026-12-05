#!/usr/bin/env python3
"""Exercise the actual ARM port's two-phase reset and terminal cleanup without model inference."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
LLVM = Path("/opt/homebrew/opt/llvm/bin")
MAGIC = 0x494D4748414E4431


# ------------------------=
# FUNC: run
# DESC: Runs bounded child tools under the already-authorized build-kit invocation.
# ------------------=
def run(command, **options):
    return subprocess.run([str(value) for value in command], cwd=ROOT, check=True, **options)


# ------------------------=
# FUNC: main
# DESC: Links the unmodified production port with counted inference wrappers and verifies native state and private-memory receipts.
# ------------------=
def main():
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1":
        raise SystemExit("Use ./build-kit run python3 tools/native-image/handoff-probe.py")
    parser = argparse.ArgumentParser()
    parser.add_argument("--allocator", action="store_true", help="Exercise actual native allocation boundaries and full VAE graph size")
    parser.add_argument("--queue", action="store_true", help="Exercise actual queued cancellation, deadline, retry cadence and reuse without model inference")
    args = parser.parse_args()
    if args.allocator and args.queue:
        parser.error("Choose only one focused fixture")
    target = ROOT / "build/native-image/aarch64"
    prefix = "queue-arm-" if args.queue else ("allocator-arm-" if args.allocator else "handoff-arm-")
    evidence = ROOT / "builds/validation/image-generation" / (prefix + str(time.time_ns()))
    evidence.mkdir(parents=True)
    native = evidence / "production.o"
    shutil.copyfile(target / "private-native.o", native)
    command = json.loads(next(target.glob("*-port.c.json")).read_text())["command"]
    command[command.index("-c") + 1] = str(ROOT / "tools/native-image/handoff-probe.c")
    command[command.index("-MF") + 1] = str(evidence / "probe.d")
    command[command.index("-o") + 1] = str(evidence / "probe.o")
    # Public declarations must be renamed by the fixture itself, not the port's forced engine include.
    forced = command.index(str(ROOT / "tools/native-image/engine.h"))
    del command[forced - 1:forced + 1]
    if args.allocator:
        command.append("-DIMAGE_ALLOCATOR_TEST")
    if args.queue:
        command.append("-DIMAGE_QUEUE_TEST")
    run(command)
    builtins = sorted((ROOT / "build/cargo/aarch64-unknown-none-softfloat/release/deps").glob("libcompiler_builtins-*.rlib"),
                      key=lambda path: path.stat().st_mtime, reverse=True)
    if not builtins:
        raise RuntimeError("Missing production ARM compiler builtins")
    executable = evidence / "probe.elf"
    run(["/opt/homebrew/opt/lld/bin/ld.lld", "-nostdlib", "--gc-sections", "-T",
         ROOT / "tools/image-native-probe/link.ld", evidence / "probe.o", native, builtins[0],
         "--wrap=infinity_image_private_image_generate_latent", "--wrap=infinity_image_private_image_decode_latent",
         "-o", executable])
    receipt = evidence / "receipt.bin"
    with (evidence / "qemu.log").open("wb") as log:
        run(["qemu-system-aarch64", "-machine", "virt", "-cpu", "host", "-accel", "hvf", "-m", "10G",
             "-nographic", "-monitor", "none", "-serial", "file:" + str(receipt), "-kernel", executable],
            stdout=log, stderr=log, timeout=120 if args.allocator else 60)
    data = receipt.read_bytes()
    if not data or len(data) % 56:
        raise RuntimeError("Incomplete lifecycle receipt: " + str(evidence))
    rows = [struct.unpack_from("<7Q", data, offset) for offset in range(0, len(data), 56)]
    count = 5 if args.queue else (10 if args.allocator else 8)
    if any(row[0] != MAGIC or row[1] in (8, 9) for row in rows) or rows[-1][1:3] != (2, count):
        raise RuntimeError("Native lifecycle failed: " + repr(rows[-1]) + " in " + str(evidence))
    cases = [dict(mode=row[2], stage=row[3], error=row[4], peak_bytes=row[5], decoder_calls=row[6])
             for row in rows if row[1] == 1]
    if [case["mode"] for case in cases] != list(range(count)):
        raise RuntimeError("Missing lifecycle cases")
    result = dict(architecture="aarch64", accelerator="hvf", cases=cases,
                  production_object_sha256=hashlib.sha256(native.read_bytes()).hexdigest(),
                  image_generation_verified=False, model_inference=False,
                  full_width_allocator=args.allocator,
                  queued_cancellation_deadline_cadence=args.queue,
                  queued_prompt_erasure=args.queue,
                  production_port_reset=not args.queue, latent_and_heap_erasure=not args.queue,
                  cancellation_and_absolute_deadline_tested=not args.allocator)
    (evidence / "evidence.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2), flush=True)
    print(evidence, flush=True)


if __name__ == "__main__":
    main()

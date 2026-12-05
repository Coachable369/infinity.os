#!/usr/bin/env python3
"""Measure actual ARM GGML kernel code generation without loading a model or desktop."""
import hashlib
import json
import os
from pathlib import Path
import statistics
import struct
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
LLVM = Path("/opt/homebrew/opt/llvm/bin")
MAGIC = 0x494D474D41544831


# ------------------------=
# FUNC: run
# DESC: Executes bounded child tools under the already authorized build-kit invocation.
# ------------------=
def run(command, **options):
    return subprocess.run([str(value) for value in command], cwd=ROOT, check=True, **options)


# ------------------------=
# FUNC: object_copy
# DESC: Isolates test symbols while exposing only existing local dot kernels for direct behavioral calls.
# ------------------=
def object_copy(source, destination, prefix, names):
    run([LLVM / "llvm-objcopy", "--prefix-symbols=" + prefix, source, destination])
    run([LLVM / "llvm-objcopy", *["--globalize-symbol=" + prefix + name for name in names], destination])


# ------------------------=
# FUNC: main
# DESC: Compiles old strict hot units, links them beside the real production object, and saves binary numeric and timing evidence.
# ------------------=
def main():
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1":
        raise SystemExit("Use ./build-kit run python3 tools/native-image/math-probe.py")
    target = ROOT / "build/native-image/aarch64"
    destination = ROOT / "builds/validation/image-generation" / ("math-arm-" + str(time.time_ns()))
    destination.mkdir(parents=True)
    kernels = ("ggml_vec_dot_f32", "ggml_vec_dot_f16", "ggml_vec_dot_q4_0_q8_0")
    baseline = []
    base_command = None
    for index, name in ((4, "ggml.c"), (7, "ggml-quants.c")):
        command = json.loads((target / f"{index}-{name}.json").read_text())["command"]
        command = [value for value in command if value not in
                   ("-mno-strict-align", "-Dmemcpy=__builtin_memcpy", "-Dmemset=__builtin_memset")]
        command[command.index("-MF") + 1] = str(destination / (name + ".d"))
        command[command.index("-o") + 1] = str(destination / (name + ".o"))
        run(command)
        renamed = destination / ("old-" + name + ".o")
        own_names = kernels[:2] if name == "ggml.c" else kernels[2:]
        object_copy(destination / (name + ".o"), renamed, "old_", own_names)
        baseline.append(renamed)
        if name == "ggml.c":
            base_command = command.copy()
    current = destination / "production.o"
    object_copy(target / "private-native.o", current, "new_",
                ["infinity_image_private_" + name for name in (*kernels, "image_cpu_supported")])
    run([LLVM / "llvm-objcopy", "--redefine-sym=new___extenddftf2=__extenddftf2",
         "--redefine-sym=new___trunctfdf2=__trunctfdf2", current])
    builtins = sorted((ROOT / "build/cargo/aarch64-unknown-none-softfloat/release/deps").glob("libcompiler_builtins-*.rlib"),
                      key=lambda path: path.stat().st_mtime, reverse=True)
    if not builtins:
        raise RuntimeError("Missing production ARM compiler builtins")
    base_command[base_command.index("-c") + 1] = str(ROOT / "tools/native-image/math-probe.c")
    base_command[base_command.index("-MF") + 1] = str(destination / "probe.d")
    base_command[base_command.index("-o") + 1] = str(destination / "probe.o")
    run(base_command)
    executable = destination / "probe.elf"
    run(["/opt/homebrew/opt/lld/bin/ld.lld", "-nostdlib", "--gc-sections", "-T",
         ROOT / "tools/image-native-probe/link.ld", destination / "probe.o", *baseline, current, builtins[0],
         "--defsym=old_memcpy=new_infinity_image_private_memcpy", "-o", executable])
    (destination / "inputs.json").write_text(json.dumps({
        "production_object_sha256": hashlib.sha256((target / "private-native.o").read_bytes()).hexdigest(),
        "probe_elf_sha256": hashlib.sha256(executable.read_bytes()).hexdigest(),
        "baseline_policy": "same pinned source; strict alignment and no builtin memory operations",
        "production_manifest": json.loads((target / "manifest.json").read_text()),
    }, indent=2) + "\n")
    receipt = destination / "receipt.bin"
    with (destination / "qemu.log").open("wb") as log:
        run(["qemu-system-aarch64", "-machine", "virt", "-cpu", "host", "-accel", "hvf", "-m", "512M",
             "-nographic", "-monitor", "none", "-serial", "file:" + str(receipt), "-kernel", executable],
            stdout=log, stderr=log, timeout=60)
    data = receipt.read_bytes()
    if not data or len(data) % 72:
        raise RuntimeError("Incomplete binary math receipt: " + str(destination))
    rows = [struct.unpack_from("<9Q", data, offset) for offset in range(0, len(data), 72)]
    if any(row[0] != MAGIC or row[1] == 9 for row in rows) or rows[-1][1:3] != (3, 38):
        raise RuntimeError("Native math contract failed: " + str(rows[-1]) + " in " + str(destination))
    numerical = [row for row in rows if row[1] == 1]
    if len(numerical) != 38 or any(row[7] != row[8] for row in numerical):
        raise RuntimeError("Native math numeric mismatch")
    timings = []
    for format_id, name in enumerate(("f32", "f16", "q4_0_q8_0")):
        for offset in (0, 1):
            measured = [row for row in rows if row[1] == 2 and row[2] == format_id and row[4] == offset]
            if len(measured) != 3:
                raise RuntimeError("Missing bounded timing samples")
            before = statistics.median(row[5] for row in measured)
            after = statistics.median(row[6] for row in measured)
            timings.append(dict(format=name, non_vector_aligned=bool(offset), baseline_ns=before,
                                optimized_ns=after, speedup=before / after))
    evidence = dict(architecture="aarch64", accelerator="hvf", numerical_cases=len(numerical),
                    bit_identical=True, timings=timings, image_generation_verified=False)
    (destination / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print(json.dumps(evidence, indent=2), flush=True)
    print(destination, flush=True)


if __name__ == "__main__":
    main()

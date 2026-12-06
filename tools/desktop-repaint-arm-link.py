#!/usr/bin/env python3
"""Preserve and link bounded before/after installed ARM kernels for private desktop QA."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "builds/validation/desktop-repaint-dec06"
LINKER = Path("/opt/homebrew/opt/lld/bin/ld.lld")
# Matches the installed-kernel-qemu.elf recipe in tools/browser-build.mk,
# including the image dependency supplied by tools/image-build.mk.
INPUTS = (
    "build/aarch64/libinstalled-kernel.a",
    "build/aarch64/qwen-math.o",
    "build/aarch64/bonsai-math.o",
    "build/voice-kokoro/aarch64/private-native.o",
    "build/native-image/aarch64/private-native.o",
    "build/servo-platform-probe/browser-private-aarch64.o",
)
SCRIPT = "linker/aarch64-qemu.ld"
CONTRACT = ("Makefile", "tools/browser-build.mk", "tools/image-build.mk")


# ------------------------=
# FUNC: identity
# DESC: Records exact immutable input bytes and rejects a file replaced or rewritten during hashing.
# ------------------=
def identity(path):
    before = path.stat()
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        while block := stream.read(4 * 1024 * 1024):
            digest.update(block)
    after = path.stat()
    assert (before.st_ino, before.st_size, before.st_mtime_ns) == (after.st_ino, after.st_size, after.st_mtime_ns)
    return {"bytes": before.st_size, "mtime_ns": before.st_mtime_ns, "sha256": digest.hexdigest()}


# ------------------------=
# FUNC: preserve
# DESC: APFS-clones every exact link input before any later compile can replace it; keeps canonical build products untouched.
# ------------------=
def preserve(destination):
    assert not destination.exists()
    destination.mkdir(parents=True)
    entries = {}
    for name in (*INPUTS, SCRIPT, *CONTRACT):
        source = ROOT / name
        assert source.is_file() and not source.is_symlink()
        original = identity(source)
        target = destination / name
        target.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["/bin/cp", "-c", str(source), str(target)], check=True)
        copied = identity(target)
        assert original["bytes"] == copied["bytes"] and original["sha256"] == copied["sha256"]
        assert identity(source) == original
        entries[name] = original
    return entries


# ------------------------=
# FUNC: link
# DESC: Links only the preserved installed archive and existing native objects at QEMU's RAM address; never stages models, loader media or an ISO.
# ------------------=
def link(destination):
    output = destination / "installed-kernel-qemu.elf"
    partial = destination / "installed-kernel-qemu.elf.partial"
    assert not output.exists() and not partial.exists()
    command = [str(LINKER), "-nostdlib", "-static", "--strip-debug",
               "--undefined=infinity_browser_private_infinity_browser_run", "-T", str(destination / SCRIPT),
               "-o", str(partial), *(str(destination / name) for name in INPUTS)]
    (destination / "link-command.json").write_text(json.dumps(command, indent=2) + "\n")
    subprocess.run(command, cwd=ROOT, check=True)
    with partial.open("rb") as stream:
        header = stream.read(64)
    assert header[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", header, 18)[0] == 183
    assert struct.unpack_from("<Q", header, 24)[0] >= 0x40000000
    os.replace(partial, output)
    return output


# ------------------------=
# FUNC: main
# DESC: Captures the pre-fix archive without compiling, or rebuilds only the current installed kernel before recording a separate comparison link.
# ------------------=
def main():
    assert os.environ.get("INFINITY_BUILD_KIT_ACTIVE") == "1", "Use ./build-kit run python3 tools/desktop-repaint-arm-link.py MODE"
    assert platform.system() == "Darwin" and platform.machine() == "arm64"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("baseline", "current"))
    parser.add_argument("--label", help="New current-input evidence directory; preserved captures are never overwritten")
    args = parser.parse_args()
    label = args.label or args.mode + "-inputs"
    assert args.label is None or args.mode == "current"
    assert label and len(label) <= 24 and all(c.isalnum() or c in "-_" for c in label)
    destination = WORK / label
    assert not destination.exists(), "Preserved inputs must not be overwritten"
    if args.mode == "current":
        assert (WORK / "baseline-inputs/receipt.json").is_file(), "Preserve baseline before rebuilding"
        # Named dependency target stops before any ESP/model/ISO staging.
        subprocess.run(["make", "build/aarch64/installed-kernel-qemu.elf"], cwd=ROOT, check=True)
    entries = preserve(destination)
    output = link(destination)
    receipt = {"mode": args.mode, "inputs": entries, "kernel": str(output),
               "kernel_identity": identity(output), "canonical_release_media": False,
               "models_staged": False, "source_head_at_capture": subprocess.check_output(
                   ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
               "archive_source_commit_proven": False,
               "scope": "Installed archive re-linked for private QEMU UI observation; existing native objects preserved exactly"}
    if args.mode == "current":
        baseline = json.loads((WORK / "baseline-inputs/receipt.json").read_text())
        changed = [name for name in INPUTS if entries[name]["sha256"] != baseline["inputs"][name]["sha256"]]
        receipt["changed_link_inputs"] = changed
        receipt["changed_native_inference_inputs"] = [name for name in changed if name != INPUTS[0]]
        receipt["comparison_limit"] = "Any changed inference inputs are recorded; desktop idle/pointer measurements do not exercise model inference"
        assert entries["build/voice-kokoro/aarch64/private-native.o"]["sha256"] == baseline["inputs"]["build/voice-kokoro/aarch64/private-native.o"]["sha256"], "Frozen audio object changed"
    (destination / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps({"kernel": str(output), "receipt": str(destination / "receipt.json")}), flush=True)


if __name__ == "__main__":
    main()

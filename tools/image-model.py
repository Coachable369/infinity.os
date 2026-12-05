#!/usr/bin/env python3
"""Pinned SDXL-Lightning 4-step model acquisition and FAT-safe packaging."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
REVISION = "c9a24f48e1c025556787b0c58dd67a091ece2e44"
SOURCE_NAME = "sdxl_lightning_4step.safetensors"
SOURCE_BYTES = 6_938_040_682
SOURCE_SHA256 = "e0d996ee0013e79d9d3561f50fcafb9a17e3ff07b780358e3b66d67932c4d490"
MODEL = ROOT / "model-cache/sdxl-lightning-4step-unet-q4_0.gguf"
HEADER_BYTES = 4096
SHARD_BYTES = 512 * 1024 * 1024
WORK_BYTES = 8 * 1024 * 1024 * 1024
MAGIC = b"ISDXL4\0\0"
ENGINE_NOTICES = ("stable-diffusion.cpp-LICENSE.txt", "ggml-LICENSE.txt", "THIRD-PARTY-NOTICES.txt")
POLICY = "unet-rank2-q4_0-clip-original-vae-fp16-fix-v2"
VAE_REVISION = "207b116dae70ace3637169f1ddd2434b91b3a8cd"
VAE_SHA256 = "235745af8d86bf4a4c1b5b4f529868b37019a10f7c0b2e79ad0abca3a22bc6e1"
VAE_BYTES = 334_641_162
VAE = ROOT / "model-cache/sdxl.vae.fp16-fix.safetensors"
VAE_NOTICES = ("SDXL-VAE-FP16-Fix-NOTICE.txt", "SDXL-VAE-FP16-Fix-MODEL-CARD.md")
SD_REVISION = "1d2af5ca3fc30dec9657a6cca8f87c20dfd83f1c"
GGML_REVISION = "57869ad3b7b1f49ae18e3238b0d69a9467a8f068"


# ------------------------=
# FUNC: digest
# DESC: Hashes an artifact incrementally without retaining large model contents.
# ------------------=
def digest(path):
    value = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


# ------------------------=
# FUNC: fetch
# DESC: Publishes only the exact pinned official checkpoint after complete integrity verification.
# ------------------=
def fetch():
    target = ROOT / "model-cache" / SOURCE_NAME
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.exists():
        if target.stat().st_size != SOURCE_BYTES or digest(target) != SOURCE_SHA256:
            raise RuntimeError("Existing SDXL source does not match the pinned official checkpoint")
        return target
    if shutil.disk_usage(target.parent).free < SOURCE_BYTES + 2 * 1024**3:
        raise RuntimeError("SDXL download needs 8.5 GiB of free workspace capacity")
    temporary = target.with_suffix(target.suffix + ".part")
    try:
        request = urllib.request.Request(
            f"https://huggingface.co/ByteDance/SDXL-Lightning/resolve/{REVISION}/{SOURCE_NAME}")
        value = hashlib.sha256()
        count = 0
        with urllib.request.urlopen(request, timeout=120) as source, temporary.open("wb") as out:
            for chunk in iter(lambda: source.read(4 * 1024 * 1024), b""):
                count += len(chunk)
                if count > SOURCE_BYTES:
                    raise RuntimeError("SDXL checkpoint exceeds its pinned size")
                value.update(chunk)
                out.write(chunk)
            out.flush()
            os.fsync(out.fileno())
        if count != SOURCE_BYTES or value.hexdigest() != SOURCE_SHA256:
            raise RuntimeError("SDXL checkpoint integrity verification failed")
        temporary.replace(target)
    finally:
        temporary.unlink(missing_ok=True)
    return target


# ------------------------=
# FUNC: fetch_vae
# DESC: Pins the local SDXL decoder correction and verifies it before publishing any bytes to model conversion.
# ------------------=
def fetch_vae():
    if VAE.exists():
        if VAE.stat().st_size != VAE_BYTES or digest(VAE) != VAE_SHA256:
            raise RuntimeError("Existing SDXL VAE does not match the pinned decoder correction")
        return VAE
    VAE.parent.mkdir(parents=True, exist_ok=True)
    temporary = VAE.with_suffix(".partial")
    try:
        url = f"https://huggingface.co/madebyollin/sdxl-vae-fp16-fix/resolve/{VAE_REVISION}/sdxl.vae.safetensors"
        with urllib.request.urlopen(url, timeout=120) as source, temporary.open("wb") as output:
            count = 0
            for chunk in iter(lambda: source.read(1024 * 1024), b""):
                count += len(chunk)
                if count > VAE_BYTES:
                    raise RuntimeError("SDXL VAE exceeds its pinned extent")
                output.write(chunk)
            output.flush()
            os.fsync(output.fileno())
        if temporary.stat().st_size != VAE_BYTES or digest(temporary) != VAE_SHA256:
            raise RuntimeError("SDXL VAE integrity verification failed")
        temporary.replace(VAE)
    finally:
        temporary.unlink(missing_ok=True)
    return VAE


# ------------------------=
# FUNC: header
# DESC: Creates the bounded image-only boot descriptor; text and speech payload formats are unchanged.
# ------------------=
def header(length, sha256):
    if not 1024 * 1024 <= length <= 8 * 1024**3:
        raise ValueError("SDXL model length is outside supported bounds")
    result = bytearray(HEADER_BYTES)
    struct.pack_into("<8sIIQQ32sIIII", result, 0, MAGIC, 1, HEADER_BYTES,
                     length, WORK_BYTES, bytes.fromhex(sha256), 1024, 1024, 4, 0)
    return result


# ------------------------=
# FUNC: inspect_model
# DESC: Validates actual GGUF tensor descriptors and rejects quantized text encoders or a missing full SDXL component.
# ------------------=
def inspect_model(path):
    with Path(path).open("rb") as stream:
        # ------------------------=
        # FUNC: read
        # DESC: Rejects truncated model metadata instead of accepting partially decoded fields.
        # ------------------=
        def read(size):
            data = stream.read(size)
            if len(data) != size:
                raise ValueError("Truncated SDXL GGUF metadata")
            return data
        # ------------------------=
        # FUNC: number
        # DESC: Decodes one explicit little-endian GGUF field.
        # ------------------=
        def number(code):
            return struct.unpack("<" + code, read(struct.calcsize("<" + code)))[0]
        # ------------------------=
        # FUNC: string
        # DESC: Reads bounded UTF-8 GGUF metadata without admitting arbitrary allocation sizes.
        # ------------------=
        def string():
            size = number("Q")
            if size > 16 * 1024 * 1024:
                raise ValueError("Oversized GGUF string")
            return read(size).decode("utf-8")
        # ------------------------=
        # FUNC: value
        # DESC: Traverses bounded typed GGUF metadata while retaining scalar alignment values.
        # ------------------=
        def value(kind, depth=0):
            codes = {0:"B", 1:"b", 2:"H", 3:"h", 4:"I", 5:"i", 6:"f", 7:"B", 10:"Q", 11:"q", 12:"d"}
            if kind in codes:
                return number(codes[kind])
            if kind == 8:
                return string()
            if kind != 9 or depth > 4:
                raise ValueError("Unsupported GGUF metadata")
            element, count = number("I"), number("Q")
            if count > 1_000_000:
                raise ValueError("Oversized GGUF array")
            for _ in range(count):
                value(element, depth + 1)
            return None
        if read(4) != b"GGUF" or number("I") not in (2, 3):
            raise ValueError("Unsupported GGUF format")
        tensors, metadata = number("Q"), number("Q")
        if not 1000 <= tensors <= 10000 or metadata > 10000:
            raise ValueError("Unexpected SDXL tensor or metadata count")
        alignment = 32
        for _ in range(metadata):
            key = string()
            item = value(number("I"))
            if key == "general.alignment":
                alignment = item
        if not isinstance(alignment, int) or alignment < 1 or alignment > 4096 or alignment & (alignment - 1):
            raise ValueError("Invalid GGUF data alignment")
        names, spans = set(), []
        counts = {"unet_q4_0": 0, "clip_original": 0, "vae_original": 0}
        for _ in range(tensors):
            name, rank = string(), number("I")
            if name in names or not 1 <= rank <= 4:
                raise ValueError("Duplicate or invalid SDXL tensor")
            names.add(name)
            dims = [number("Q") for _ in range(rank)]
            elements = 1
            for dim in dims:
                if not 1 <= dim <= 2**24:
                    raise ValueError("Invalid SDXL tensor shape")
                elements *= dim
            kind, offset = number("I"), number("Q")
            unet = name.startswith("model.diffusion_model.")
            if kind == 2:
                if not unet or rank != 2 or dims[0] % 32:
                    raise ValueError("SDXL quantization escaped the UNet matrix policy")
                length = elements // 32 * 18
                counts["unet_q4_0"] += 1
            elif kind in (0, 1):
                length = elements * (4 if kind == 0 else 2)
            else:
                raise ValueError("Unsupported SDXL tensor precision")
            if name.startswith("cond_stage_model."):
                counts["clip_original"] += 1
            if name.startswith("first_stage_model."):
                counts["vae_original"] += 1
            if offset % alignment or length > 8 * 1024**3:
                raise ValueError("Invalid SDXL tensor extent")
            spans.append((offset, offset + length))
        data_start = (stream.tell() + alignment - 1) & ~(alignment - 1)
        end = 0
        for start, stop in sorted(spans):
            if start < end or stop + data_start > Path(path).stat().st_size:
                raise ValueError("Overlapping or truncated SDXL tensor data")
            end = stop
        if counts["unet_q4_0"] < 100 or counts["clip_original"] < 100 or counts["vae_original"] < 100:
            raise ValueError("Incomplete SDXL UNet, text encoders or VAE")
        return {"tensors": tensors, **counts}


# ------------------------=
# FUNC: model_receipt
# DESC: Requires a verified conversion receipt rather than inferring model identity from a filename.
# ------------------=
def model_receipt(model):
    receipt = json.loads(Path(str(model) + ".json").read_text())
    if (receipt.get("source_sha256") != SOURCE_SHA256 or receipt.get("source_revision") != REVISION
            or receipt.get("vae_revision") != VAE_REVISION or receipt.get("vae_sha256") != VAE_SHA256
            or receipt.get("policy") != POLICY or receipt.get("sd_revision") != SD_REVISION
            or receipt.get("ggml_revision") != GGML_REVISION or receipt.get("sha256") != digest(model)):
        raise RuntimeError("SDXL conversion receipt does not match the packaged model")
    if receipt.get("tensor_contract") != inspect_model(model):
        raise RuntimeError("SDXL tensor policy does not match its conversion receipt")
    return receipt


# ------------------------=
# FUNC: ensure
# DESC: Produces the native SDXL model from the pinned checkpoint with verified tensor policy and atomic publication.
# ------------------=
def ensure(reconvert=False):
    if MODEL.exists() and not reconvert:
        model_receipt(MODEL)
        return MODEL
    source = fetch()
    vae = fetch_vae()
    subprocess.run(["python3", str(ROOT / "tools/native-image/build.py"), "--host-converter"], check=True, cwd=ROOT)
    converter = ROOT / "build/native-image/host/sd-image-convert"
    temporary = MODEL.with_suffix(".partial.gguf")
    receipt_path = Path(str(MODEL) + ".json")
    try:
        subprocess.run([str(converter), str(source), str(temporary), str(vae)], check=True, cwd=ROOT)
        receipt = {"source_revision": REVISION, "source_sha256": SOURCE_SHA256,
                   "vae_revision": VAE_REVISION, "vae_sha256": VAE_SHA256,
                   "sd_revision": SD_REVISION, "ggml_revision": GGML_REVISION,
                   "policy": POLICY, "sha256": digest(temporary),
                   "converter_sha256": digest(converter), "tensor_contract": inspect_model(temporary)}
        temporary.replace(MODEL)
        receipt_path.write_text(json.dumps(receipt, indent=2) + "\n")
    finally:
        temporary.unlink(missing_ok=True)
    return MODEL


# ------------------------=
# FUNC: package
# DESC: Splits the verified GGUF and descriptor into immutable installer payload shards with source attribution.
# ------------------=
def package(model, destination):
    model, destination = Path(model), Path(destination)
    receipt = model_receipt(model)
    with model.open("rb") as stream:
        if stream.read(4) != b"GGUF":
            raise RuntimeError("SDXL native payload must be a GGUF model")
    length = model.stat().st_size
    checksum = digest(model)
    descriptor = header(length, checksum)
    destination.mkdir(parents=True, exist_ok=True)
    if any(destination.glob("P5-*.BIN")):
        raise RuntimeError("SDXL packaging requires a clean image-model staging slot")
    with model.open("rb") as source:
        remaining, part = length + HEADER_BYTES, 0
        while remaining:
            count = min(remaining, SHARD_BYTES)
            with (destination / f"P5-{part:03}.BIN").open("wb") as out:
                if part == 0:
                    out.write(descriptor)
                    count -= len(descriptor)
                while count:
                    chunk = source.read(min(count, 1024 * 1024))
                    if not chunk:
                        raise RuntimeError("SDXL model changed during packaging")
                    out.write(chunk)
                    count -= len(chunk)
            remaining -= min(remaining, SHARD_BYTES)
            part += 1
        if source.read(1):
            raise RuntimeError("SDXL model changed during packaging")
    manifest = {"schema": 1, "model": "SDXL-Lightning 4-step", "source_revision": REVISION,
                "source_file": SOURCE_NAME, "source_sha256": SOURCE_SHA256,
                "file": model.name, "bytes": length, "sha256": checksum,
                "steps": 4, "sampler": "euler", "schedule": "trailing", "cfg": 0,
                "width": 1024, "height": 1024, "work_bytes": WORK_BYTES,
                "quantization": "UNet Q4_0; original CLIP precision; pinned FP16-safe VAE", "shards": part}
    manifest["conversion"] = receipt
    (destination / "SDXL-MANIFEST.json").write_text(json.dumps(manifest, indent=2) + "\n")
    shutil.copyfile(ROOT / "docs/licenses/SDXL-Lightning-LICENSE.txt", destination / "SDXL-LICENSE.txt")
    shutil.copyfile(ROOT / "docs/licenses/SDXL-Lightning-NOTICE.txt", destination / "SDXL-NOTICE.txt")
    for name in VAE_NOTICES:
        shutil.copyfile(ROOT / "docs/licenses" / name, destination / name)
    for name in ENGINE_NOTICES:
        shutil.copyfile(ROOT / "tools/native-image/licenses" / name, destination / ("SDXL-engine-" + name))
    return manifest


# ------------------------=
# FUNC: verify_esp
# DESC: Verifies extracted installer image-model bytes against the actual converted source and pinned model contract.
# ------------------=
def verify_esp(image, model):
    model, image = Path(model), Path(image)
    receipt = model_receipt(model)
    expected_length, expected_digest = model.stat().st_size, digest(model)
    expected_header = header(expected_length, expected_digest)
    temporary_root = ROOT / "build/tmp"
    temporary_root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="image-parity-", dir=temporary_root) as directory:
        destination = Path(directory)
        manifest_file = destination / "manifest.json"
        subprocess.run(["mcopy", "-i", str(image), "::/EFI/INFINITY/PAYLOAD/SDXL-MANIFEST.json",
                        str(manifest_file)], check=True)
        manifest = json.loads(manifest_file.read_text())
        assert manifest["source_revision"] == REVISION and manifest["source_sha256"] == SOURCE_SHA256
        assert manifest["steps"] == 4 and manifest["cfg"] == 0 and manifest["sampler"] == "euler"
        assert manifest["schedule"] == "trailing" and manifest["width"] == 1024 and manifest["height"] == 1024
        assert manifest["bytes"] == expected_length and manifest["sha256"] == expected_digest
        assert manifest["conversion"] == receipt and manifest["work_bytes"] == WORK_BYTES
        parts = (expected_length + HEADER_BYTES + SHARD_BYTES - 1) // SHARD_BYTES
        assert manifest["shards"] == parts
        value, count = hashlib.sha256(), 0
        for part in range(parts):
            target = destination / "shard.bin"
            subprocess.run(["mcopy", "-i", str(image), f"::/EFI/INFINITY/PAYLOAD/P5-{part:03}.BIN",
                            str(target)], check=True)
            assert target.stat().st_size == min(SHARD_BYTES, expected_length + HEADER_BYTES - part * SHARD_BYTES)
            with target.open("rb") as stream:
                if part == 0:
                    assert stream.read(HEADER_BYTES) == expected_header
                for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                    count += len(chunk)
                    value.update(chunk)
            target.unlink()
        assert count == expected_length and value.hexdigest() == expected_digest
        extra = subprocess.run(["mtype", "-i", str(image), f"::/EFI/INFINITY/PAYLOAD/P5-{parts:03}.BIN"],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        assert extra.returncode != 0
        notices = [("SDXL-LICENSE.txt", ROOT / "docs/licenses/SDXL-Lightning-LICENSE.txt"),
                   ("SDXL-NOTICE.txt", ROOT / "docs/licenses/SDXL-Lightning-NOTICE.txt")]
        notices.extend((name, ROOT / "docs/licenses" / name) for name in VAE_NOTICES)
        notices.extend(("SDXL-engine-" + name, ROOT / "tools/native-image/licenses" / name) for name in ENGINE_NOTICES)
        for name, original in notices:
            target = destination / name
            subprocess.run(["mcopy", "-i", str(image), f"::/EFI/INFINITY/PAYLOAD/{name}", str(target)], check=True)
            assert target.read_bytes() == original.read_bytes()
    return {"model_bytes": count, "model_sha256": value.hexdigest(), "shards": parts, "parity": True}


# ------------------------=
# FUNC: main
# DESC: Exposes explicit model acquisition and installer packaging through the repository build kit.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["fetch", "ensure", "reconvert", "package", "verify-esp"])
    parser.add_argument("destination", nargs="?", type=Path)
    parser.add_argument("--model", type=Path, default=MODEL)
    args = parser.parse_args()
    if args.action == "fetch":
        print(fetch())
    elif args.action in ("ensure", "reconvert"):
        print(ensure(reconvert=args.action == "reconvert"))
    else:
        if args.destination is None:
            parser.error("package needs a staging destination")
        result = package(args.model, args.destination) if args.action == "package" else verify_esp(args.destination, args.model)
        print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()

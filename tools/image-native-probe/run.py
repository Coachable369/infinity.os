"""Real ARM native-image engine acceptance, separate from installed UI/ownership proof."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import runpy
import struct
import subprocess
import time

ROOT=Path(__file__).resolve().parents[2]
MODEL=ROOT/"model-cache/sdxl-lightning-4step-unet-q4_0.gguf"
MARKER=0x494d4750524f4231

# ------------------------=
# FUNC: receipts
# DESC: Parses complete bounded binary guest records while allowing a running worker's partial trailing record.
# ------------------=
def receipts(data,complete=False):
    offset=0
    result=[]
    while offset+24<=len(data):
        marker,kind,length=struct.unpack_from("<3Q",data,offset)
        if marker!=MARKER or length>1024*1024*3:
            raise RuntimeError("Invalid native image receipt framing")
        if offset+24+length>len(data):break
        result.append((kind,data[offset+24:offset+24+length]))
        offset+=24+length
    if complete and offset!=len(data):raise RuntimeError("Truncated native image receipt")
    return result

# ------------------------=
# FUNC: report
# DESC: Preserves typed failures, measured stage timing and generated pixel data independently of any engine log wording.
# ------------------=
def report(data,destination,complete=False,phase_test=False,decoder_test=False,size=1024):
    records=receipts(data,complete)
    phases=[]
    failures=[]
    exceptions=[]
    diagnostics=[]
    phase_comparison=None
    for kind,payload in records:
        if kind in (1,2):
            values=struct.unpack("<8Q",payload)
            phases.append(dict(zip(("id","stage","step","error","peak_bytes","width","height","elapsed_ns"),values)))
        elif kind==9:
            failures.append(struct.unpack("<Q",payload)[0])
        elif kind==8:
            exceptions.append(dict(zip(("pc","syndrome","address"),struct.unpack("<3Q",payload))))
        elif kind==6:
            diagnostics.append(dict(zip(("id","pc","file_hash","line","reason"),struct.unpack("<5Q",payload))))
        elif kind==11:
            phase_comparison=dict(zip(("width","height","bytes","reference_ns","elapsed_ns","peak_bytes","mismatches","wrapper_calls"),struct.unpack("<8Q",payload)))
        elif kind==3:
            dimension=256 if phase_test else 1024 if decoder_test else size
            if len(payload)!=dimension*dimension*3 or max(payload)==min(payload):
                raise RuntimeError("Native image output is absent or uniform")
            name="vae-reset-fixture.ppm" if phase_test else "vae-decoder-fixture.ppm" if decoder_test else "image.ppm"
            (destination/name).write_bytes(f"P6\n{dimension} {dimension}\n255\n".encode()+payload)
    evidence=dict(architecture="aarch64",accelerator="hvf",native_image_verified=False,installed_acceptance=False,phases=phases)
    evidence.update(failures=failures,exceptions=exceptions,diagnostics=diagnostics)
    if phase_test or decoder_test:
        evidence.update(native_phase_verified=False,native_decoder_verified=False,text_generated=False,phase_comparison=phase_comparison)
    evidence["native_float_abi_verified"]=(5,struct.pack("<Q",12)) in records
    if complete and not failures:
        if not records or records[-1]!=(4,struct.pack("<Q",1)) or not any(k==3 for k,_ in records) or not evidence["native_float_abi_verified"]:
            raise RuntimeError("Native image probe ended without a completion receipt")
        if phase_test:
            if not phase_comparison or (phase_comparison["width"],phase_comparison["height"],phase_comparison["bytes"],phase_comparison["mismatches"],phase_comparison["wrapper_calls"])!=(256,256,196608,0,1):
                raise RuntimeError("Native VAE phase comparison is incomplete")
            evidence["native_phase_verified"]=True
        elif decoder_test:
            if not phase_comparison or (phase_comparison["width"],phase_comparison["height"],phase_comparison["bytes"],phase_comparison["reference_ns"],phase_comparison["wrapper_calls"])!=(1024,1024,3145728,0,1):
                raise RuntimeError("Native full-frame VAE decode is incomplete")
            evidence["native_decoder_verified"]=True
        else:
            evidence["native_image_verified"]=True
    (destination/"evidence.json").write_text(json.dumps(evidence,indent=2)+"\n")
    if failures:raise RuntimeError("Native image assertions failed: "+str(failures))
    return evidence

# ------------------------=
# FUNC: main
# DESC: Builds and boots a disposable hardware-accelerated ARM probe using the exact production native image object and model.
# ------------------=
def main():
    parser=argparse.ArgumentParser();parser.add_argument("--compile-only",action="store_true")
    parser.add_argument("--native-object",type=Path,help="Preserved repository-local image object for paired native comparisons; never replaces production objects")
    parser.add_argument("--threads",type=int,choices=range(1,9),default=1)
    parser.add_argument("--size",type=int,choices=(256,512,1024),default=1024,help="Diagnostic text-to-image resolution; does not change production defaults")
    parser.add_argument("--latent",type=Path,help="Repository-local finite 1024px latent for decoder-only native verification")
    fixture=parser.add_mutually_exclusive_group()
    fixture.add_argument("--phase-test",action="store_true",help="Compare real256px VAE decoding across the production phase reset using a test-owned latent")
    fixture.add_argument("--decoder-test",action="store_true",help="Decode a real 1024px latent fixture through the production reset within an 800-second budget; does not prove text-to-image generation")
    parser.add_argument("--prompt",default="A lighthouse on a rocky coast at sunset, watercolor painting",help="Exact bounded prompt supplied to the native image engine")
    args=parser.parse_args()
    if not args.prompt.strip() or len(args.prompt.encode())>1024 or "\0" in args.prompt:parser.error("--prompt must contain 1 to 1024 UTF-8 bytes without NUL")
    if args.latent:
        args.latent=args.latent.resolve()
        if not args.decoder_test or not args.latent.is_relative_to(ROOT):
            parser.error("--latent requires --decoder-test and a repository-local file")
        latent=args.latent.read_bytes()
        if len(latent)!=262144 or not all(math.isfinite(value[0]) for value in struct.iter_unpack("<f",latent)):
            parser.error("--latent requires exactly 65536 finite float32 values")
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE")!="1":raise RuntimeError("Use ./build-kit image-native-probe")
    if args.native_object:
        args.native_object=args.native_object.resolve()
        if not args.native_object.is_relative_to(ROOT) or not args.native_object.is_file():
            parser.error("--native-object requires an existing repository-local object")
    else:
        subprocess.run(["python3",str(ROOT/"tools/native-image/build.py"),"--target","aarch64"],cwd=ROOT,check=True)
    work=ROOT/"builds/.studio-work"/("image-native-phase-probe" if args.phase_test else "image-native-decoder-probe" if args.decoder_test else "image-native-probe");work.mkdir(parents=True,exist_ok=True)
    source="phase-probe.c" if args.phase_test or args.decoder_test else "probe.c"
    definitions=["-DIMAGE_DECODER_ONLY=1"] if args.decoder_test else [f"-DIMAGE_PROBE_SIZE={args.size}"]
    if not args.phase_test and not args.decoder_test:definitions.append("-DIMAGE_PROBE_PROMPT="+json.dumps(args.prompt,ensure_ascii=False))
    definitions.append(f"-DIMAGE_PROBE_THREADS={args.threads}")
    if args.latent:definitions.append("-DIMAGE_LATENT_FILE=1")
    compiler="/opt/homebrew/opt/llvm/bin/clang"
    subprocess.run([compiler,"--target=aarch64-none-elf","-ffreestanding","-fno-builtin","-fno-stack-protector",
                    "-O2","-DMODEL_BYTES="+str(MODEL.stat().st_size),*definitions,"-c",str(ROOT/"tools/image-native-probe"/source),
                    "-o",str(work/"probe.o")],cwd=ROOT,check=True)
    builtins=sorted((ROOT/"build/cargo/aarch64-unknown-none-softfloat/release/deps").glob("libcompiler_builtins-*.rlib"),
                    key=lambda path:path.stat().st_mtime,reverse=True)
    if not builtins:raise RuntimeError("Missing production ARM compiler builtins")
    shutil.copyfile(args.native_object or ROOT/"build/native-image/aarch64/private-native.o",work/"private-native.o")
    shutil.copyfile(builtins[0],work/"compiler-builtins.a")
    wrapping=["--wrap=infinity_image_private_image_generate_latent"] if args.phase_test or args.decoder_test else []
    subprocess.run(["/opt/homebrew/opt/lld/bin/ld.lld","-nostdlib","--gc-sections",*wrapping,"-T",str(ROOT/"tools/image-native-probe/link.ld"),
                    str(work/"probe.o"),str(work/"private-native.o"),str(work/"compiler-builtins.a"),
                    "-o",str(work/"probe.elf")],cwd=ROOT,check=True)
    if args.compile_only:return
    destination=ROOT/"builds/validation/image-generation"/(("native-phase-arm-" if args.phase_test else "native-decoder-arm-" if args.decoder_test else "native-arm-")+str(time.time_ns()));destination.mkdir(parents=True)
    model_tools=runpy.run_path(str(ROOT/"tools/image-model.py"))
    receipt=model_tools["model_receipt"](MODEL)
    inputs={"compute_threads":args.threads,"model_sha256":receipt["sha256"],"source_sha256":receipt["source_sha256"],"model_bytes":MODEL.stat().st_size,"phase_test":args.phase_test,"decoder_test":args.decoder_test,"prompt":args.prompt if not (args.phase_test or args.decoder_test) else None}
    inputs["native_object_source"]=str(args.native_object or ROOT/"build/native-image/aarch64/private-native.o")
    if args.latent:inputs["latent_sha256"]=hashlib.sha256(latent).hexdigest()
    for name in ("probe.elf","private-native.o","compiler-builtins.a"):
        inputs[name]=hashlib.sha256((work/name).read_bytes()).hexdigest()
    (destination/"inputs.json").write_text(json.dumps(inputs,indent=2)+"\n")
    serial=destination/"receipt.bin"
    command=["qemu-system-aarch64","-machine","virt","-cpu","host","-accel","hvf","-m","16G",
             "-smp",str(args.threads),"-nographic","-monitor","none","-serial","file:"+str(serial),"-kernel",str(work/"probe.elf")]
    if args.latent:
        fixture_path=work/"latent.bin";fixture_path.write_bytes(latent)
        command.extend(["-device",f"loader,file={fixture_path},addr=0x50000000,force-raw=on"])
    # QEMU's generic loader uses bounded file reads. Split only the physical
    # input, retaining the identical contiguous guest-visible model bytes.
    copied=hashlib.sha256();offset=0;part=0
    with MODEL.open("rb") as source:
        while offset<MODEL.stat().st_size:
            target=work/f"model-{part}.bin";remaining=min(512*1024*1024,MODEL.stat().st_size-offset)
            with target.open("wb") as output:
                while remaining:
                    chunk=source.read(min(1024*1024,remaining))
                    if not chunk:raise RuntimeError("Model changed while preparing native probe")
                    copied.update(chunk);output.write(chunk);remaining-=len(chunk)
            command.extend(["-device",f"loader,file={target},addr={0x80000000+offset:#x},force-raw=on"])
            offset+=target.stat().st_size;part+=1
    if copied.hexdigest()!=receipt["sha256"]:raise RuntimeError("Probe model differs from verified conversion")
    with (destination/"qemu.log").open("wb") as log:
        process=subprocess.Popen(command,cwd=ROOT,stdout=log,stderr=log)
        deadline=time.monotonic()+(420 if args.phase_test else 900 if args.decoder_test else 1920);last=[]
        try:
            while process.poll() is None:
                if time.monotonic()>deadline:raise RuntimeError("Native image probe exceeded its bounded execution time")
                data=serial.read_bytes() if serial.exists() else b""
                evidence=report(data,destination,phase_test=args.phase_test,decoder_test=args.decoder_test,size=args.size)
                if evidence["phases"]!=last:
                    last=evidence["phases"];print(json.dumps(last[-1:] or []),flush=True)
                time.sleep(1)
            if process.returncode:raise RuntimeError("QEMU native image probe failed; see "+str(destination))
            print(json.dumps(report(serial.read_bytes(),destination,True,args.phase_test,args.decoder_test,size=args.size)),flush=True)
        finally:
            if process.poll() is None:process.terminate();process.wait(timeout=15)
    print(destination,flush=True)

if __name__=="__main__":main()

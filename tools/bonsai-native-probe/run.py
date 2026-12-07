#!/usr/bin/env python3
"""Run production Bonsai on native ARM with actual worker and soft-float target code."""
from pathlib import Path
import argparse, hashlib, io, json, os, shutil, struct, subprocess, tarfile, time
ROOT=Path(__file__).resolve().parents[2]
WORK=ROOT/'builds/.studio-work/bonsai-native-probe'
MODEL=ROOT/'model-cache/Ternary-Bonsai-2-27B-PQ2_0.gguf'
LLVM=Path('/opt/homebrew/opt/llvm/bin')
# ------------------------=
# FUNC: records
# DESC: Parses bounded binary evidence and rejects malformed or failed native runs.
# ------------------=
def records(raw):
    result=[];at=0
    while at+24<=len(raw):
        magic,kind,count=struct.unpack_from('<3Q',raw,at)
        if magic!=0x424f4e5341493031 or count>32:raise RuntimeError('Invalid native receipt')
        end=at+24+count*8
        if end>len(raw):break
        values=list(struct.unpack_from('<'+str(count)+'Q',raw,at+24));result.append(dict(kind=kind,values=values));at=end
    return result
# ------------------------=
# FUNC: main
# DESC: Builds only through build-kit, boots a private native guest, and records per-token timings without touching installed disks.
# ------------------=
def main():
    if os.environ.get('INFINITY_BUILD_KIT_ACTIVE')!='1':raise RuntimeError('Use ./build-kit bonsai-native-probe')
    WORK.mkdir(parents=True,exist_ok=True)
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-ref',help='Compare a committed Bonsai source using the identical native probe and memory helpers')
    parser.add_argument('--prefill',action='store_true',help='Compare thirty prompt tokens through sequential and atomic three-token paths')
    args=parser.parse_args()
    if args.prefill and args.source_ref:raise RuntimeError('Prefill comparison uses both paths in the current engine')
    source=ROOT/'tools/bonsai-native-probe'; math_object=ROOT/'build/aarch64/bonsai-math.o'
    revision=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
    qwen_source=ROOT/'kernel/runtime/ai/qwen'
    if args.source_ref:
        revision=subprocess.check_output(['git','rev-parse','--verify',args.source_ref+'^{commit}'],cwd=ROOT,text=True).strip()
        source=WORK/('baseline-'+revision); source.mkdir(exist_ok=True)
        archive=subprocess.check_output(['git','archive',revision,'kernel/runtime/ai/qwen','kernel/runtime/ai/image_worker_admission.rs'],cwd=ROOT)
        with tarfile.open(fileobj=io.BytesIO(archive)) as bundle:
            for member in bundle:
                if member.isdir():continue
                assert member.isfile() and member.name.startswith('kernel/runtime/ai/') and '..' not in Path(member.name).parts
                target=source/Path(member.name).relative_to('kernel/runtime/ai')
                target.parent.mkdir(parents=True,exist_ok=True); target.write_bytes(bundle.extractfile(member).read())
        qwen_source=source/'qwen'
        engine=qwen_source/'bonsai.rs'; text=engine.read_text()
        # Diagnostics-only exposure; the baseline inference and math remain byte-for-byte committed source.
        text=text.replace('#[cfg(not(target_os = "none"))]\n    pub fn acceptance_phase',
                          '#[cfg(any(not(target_os = "none"), bonsai_native_probe))]\n    pub fn acceptance_phase')
        engine.write_text(text)
        for name in ['Cargo.toml','Cargo.lock']:shutil.copyfile(ROOT/'tools/bonsai-native-probe'/name,source/name)
        text=(ROOT/'tools/bonsai-native-probe/probe.rs').read_text().replace('../../kernel/runtime/ai/qwen/mod.rs','qwen/mod.rs').replace('../../kernel/core/memory.rs','memory.rs')
        (source/'probe.rs').write_text(text)
        shutil.copyfile(ROOT/'kernel/core/memory.rs',source/'memory.rs')
        math_object=source/'bonsai-math.o'
        subprocess.run([str(LLVM/'clang'),'--target=aarch64-none-elf','-mstrict-align','-ffreestanding','-fno-builtin',
            '-fno-stack-protector','-ffp-contract=off','-O3','-c',str(qwen_source/'bonsai_math.c'),'-o',str(math_object)],check=True)
    env=os.environ.copy();env.update(RUSTC_BOOTSTRAP='1',CARGO_TARGET_DIR=str(WORK/'cargo'),RUSTFLAGS='--cfg bonsai_native_probe'+(' --cfg bonsai_prefill_probe' if args.prefill else ''))
    subprocess.run(['cargo','build','--release','-Z','build-std=core','--target','aarch64-unknown-none-softfloat','--manifest-path',str(source/'Cargo.toml')],cwd=ROOT,env=env,check=True)
    subprocess.run(['make','build/aarch64/qwen-math.o','build/aarch64/bonsai-math.o'],cwd=ROOT,check=True)
    subprocess.run([str(LLVM/'clang'),'--target=aarch64-none-elf','-mstrict-align','-ffreestanding','-fno-builtin','-fno-stack-protector','-O2','-c',str(ROOT/'tools/bonsai-native-probe/boot.c'),'-o',str(WORK/'boot.o')],check=True)
    subprocess.run(['/opt/homebrew/opt/lld/bin/ld.lld','-nostdlib','--gc-sections','-T',str(ROOT/'tools/image-native-probe/link.ld'),str(WORK/'boot.o'),str(WORK/'cargo/aarch64-unknown-none-softfloat/release/libbonsai_native_probe.a'),str(ROOT/'build/aarch64/qwen-math.o'),str(math_object),'-o',str(WORK/'probe.elf')],check=True)
    stat=MODEL.stat();assert stat.st_size==7_206_168_928
    stamp=dict(size=stat.st_size,mtime_ns=stat.st_mtime_ns,inode=stat.st_ino)
    cache=WORK/'model.json';reuse=cache.exists() and json.loads(cache.read_text())==stamp
    chunks=[];offset=0
    with MODEL.open('rb') as model_stream:
        while offset<stat.st_size:
            count=min(512*1024**2,stat.st_size-offset);part=WORK/f'model-{len(chunks)}.bin'
            if not (reuse and part.exists() and part.stat().st_size==count):
                model_stream.seek(offset)
                with part.open('wb') as target:
                    left=count
                    while left:
                        data=model_stream.read(min(left,1024**2));assert data;target.write(data);left-=len(data)
            chunks.extend(['-device',f'loader,file={part},addr={0x80000000+offset:#x},force-raw=on']);offset+=count
    cache.write_text(json.dumps(stamp))
    destination=ROOT/'builds/validation/bonsai'/('native-arm-'+str(time.time_ns()));destination.mkdir(parents=True)
    serial=destination/'receipt.bin';command=['qemu-system-aarch64','-machine','virt','-cpu','host','-accel','hvf','-m','16G','-smp','7','-nographic','-monitor','none','-serial','file:'+str(serial),'-kernel',str(WORK/'probe.elf'),*chunks]
    (destination/'inputs.json').write_text(json.dumps(dict(model=str(MODEL),model_stat=stamp,workers=6,target='aarch64-unknown-none-softfloat',git_revision=revision, baseline=bool(args.source_ref), strict_alignment=True, source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [qwen_source/'bonsai.rs',qwen_source/'bonsai_weights.rs',qwen_source/'gguf.rs',qwen_source/'bonsai_math.c',qwen_source/'bonsai_math.rs',qwen_source/'bonsai_simd.rs',qwen_source/'workers.rs',source/'probe.rs',Path(__file__).resolve().parent/'boot.c',ROOT/'kernel/core/memory.rs']}),indent=2))
    with (destination/'qemu.log').open('wb') as log:
        process=subprocess.Popen(command,stdout=log,stderr=log);deadline=time.monotonic()+300;last=0
        try:
            while process.poll() is None:
                evidence=records(serial.read_bytes()) if serial.exists() else []
                for item in evidence[last:]:
                    if item['kind'] in (0,1,5,9):print(json.dumps(item),flush=True)
                last=len(evidence)
                if time.monotonic()>deadline:raise RuntimeError('Native probe deadline exceeded')
                time.sleep(1)
            if process.returncode:raise RuntimeError('QEMU failed; see '+str(destination))
        finally:
            if process.poll() is None:process.terminate();process.wait(timeout=15)
    evidence=records(serial.read_bytes());(destination/'evidence.json').write_text(json.dumps(evidence,indent=2))
    tokens=[e['values'] for e in evidence if e['kind']==1]
    assert not any(e['kind']==9 for e in evidence),evidence
    assert evidence[-1]==dict(kind=4,values=[1]),evidence
    if args.prefill:
        runs=[e['values'] for e in evidence if e['kind']==5];assert len(runs)==4 and all(r[4:]==runs[0][4:] for r in runs)
        sequential=[r[2]/1e9 for r in runs if r[0]==0];batched=[r[2]/1e9 for r in runs if r[0]==1]
        print(json.dumps(dict(prompt_tokens=runs[0][1],sequential_seconds=sequential,batch_seconds=batched,speedup=sum(sequential)/sum(batched),exact_logits=True,installed_acceptance=False,evidence=str(destination))),flush=True)
        return
    assert len(tokens)==10,evidence
    seconds=sum(t[2] for t in tokens[2:])/1e9
    print(json.dumps(dict(decode_tokens=8,decode_seconds=seconds,tokens_per_second=8/seconds,installed_acceptance=False,evidence=str(destination))),flush=True)
if __name__=='__main__':main()

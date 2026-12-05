#!/usr/bin/env python3
"""Private image QA: appended EFI partition, unchanged container location, real installed CLI and storage."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import struct
import subprocess
import time
from unittest.mock import patch
import zlib

ROOT=Path(__file__).resolve().parents[1]
BASELINE=ROOT/"build/editor-stream-counter-dec02b"
GIB=1024**3
MAGIC=0x494d475356433031
SHARD_BYTES=512*1024**2
BONSAI_BYTES=7_206_168_928
spec=importlib.util.spec_from_file_location("image_native_guest",ROOT/"tools/native-editor-installed-test.py")
native=importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)
widget_spec=importlib.util.spec_from_file_location("image_widget_input",ROOT/"tools/ai-widget-installed-test.py")
widget=importlib.util.module_from_spec(widget_spec)
widget_spec.loader.exec_module(widget)

# ------------------------=
# FUNC: digest_range
# DESC: Hashes exact bounded disk extents without retaining model or container contents in memory.
# ------------------=
def digest_range(path,offset,length):
    value=hashlib.sha256()
    with path.open("rb") as stream:
        stream.seek(offset)
        while length:
            data=stream.read(min(length,4*1024**2));assert data
            value.update(data);length-=len(data)
    return value.hexdigest()

# ------------------------=
# FUNC: stopped
# DESC: Rejects offline access when any process has the baseline or private raw disk open.
# ------------------=
def stopped(path):
    result=subprocess.run(["lsof","-t",str(path)],capture_output=True)
    assert result.returncode==1 and not result.stdout, "Disk is open; no offline operation permitted"

# ------------------------=
# FUNC: read_gpt
# DESC: Validates both GPT copies, CRCs, exact table geometry and every partition range before admitting a private relocation.
# ------------------=
def read_gpt(path):
    size=path.stat().st_size;assert size%512==0
    with path.open("rb") as stream:
        mbr=stream.read(512);assert mbr[510:]==b"\x55\xaa" and mbr[450]==0xee
        # ------------------------=
        # FUNC: header
        # DESC: Reads one checksummed GPT header and its bounded partition array.
        # ------------------=
        def header(lba):
            stream.seek(lba*512);raw=bytearray(stream.read(512));assert raw[:8]==b"EFI PART"
            length,crc=struct.unpack_from("<II",raw,12);assert 92<=length<=512
            struct.pack_into("<I",raw,16,0);assert zlib.crc32(raw[:length])==crc;struct.pack_into("<I",raw,16,crc)
            current,other,first,last=struct.unpack_from("<4Q",raw,24);table,count,stride,checksum=struct.unpack_from("<QIII",raw,72)
            assert current==lba and other<size//512 and 34<=first<=last<size//512-1
            assert (count,stride)==(128,128) and 0<table and table+32<=size//512
            stream.seek(table*512);entries=stream.read(count*stride);assert len(entries)==16384 and zlib.crc32(entries)==checksum
            return raw,entries,(current,other,first,last,table)
        primary,entries,p=header(1);backup,other,b=header(p[1]);assert entries==other and b[1]==1 and p[1]==size//512-1
        assert p[2:4]==b[2:4] and primary[56:72]==backup[56:72] and p[4]==2 and b[4]==size//512-33
        ranges=[]
        for index in range(128):
            entry=entries[index*128:(index+1)*128]
            if entry[:16]==bytes(16):assert entry==bytes(128);continue
            first,last=struct.unpack_from("<QQ",entry,32);assert p[2]<=first<=last<=p[3]
            assert all(last<a or first>b for _,a,b in ranges);ranges.append((index,first,last))
        assert len(ranges)==2 and [r[0] for r in ranges]==[0,1]
        assert entries[:16]==bytes.fromhex("28732ac11ff8d211ba4b00a0c93ec93b")
        stream.seek(ranges[1][1]*512);assert stream.read(8)==b"INFCONT1"
    return dict(size=size,mbr=mbr,header=primary,backup=backup,entries=entries,ranges=ranges)

# ------------------------=
# FUNC: copy_efi
# DESC: Copies original EFI files except optional P3/P5 shards into private staging, preserving every other installed asset.
# ------------------=
def copy_efi(disk,start,stage):
    source=f"{disk}@@{start*512}"
    listing=subprocess.run(["mdir","-b","-s","-i",source,"::/EFI"],capture_output=True,text=True,check=True).stdout.splitlines()
    groups={};omitted=[]
    for member in listing:
        assert member.startswith("::/EFI/")
        relative=Path(member[3:]);assert not relative.is_absolute() and ".." not in relative.parts
        if member.endswith("/"):(stage/relative).mkdir(parents=True,exist_ok=True);continue
        if relative.parent.as_posix().upper()=="EFI/INFINITY/PAYLOAD" and relative.name.upper().startswith(("P3-","P5-")):
            omitted.append(relative.as_posix());continue
        destination=stage/relative.parent;destination.mkdir(parents=True,exist_ok=True)
        groups.setdefault(destination,[]).append(member)
    for destination,members in groups.items():
        for offset in range(0,len(members),64):
            subprocess.run(["mcopy","-i",source,*members[offset:offset+64],str(destination)],check=True)
    assert omitted and all(not p.is_symlink() for p in stage.rglob("*"))
    assert (stage/"EFI/INFINITY/PAYLOAD/P4-000.BIN").is_file()
    return omitted

# ------------------------=
# FUNC: mode_configuration
# DESC: Keeps the complete three-model resource envelope separate from the explicitly limited Hermes-plus-image fallback.
# ------------------=
def mode_configuration(full_model):
    return dict(name="full-model" if full_model else "image-only",full_model=full_model,
        memory_mib=32768 if full_model else 23552,esp_bytes=(16 if full_model else 8)*GIB,
        disk_bytes=(64 if full_model else 48)*GIB,
        limitation=None if full_model else "Bonsai P3 omitted; this mode does not prove combined three-model residency")

# ------------------------=
# FUNC: capacity_budget
# DESC: Reserves physical space for staging, the separate FAT image, its appended raw copy, kernel COW, verification scratch and retained evidence.
# ------------------=
def capacity_budget(work,before,kernel,efi,image_bytes,mode):
    _,first,last=before["ranges"][0]
    # Original ESP size is an upper bound for copied files, even though obsolete
    # P3/P5 shards are omitted. APFS clone sharing is not credited for new writes.
    stage_upper=(last-first+1)*512+image_bytes+4096+2*efi.stat().st_size+8*1024**2
    if mode["full_model"]:stage_upper+=BONSAI_BYTES
    parts=dict(stage_upper_bytes=stage_upper,fat_image_bytes=mode["esp_bytes"],
        appended_raw_copy_bytes=mode["esp_bytes"],kernel_cow_and_artifact_bytes=2*kernel.stat().st_size,
        parity_scratch_bytes=SHARD_BYTES,logs_and_export_bytes=GIB,safety_bytes=4*GIB)
    required=sum(parts.values());free=shutil.disk_usage(work).free
    assert free>=required, dict(insufficient_private_qa_capacity=True,free_bytes=free,required_bytes=required,parts=parts)
    return dict(free_bytes=free,required_bytes=required,parts=parts,
        sparse_disk_logical_bytes=mode["disk_bytes"],baseline_clone_shared=True)

# ------------------------=
# FUNC: copy_bonsai_payload
# DESC: Copies only the supplied current P3 shards, verifying every byte against the same pinned Bonsai identity as canonical packaging.
# ------------------=
def copy_bonsai_payload(source,destination,expected):
    source=source.absolute();assert source.resolve()==source and source.is_relative_to(ROOT) and source.is_dir()
    slot,length,checksum=expected;assert slot==3 and length==BONSAI_BYTES
    count=(length+SHARD_BYTES-1)//SHARD_BYTES
    members=sorted(source.glob("P3-*.BIN"))
    assert [p.name for p in members]==[f"P3-{part:03}.BIN" for part in range(count)]
    digest=hashlib.sha256();total=0;stamps=[]
    for part,path in enumerate(members):
        assert path.is_file() and not path.is_symlink()
        stat=path.stat();stamp=(stat.st_ino,stat.st_size,stat.st_mtime_ns)
        assert stat.st_size==min(SHARD_BYTES,length-part*SHARD_BYTES)
        with path.open("rb") as stream,(destination/path.name).open("xb") as target:
            while True:
                block=stream.read(1024**2)
                if not block:break
                target.write(block);digest.update(block);total+=len(block)
        stat=path.stat();assert (stat.st_ino,stat.st_size,stat.st_mtime_ns)==stamp
        stamps.append(dict(file=path.name,bytes=stamp[1],mtime_ns=stamp[2]))
    assert total==length and digest.hexdigest()==checksum
    for original,name in (("Bonsai-Apache-2.0.txt","BONSAI-LICENSE.txt"),
        ("Bonsai-NOTICE.txt","BONSAI-NOTICE.txt"),("Unicode-Tokenizer-LICENSE.txt","UNICODE-TOKENIZER-LICENSE.txt")):
        shutil.copyfile(ROOT/"docs/licenses"/original,destination/name)
    return dict(source=str(source),bytes=total,sha256=checksum,shards=stamps)

# ------------------------=
# FUNC: require_fat_capacity
# DESC: Checks actual formatted FAT data capacity against cluster-rounded staged files and directory headroom before copying.
# ------------------=
def require_fat_capacity(esp,stage):
    with esp.open("rb") as source:boot=source.read(512)
    assert boot[510:512]==b"\x55\xaa"
    sector=struct.unpack_from("<H",boot,11)[0];per_cluster=boot[13]
    reserved=struct.unpack_from("<H",boot,14)[0];fats=boot[16]
    sectors=struct.unpack_from("<I",boot,32)[0];fat_sectors=struct.unpack_from("<I",boot,36)[0]
    assert sector==512 and per_cluster and per_cluster&(per_cluster-1)==0 and reserved and fats==2 and fat_sectors
    assert 0<sectors*sector<=esp.stat().st_size
    cluster=sector*per_cluster;files=[path for path in stage.rglob("*") if path.is_file()]
    assert files and all(not path.is_symlink() for path in stage.rglob("*"))
    payload=sum(path.stat().st_size for path in files)
    rounded=sum((path.stat().st_size+cluster-1)//cluster*cluster for path in files)
    capacity=(sectors-reserved-fats*fat_sectors)//per_cluster*cluster
    # Reserve at least 256 MiB for directory chains, FAT bookkeeping and changes
    # in small packaged assets; never accept a nearly full partition by rounding.
    headroom=max(256*1024**2,(len(files)+64)*cluster)
    assert rounded+headroom<=capacity, dict(fat_capacity=capacity,rounded_payload=rounded,headroom=headroom)
    return dict(payload_bytes=payload,cluster_rounded_bytes=rounded,data_capacity_bytes=capacity,headroom_bytes=headroom)

# ------------------------=
# FUNC: relocate
# DESC: Appends the selected private ESP and relocates only its GPT entry; every original container byte and offset remains intact.
# ------------------=
def relocate(disk,esp,before,mode):
    assert before["size"]==32*GIB and esp.stat().st_size==mode["esp_bytes"] and disk.stat().st_size==before["size"]
    stopped(disk);new_size=mode["disk_bytes"];total=new_size//512;start=before["size"]//512;end=start+mode["esp_bytes"]//512-1
    assert start%2048==0 and end<total-34 and all(last<start for _,_,last in before["ranges"])
    entries=bytearray(before["entries"]);struct.pack_into("<QQ",entries,32,start,end)
    assert entries[128:]==before["entries"][128:]
    primary=bytearray(before["header"]);backup=bytearray(before["backup"])
    for raw,current,other,table in ((primary,1,total-1,2),(backup,total-1,1,total-33)):
        struct.pack_into("<QQ",raw,24,current,other);struct.pack_into("<Q",raw,48,total-34);struct.pack_into("<Q",raw,72,table)
        struct.pack_into("<I",raw,88,zlib.crc32(entries));struct.pack_into("<I",raw,16,0)
        struct.pack_into("<I",raw,16,zlib.crc32(raw[:struct.unpack_from("<I",raw,12)[0]]))
    mbr=bytearray(before["mbr"]);struct.pack_into("<I",mbr,458,min(total-1,0xffffffff))
    with disk.open("r+b") as target:
        target.truncate(new_size);target.seek(start*512)
        with esp.open("rb") as source:shutil.copyfileobj(source,target,4*1024**2)
        for lba,data in ((total-33,entries),(total-1,backup),(2,entries),(1,primary),(0,mbr)):
            target.seek(lba*512);target.write(data)
        target.flush();os.fsync(target.fileno())
    after=read_gpt(disk);assert after["ranges"]==[(0,start,end),before["ranges"][1]]
    assert after["entries"][128:]==before["entries"][128:]
    return after

# ------------------------=
# FUNC: prepare
# DESC: Creates only a fresh APFS clone and private FAT payload; never mutates baseline, canonical model files or user VM configuration.
# ------------------=
def prepare(work,kernel,efi,mode,bonsai_payload):
    assert platform.system()=="Darwin" and platform.machine()=="arm64"
    baseline=BASELINE/"node-1/installed.raw";stopped(baseline);before=read_gpt(baseline);assert before["size"]==32*GIB
    model=runpy.run_path(str(ROOT/"tools/image-model.py"));bundle=runpy.run_path(str(ROOT/"tools/full-bundle-iso-test.py"))
    budget=capacity_budget(work,before,kernel,efi,model["MODEL"].stat().st_size,mode)
    assert bool(bonsai_payload)==mode["full_model"]
    identity=json.loads((BASELINE/"evidence.json").read_text())["identity"];assert identity["cold_boot_identity"]
    stat=baseline.stat();baseline_stamp=(stat.st_ino,stat.st_size,stat.st_mtime_ns)
    (work/"node-1").mkdir();artifacts=work/"artifacts";artifacts.mkdir();disk=work/"node-1/installed.raw"
    subprocess.run(["/bin/cp","-c",str(baseline),str(disk)],check=True);assert not os.path.samefile(baseline,disk)
    stage=work/"efi-stage";stage.mkdir();omitted=copy_efi(baseline,before["ranges"][0][1],stage)
    for relative in ("EFI/BOOT/BOOTAA64.EFI","EFI/InfinityOS/infinity.efi"):
        destination=stage/relative;destination.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(efi,destination)
    payload=stage/"EFI/INFINITY/PAYLOAD"
    bonsai=copy_bonsai_payload(bonsai_payload,payload,bundle["MODELS"][0]) if mode["full_model"] else None
    image=model["package"](model["MODEL"],payload)
    assert bool(list(payload.glob("P3-*.BIN")))==mode["full_model"] and list(payload.glob("P4-*.BIN")) and list(payload.glob("P5-*.BIN"))
    esp=work/"image-qa-esp.img"
    with esp.open("xb") as stream:stream.truncate(mode["esp_bytes"])
    subprocess.run(["mformat","-F","-v","IMAGEQA","-i",str(esp),"::"],check=True)
    fat_capacity=require_fat_capacity(esp,stage)
    subprocess.run(["mcopy","-s","-i",str(esp),str(stage/"EFI"),"::"],check=True)
    model["verify_esp"](esp,model["MODEL"])
    bundle["verify_model"](esp,*bundle["MODELS"][1])
    if mode["full_model"]:
        bundle["verify_model"](esp,*bundle["MODELS"][0]);bundle["verify_model_notices"](esp)
    _,container_start,container_end=before["ranges"][1];length=(container_end-container_start+1)*512
    container_digest=digest_range(baseline,container_start*512,length)
    after=relocate(disk,esp,before,mode);assert digest_range(disk,container_start*512,length)==container_digest
    subprocess.run(["python3",str(ROOT/"tools/update-installed-clone.py"),str(disk),str(kernel),"--apply"],check=True)
    subprocess.run(["/bin/cp","-c",str(kernel),str(artifacts/"installed-kernel.elf")],check=True)
    stat=baseline.stat();assert (stat.st_ino,stat.st_size,stat.st_mtime_ns)==baseline_stamp;stopped(baseline)
    receipt=dict(schema=2,baseline=str(baseline),baseline_stamp=baseline_stamp,identity=identity,mode=mode,
        capacity_budget=budget,fat_capacity=fat_capacity,bonsai_model=bonsai,
        disk_bytes=after["size"],old_ranges=before["ranges"],ranges=after["ranges"],container_before_kernel_sha256=container_digest,
        omitted_optional_shards=omitted,image_model=image,kernel_sha256=digest_range(kernel,0,kernel.stat().st_size),
        loader_sha256=digest_range(efi,0,efi.stat().st_size),canonical_release_media=False,fresh_install=False)
    (work/"preparation.json").write_text(json.dumps(receipt,indent=2)+"\n");return receipt

# ------------------------=
# FUNC: member_identity
# DESC: Hashes one bounded installed EFI member without retaining unexpected file contents or writing to the prepared disk.
# ------------------=
def member_identity(source,member,expected_bytes):
    process=subprocess.Popen(["mtype","-i",source,member],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    digest=hashlib.sha256();length=0
    try:
        while True:
            data=process.stdout.read(1024**2)
            if not data:break
            length+=len(data);assert length<=expected_bytes, dict(oversized_efi_member=member)
            digest.update(data)
        assert process.wait()==0 and length==expected_bytes, dict(invalid_efi_member=member)
    finally:
        process.stdout.close()
        if process.poll() is None:process.kill();process.wait()
    return digest.hexdigest()

# ------------------------=
# FUNC: resume_preparation
# DESC: Verifies immutable preparation and the stopped private disk before an explicitly requested kernel-only refresh; preserves all earlier evidence and artifacts.
# ------------------=
def resume_preparation(work,evidence,kernel,efi,mode,update_kernel):
    assert platform.system()=="Darwin" and platform.machine()=="arm64"
    preparation_path=work/"preparation.json";assert preparation_path.is_file() and not preparation_path.is_symlink()
    preparation=json.loads(preparation_path.read_text());assert preparation["schema"]==2 and preparation["mode"]==mode
    assert not preparation["canonical_release_media"] and not preparation["fresh_install"]
    preparation_hash=digest_range(preparation_path,0,preparation_path.stat().st_size)
    baseline=BASELINE/"node-1/installed.raw";disk=work/"node-1/installed.raw"
    assert preparation["baseline"]==str(baseline) and disk.resolve()==disk and not os.path.samefile(baseline,disk)
    stopped(disk);stopped(baseline)
    baseline_stat=baseline.stat();assert [baseline_stat.st_ino,baseline_stat.st_size,baseline_stat.st_mtime_ns]==preparation["baseline_stamp"]
    original=read_gpt(baseline);actual=read_gpt(disk)
    assert actual["size"]==preparation["disk_bytes"]==mode["disk_bytes"]
    assert [list(row) for row in actual["ranges"]]==preparation["ranges"]
    assert actual["entries"][128:]==original["entries"][128:]
    assert actual["entries"][:32]==original["entries"][:32] and actual["entries"][48:128]==original["entries"][48:128]
    assert actual["ranges"][0][1]*512==original["size"] and (actual["ranges"][0][2]-actual["ranges"][0][1]+1)*512==mode["esp_bytes"]
    state_path=work/"resume-state.json"
    previous=dict(preparation_sha256=preparation_hash,kernel_artifact="artifacts/installed-kernel.elf",
        kernel_sha256=preparation["kernel_sha256"],loader_sha256=preparation["loader_sha256"],disk_inode=disk.stat().st_ino)
    if state_path.exists():
        assert not state_path.is_symlink();previous=json.loads(state_path.read_text())
        assert previous["preparation_sha256"]==preparation_hash and previous["disk_inode"]==disk.stat().st_ino
        assert previous["loader_sha256"]==preparation["loader_sha256"]
    old_kernel=work/previous["kernel_artifact"]
    assert old_kernel.resolve()==old_kernel and old_kernel.is_relative_to(work) and old_kernel.is_file()
    assert digest_range(old_kernel,0,old_kernel.stat().st_size)==previous["kernel_sha256"]
    assert digest_range(efi,0,efi.stat().st_size)==preparation["loader_sha256"], "Changed loader requires a new prepared fixture"
    needed=old_kernel.stat().st_size+kernel.stat().st_size+SHARD_BYTES+2*GIB
    assert shutil.disk_usage(work).free>=needed, dict(resume_capacity_bytes=needed)
    esp=f"{disk}@@{actual['ranges'][0][1]*512}"
    for member in ("::/EFI/BOOT/BOOTAA64.EFI","::/EFI/InfinityOS/infinity.efi"):
        assert member_identity(esp,member,efi.stat().st_size)==preparation["loader_sha256"]
    subprocess.run(["python3",str(ROOT/"tools/update-installed-clone.py"),str(disk),str(old_kernel),"--verify-only"],check=True)
    bundle=runpy.run_path(str(ROOT/"tools/full-bundle-iso-test.py"));model=runpy.run_path(str(ROOT/"tools/image-model.py"))
    bundle["verify_model"](esp,*bundle["MODELS"][1])
    if mode["full_model"]:
        assert preparation["bonsai_model"]["bytes"]==bundle["MODELS"][0][1] and preparation["bonsai_model"]["sha256"]==bundle["MODELS"][0][2]
        bundle["verify_model"](esp,*bundle["MODELS"][0]);bundle["verify_model_notices"](esp)
    else:
        missing=subprocess.run(["mtype","-i",esp,"::/EFI/INFINITY/PAYLOAD/P3-000.BIN"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        assert missing.returncode!=0
    image=model["verify_esp"](esp,model["MODEL"])
    assert image["model_bytes"]==preparation["image_model"]["bytes"] and image["model_sha256"]==preparation["image_model"]["sha256"]
    current_hash=digest_range(kernel,0,kernel.stat().st_size)
    assert update_kernel or current_hash==previous["kernel_sha256"], "Use --update-kernel-with-resume for a verified kernel-only refresh"
    artifacts=evidence/"artifacts";artifacts.mkdir()
    subprocess.run(["/bin/cp","-c",str(old_kernel),str(artifacts/"previous-kernel.elf")],check=True)
    next_kernel=artifacts/"installed-kernel.elf"
    subprocess.run(["/bin/cp","-c",str(kernel),str(next_kernel)],check=True)
    assert digest_range(next_kernel,0,next_kernel.stat().st_size)==current_hash
    if current_hash!=previous["kernel_sha256"]:
        subprocess.run(["python3",str(ROOT/"tools/update-installed-clone.py"),str(disk),str(next_kernel),"--apply"],check=True)
    subprocess.run(["python3",str(ROOT/"tools/update-installed-clone.py"),str(disk),str(next_kernel),"--verify-only"],check=True)
    assert read_gpt(disk)["entries"]==actual["entries"];stopped(disk)
    state=dict(preparation_sha256=preparation_hash,kernel_artifact=str(next_kernel.relative_to(work)),kernel_sha256=current_hash,
        loader_sha256=preparation["loader_sha256"],disk_inode=disk.stat().st_ino)
    receipt=dict(previous=previous,current=state,kernel_updated=current_hash!=previous["kernel_sha256"],models_reverified=True,
        original_preparation=str(preparation_path),original_result=str(work/"result.json"),physical_capacity_bytes=needed)
    (evidence/"resume.json").write_text(json.dumps(receipt,indent=2)+"\n")
    temporary=evidence/"resume-state.json";temporary.write_text(json.dumps(state,indent=2)+"\n");os.replace(temporary,state_path)
    return preparation,receipt

class ImageGuest(native.NativeGuest):
    # ------------------------=
    # FUNC: __init__
    # DESC: Initializes the existing native input/diagnostic guest for this explicitly enlarged private disk.
    # ------------------=
    def __init__(self,work,mode,evidence=None):
        self.evidence=evidence or work;self.fixture=work;self.work=self.evidence/"node-1"
        if self.evidence!=work:self.work.mkdir()
        self.disk=work/"node-1/installed.raw";assert self.disk.stat().st_size==mode["disk_bytes"]
        self.last_diagnostics=None
        self.qa_mode=mode
        self.number=1;self.firmware="/opt/homebrew/share/qemu/edk2-aarch64-code.fd"
        self.arch="aarch64";self.acceleration="hvf";self.apple_gpu=False;self.patched=True
        self.process=None;self.channel=None;self.capture=0;self.mesh_port=None;self.mesh_connect=False
        self.width=1024;self.height=768;self.memory_mb=mode["memory_mib"];self.last_pairing=None;self.last_remote=None
        self.input_latency_ns=[];self.fast_commands=False;self.boot_timeout_seconds=600
    # ------------------------=
    # FUNC: boot
    # DESC: Reuses production-test boot setup while changing only this guest's CPU allocation and retaining disk-only boot.
    # ------------------=
    def boot(self,installer):
        assert installer is False;stopped(self.disk);original=subprocess.Popen
        # ------------------------=
        # FUNC: launch
        # DESC: Intercepts the one private QEMU launch to supply eight vCPUs without altering shared harnesses or any VM configuration.
        # ------------------=
        def launch(argv,*args,**kwargs):
            assert argv[0]=="qemu-system-aarch64" and "-cdrom" not in argv and not any("media=cdrom" in v for v in argv)
            argv=list(argv);assert argv[argv.index("-smp")+1]=="4";argv[argv.index("-smp")+1]="8"
            assert argv[argv.index("-m")+1]==f"{self.memory_mb}M" and any(f"file={self.disk}" in v for v in argv)
            (self.work/"qemu-command.json").write_text(json.dumps(argv,indent=2)+"\n")
            return original(argv,*args,**kwargs)
        with patch.object(native.desktop.subprocess,"Popen",launch):super().boot(False)
    # ------------------------=
    # FUNC: text
    # DESC: Uses the shared real-keyboard adapter for image prompts and command syntax.
    # ------------------=
    def text(self,value):native.ui.text(self,value)
    # ------------------------=
    # FUNC: stop
    # DESC: Stops only this harness's child, including a failed boot before its QMP channel exists, without masking the original failure.
    # ------------------=
    def stop(self):
        if self.process is not None and self.channel is None:
            if self.process.poll() is None:self.process.terminate()
            try:self.process.wait(timeout=20)
            except subprocess.TimeoutExpired:self.process.kill();self.process.wait(timeout=20)
            if getattr(self,"log",None) is not None:self.log.close()
            self.process=None
        else:super().stop()

# ------------------------=
# FUNC: boot_resources
# DESC: Reads the existing retained boot ABI and actual Hermes readiness without adding diagnostics or treating loader prose as model evidence.
# ------------------=
def boot_resources(guest,preparation):
    elf=guest.work.parent/"artifacts/installed-kernel.elf"
    output=subprocess.check_output(["/opt/homebrew/opt/llvm/bin/llvm-nm","-S","--defined-only","--demangle",str(elf)],text=True)
    locations=[]
    for line in output.splitlines():
        fields=line.split(maxsplit=3)
        if len(fields)==4 and fields[3].removesuffix(" (.0)")=="infinity_kernel::crash::BOOT_INFO":
            locations.append((int(fields[0],16),int(fields[1],16)))
    assert len(locations)==1 and locations[0][1]==8, "Missing retained boot descriptor metadata"
    pointer=struct.unpack("<Q",guest.memory(*locations[0]))[0]
    ram_start=0x40000000;ram_end=ram_start+guest.memory_mb*1024**2
    assert ram_start<=pointer<=ram_end-440
    raw=guest.memory(pointer,440);assert raw==guest.memory(pointer,440)
    assert struct.unpack_from("<QII",raw)==(0x494e46424f4f5430,12,3)
    text_address,text_bytes,text_work,text_work_bytes=struct.unpack_from("<4Q",raw,224)
    image_address,image_bytes,image_work,image_work_bytes,image_status=struct.unpack_from("<5Q",raw,400)
    full=guest.qa_mode["full_model"];hermes_bytes=2_019_373_888
    assert text_bytes==hermes_bytes+(BONSAI_BYTES if full else 0)
    assert text_work_bytes==(2880 if full else 1600)*1024**2
    assert image_status==1 and image_bytes==preparation["image_model"]["bytes"] and image_work_bytes==8*GIB
    ranges=[(text_address,text_bytes),(text_work,text_work_bytes),(image_address,image_bytes),(image_work,image_work_bytes)]
    for index,(address,length) in enumerate(ranges):
        assert address%4096==0 and length>0 and ram_start<=address and address+length<=ram_end
        assert all(address+length<=other or other+size<=address for other,size in ranges[:index])
    descriptors=[dict(model="Hermes",address=text_address,bytes=hermes_bytes,work_address=text_work,work_bytes=1600*1024**2),
        dict(model="SDXL-Lightning",address=image_address,bytes=image_bytes,work_address=image_work,work_bytes=image_work_bytes)]
    if full:
        descriptors.insert(1,dict(model="Bonsai",address=text_address+hermes_bytes,bytes=BONSAI_BYTES,
            work_address=text_work+1600*1024**2,work_bytes=1280*1024**2))
    for descriptor in descriptors:assert guest.memory(descriptor["address"],4)==b"GGUF"
    widget=native.read(guest,"INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT",48)
    assert widget[:2]==(0x494e464149574431,1) and widget[10]==1
    return dict(boot_abi_version=12,architecture=3,descriptors=descriptors,image_loader_status=image_status,
        hermes_runtime_ready=True,all_three_resources_resident=full,bonsai_inference_verified=False,
        scope="Resident boot resources; the following image workflow separately verifies image execution")

# ------------------------=
# FUNC: image_state
# DESC: Reads a coherent versioned service receipt twice without writing guest memory or interpreting rendered status prose.
# ------------------=
def image_state(guest):
    for _ in range(20):
        first=native.read(guest,"INFINITY_IMAGE_SERVICE_SNAPSHOT",24)
        second=native.read(guest,"INFINITY_IMAGE_SERVICE_SNAPSHOT",24)
        if first==second:break
    else:raise AssertionError("Image service receipt changed during every read")
    assert first[:2]==(MAGIC,1) and first[2]==first[23] and first[2]%2==0
    return dict(sequence=first[2],id=first[3],correlation=first[4],owner=struct.pack("<2Q",*first[5:7]).hex(),
        session=struct.pack("<2Q",*first[7:9]).hex(),origin=first[9],phase=first[10],step=first[11],steps=first[12],
        error=first[13],width=first[14],height=first[15],peak_bytes=first[16],object=struct.pack("<2Q",*first[17:19]).hex(),
        version=first[19],saved_width=first[20],saved_height=first[21],artifact=bool(first[22]))

# ------------------------=
# FUNC: image_admission_state
# DESC: Reads the separate typed submit receipt, including observed pre-spawn readiness, without treating admission as completed image work.
# ------------------=
def image_admission_state(guest):
    elf=guest.work.parent/"artifacts/installed-kernel.elf"
    try:native.base.symbol(elf,"INFINITY_IMAGE_ADMISSION_SNAPSHOT")
    except AssertionError:return dict(available=False,sequence=0)
    value=native.read(guest,"INFINITY_IMAGE_ADMISSION_SNAPSHOT",24)
    assert value==tuple([0]*24) or value[:2]==(0x494d4741444d3031,1)
    flags=value[12]
    return dict(available=True,initialized=bool(value[0]),sequence=value[2],correlation=value[3],origin=value[4],outcome=value[5],
        error=value[6],id=value[7],owner=struct.pack("<2Q",*value[8:10]).hex(),session=struct.pack("<2Q",*value[10:12]).hex(),
        engine_available=bool(flags&1),processor_capacity=bool(flags&2),background_waiting=bool(flags&4),
        spawn_invoked=bool(flags&8),spawn_accepted=bool(flags&16),start_invoked=bool(flags&32),
        ready_mask=value[13],eligible_mask=value[14],idle_mask=value[15],engine_before_id=value[16],engine_before_stage=value[17],
        engine_after_id=value[18],engine_after_stage=value[19],engine_before_error=value[20],engine_after_error=value[21],
        timestamp_ns=value[22],raw=list(value))

# ------------------------=
# FUNC: classifier_diagnostics
# DESC: Captures existing content-free widget readiness, voice state and native model counters without changing preferences or attributing an unobserved cause.
# ------------------=
def classifier_diagnostics(guest):
    view=widget.snapshot(guest,native);advice=native.read(guest,"INFINITY_LLM_ADVICE_SNAPSHOT",24)
    assert advice[:2]==(0x494e464c4c4d3031,1)
    diagnostic=dict(widget=dict(sequence=view[2],enabled=view[3],focus=view[4],input_bytes=view[5],cursor=view[6],
        generation=view[9],selected_ready=view[10],voice_enabled=view[11],voice_status=view[12],
        waiting_for_pause=view[13],turn=view[14],app_owner=view[15],menu_open=view[36],selected_model=view[42],
        minimized=view[43],can_stop=view[44]),widget_raw=list(view),llm_raw=list(advice),image_admission=image_admission_state(guest))
    names=("authorized","origin","mode","admitted_turn","accepted_requests","chat_turn","generation",
        "response_bytes","native_tokens","model","native_ready","control_pending","audit_count","audit_fingerprint",
        "command_turn","delivered_turn","command_terminal","terminal_rows","command_owned","selected_ready")
    diagnostic["llm"]=dict(zip(names,advice[3:23]))
    elf=guest.work.parent/"artifacts/installed-kernel.elf"
    try:native.base.symbol(elf,"INFINITY_IMAGE_INTENT_SNAPSHOT")
    except AssertionError:diagnostic["image_intent"]=dict(available=False)
    else:
        intent=native.read(guest,"INFINITY_IMAGE_INTENT_SNAPSHOT",24)
        assert intent==tuple([0]*24) or intent[:2]==(0x494e46494d474931,1)
        names=("reason","correlation","surface","decision","prompt_tokens","processed_tokens","generated_tokens",
            "output_length","stop_reason","poll_error","qwen_tokens","selected_model","active_model","now_ns",
            "deadline_ns","elapsed_ns","remaining_ns","prefill_work_ns","decode_work_ns","flags")
        diagnostic["image_intent"]=dict(available=True,initialized=bool(intent[0]),sequence=intent[2],**dict(zip(names,intent[3:23])))
        diagnostic["image_intent_raw"]=list(intent)
    guest.last_diagnostics=diagnostic;return diagnostic

# ------------------------=
# FUNC: journal
# DESC: Flushes bounded numeric progress into the current attempt so failures and long native stages retain observations before final cleanup.
# ------------------=
def journal(guest,label,state=None,diagnostics=None,**details):
    record=dict(stage=label,monotonic_seconds=time.monotonic(),**details)
    if state is not None:record["image"]=state
    if diagnostics is not None:record["diagnostics"]=diagnostics
    with (guest.evidence/"progress.jsonl").open("a") as stream:
        stream.write(json.dumps(record)+"\n");stream.flush()

# ------------------------=
# FUNC: wait_image
# DESC: Requires an exact image lifecycle transition within the native deadline while recording observed progress and real attended input.
# ------------------=
def wait_image(guest,predicate,label,events,timeout=1800,job=None,expected_turn=None,admission_gate=None):
    began=time.monotonic();deadline=began+timeout;activity=0;last=None;next_sample=0;next_heartbeat=0;last_metrics=None
    while time.monotonic()<deadline:
        assert guest.process.poll() is None
        state=image_state(guest);now=time.monotonic();changed=state!=last
        if changed:events.append(dict(stage=label,elapsed=now-began,state=state));last=state
        if now>=next_sample or changed:
            diagnostics=classifier_diagnostics(guest);next_sample=now+1
            metrics=(diagnostics["widget"]["turn"],diagnostics["widget"]["generation"],diagnostics["widget"]["voice_status"],
                diagnostics["widget"]["selected_ready"],diagnostics["llm"]["native_tokens"],diagnostics.get("image_intent"),diagnostics["image_admission"])
            if changed or metrics!=last_metrics or now>=next_heartbeat:
                journal(guest,label,state,diagnostics,elapsed_seconds=now-began,heartbeat=not changed)
                next_heartbeat=now+10;last_metrics=metrics
            if expected_turn is not None:assert diagnostics["widget"]["turn"]==expected_turn, dict(stage=label,unexpected_turn=diagnostics)
            admission=diagnostics["image_admission"]
            if admission_gate is not None and admission_gate["available"] and admission["available"] and admission["initialized"]:
                matching=(admission["sequence"]==admission_gate["sequence"]+2 and admission["origin"]==admission_gate["origin"]
                    and admission["correlation"]>0 and admission["owner"]!="00"*16 and admission["session"]!="00"*16)
                if admission_gate["origin"]==1:
                    intent=diagnostics["image_intent"]
                    matching=matching and intent.get("initialized",False) and intent["surface"]==1 and intent["correlation"]==admission["correlation"]
                if matching and admission["outcome"]==2:
                    journal(guest,label+"-rejected",state,diagnostics,elapsed_seconds=now-began)
                    raise AssertionError(dict(stage=label,admission_rejected=admission,diagnostics=diagnostics))
        if predicate(state):
            journal(guest,label+"-complete",state,classifier_diagnostics(guest),elapsed_seconds=time.monotonic()-began)
            return state
        if job is not None and state["id"]==job and state["phase"]==10:
            journal(guest,label+"-failed",state,classifier_diagnostics(guest))
            raise AssertionError(dict(stage=label,failed=state,diagnostics=guest.last_diagnostics))
        if now>=activity:
            desktop=guest.state();assert desktop[4] not in (9,10), "Authenticated attended session was revoked"
            guest.click(guest.width//2+(8 if int(now)//20%2 else -8),24,press=False);activity=now+20
        time.sleep(.2)
    journal(guest,label+"-timeout",last,classifier_diagnostics(guest),timeout_seconds=timeout)
    raise AssertionError(dict(stage=label,timeout=timeout,last=last,diagnostics=guest.last_diagnostics))

# ------------------------=
# FUNC: command_rows
# DESC: Confirms actual image command output reaches the native Command Window sink without inspecting its wording.
# ------------------=
def command_rows(guest,command):
    before=native.read(guest,"INFINITY_COMMAND_TERMINAL_SNAPSHOT",16)
    guest.command(command)
    deadline=time.monotonic()+15
    while time.monotonic()<deadline:
        after=native.read(guest,"INFINITY_COMMAND_TERMINAL_SNAPSHOT",16)
        if after[2]>before[2] and after[6]>before[6]:return list(after)
        time.sleep(.1)
    raise AssertionError(dict(command_output_missing=True,before=before,after=after))

# ------------------------=
# FUNC: export_images
# DESC: Mounts only the stopped private disk through the real read-only ObjectStore exporter.
# ------------------=
def export_images(guest,work,label):
    assert guest.process is None;stopped(guest.disk);destination=export_destination(guest,work,label)
    result=subprocess.run([str(guest.evidence/"image-object-export"),"--vm-stopped",str(guest.disk),str(destination)],capture_output=True,text=True,check=True)
    return json.loads(result.stdout)

# ------------------------=
# FUNC: export_destination
# DESC: Names each attempt's read-only exported evidence uniquely while keeping the exporter within its original private-disk boundary.
# ------------------=
def export_destination(guest,work,label):
    return work/(label if guest.evidence==work else guest.evidence.name+"-"+label)

# ------------------------=
# FUNC: submit_widget_image
# DESC: Types one natural image request through the real focused widget and requires a new native model turn and owned image-service admission.
# ------------------=
def submit_widget_image(guest,events):
    start=image_state(guest);guest.key("ctrl","j")
    focused=widget.wait(guest,native,lambda s:s[3]==1 and s[4]==2 and s[10]==1 and s[36]==0)
    assert focused[9]!=1 and focused[15]==0, dict(widget_already_busy=list(focused))
    # Ctrl+X is scoped by production input_ai_chat to focus2's composer, not an
    # editor selection. Avoid replacing the clipboard when that draft is empty.
    if focused[5]:guest.key("ctrl","x")
    empty=widget.wait(guest,native,lambda s:s[4]==2 and s[5:7]==(0,0) and s[36]==0)
    prompt="Please create an image of a small blue glass sphere on a white table."
    guest.text(prompt)
    typed=widget.wait(guest,native,lambda s:s[4]==2 and s[5:7]==(len(prompt.encode()),len(prompt.encode())))
    assert typed[14]==empty[14]
    admission_gate=image_admission_state(guest);admission_gate["origin"]=1
    journal(guest,"widget-before-submit",start,classifier_diagnostics(guest),input_bytes=len(prompt.encode()))
    began=time.monotonic();guest.key("ret")
    submitted=widget.wait(guest,native,lambda s:s[14]>typed[14] and s[5:7]==(0,0))
    turn=submitted[14]
    journal(guest,"widget-turn-admitted",image_state(guest),classifier_diagnostics(guest),turn=turn)
    admitted=wait_image(guest,lambda s:s["id"]>start["id"] and 1<=s["phase"]<=5,
        "widget-image-admitted",events,180,expected_turn=turn,admission_gate=admission_gate)
    current=widget.snapshot(guest,native);advice=native.read(guest,"INFINITY_LLM_ADVICE_SNAPSHOT",24)
    assert current[14]==turn and advice[:2]==(0x494e464c4c4d3031,1) and advice[8]==turn
    assert advice[11]>0 and advice[13]==1, dict(native_classifier_state=list(advice))
    assert admitted["origin"]==1 and admitted["owner"]!="00"*16 and admitted["session"]!="00"*16
    assert admitted["correlation"]>0 and admitted["steps"]==4
    return admitted,dict(prompt=prompt,prior_turn=typed[14],turn=turn,native_tokens=advice[11],
        admission_seconds=time.monotonic()-began,admitted=admitted)

# ------------------------=
# FUNC: exercise
# DESC: Runs the selected surface gate and unchanged CLI generation, Preview opening and persistent owned BMP checks with separate acceptance receipts.
# ------------------=
def exercise(guest,work,proof):
    before=export_images(guest,work,"objects-before");proof["objects_before"]=before
    guest.boot(False);identity=guest.authenticate();assert identity[3]==1
    proof["boot_resources"]=[boot_resources(guest,proof["preparation"])]
    blocks=guest.qmp("query-block");assert not any(d.get("removable") and d.get("inserted") for d in blocks)
    proof["detached_devices"]=blocks;guest.launch("command",5);events=proof["events"]
    if proof["selected_phase"] in ("full","widget-routing"):
        widget_job,proof["widget_request"]=submit_widget_image(guest,events)
        proof["widget_routing_verified"]=True
        cancelled=widget_job
        cancelled=wait_image(guest,lambda s:s["id"]==cancelled["id"] and s["phase"]==4,"cancel-denoising",events,1800,job=cancelled["id"])
        proof["widget_denoising_screenshot"]=str(guest.screenshot("image-widget-denoising"))
        guest.launch("command",5)
        proof["widget_cli_status"]=command_rows(guest,"image status")
        after_status=image_state(guest)
        assert all(after_status[key]==widget_job[key] for key in ("id","owner","session","origin","correlation"))
        command_rows(guest,"image cancel")
        cancelled=wait_image(guest,lambda s:s["id"]==cancelled["id"] and s["phase"]==9,"cancelled",events,120,job=cancelled["id"])
        assert all(cancelled[key]==widget_job[key] for key in ("id","owner","session","origin","correlation"))
        assert widget.snapshot(guest,native)[14]==proof["widget_request"]["turn"]
        assert not cancelled["artifact"] and cancelled["object"]=="00"*16;proof["cancelled"]=cancelled
        guest.stop();after_cancel=export_images(guest,work,"objects-cancelled");assert after_cancel==before
        proof["objects_cancelled"]=after_cancel;proof["installed_cancel_verified"]=True
        if proof["selected_phase"]=="widget-routing":return
        guest.boot(False);guest.authenticate()
        proof["boot_resources"].append(boot_resources(guest,proof["preparation"]));guest.launch("command",5)
    admission_gate=image_admission_state(guest);admission_gate["origin"]=2
    command_rows(guest,"image a watercolor painting of a red sailboat on a blue lake")
    admitted=wait_image(guest,lambda s:s["id"]>0 and 1<=s["phase"]<=5,"generate-admitted",events,60,admission_gate=admission_gate)
    assert admitted["origin"]==2 and admitted["owner"]!="00"*16 and admitted["session"]!="00"*16 and admitted["steps"]==4
    command_rows(guest,"image status")
    complete=wait_image(guest,lambda s:s["id"]==admitted["id"] and s["phase"]==8,"complete",events,1800,job=admitted["id"])
    assert complete["error"]==0 and complete["artifact"] and complete["version"]>0
    assert complete["owner"]==admitted["owner"] and complete["session"]==admitted["session"]
    assert (complete["width"],complete["height"],complete["saved_width"],complete["saved_height"])==(1024,1024,1024,1024)
    proof["complete"]=complete;command_rows(guest,"image status")
    proof["completion_screenshot"]=str(guest.stable_screenshot("image-complete",(0,0,guest.width,guest.height)))
    guest.command("image open");time.sleep(1)
    proof["preview_screenshot"]=str(guest.stable_screenshot("image-preview",(0,0,guest.width,guest.height)))
    proof["preview_visual_review_pending"]=True
    guest.stop();saved=export_images(guest,work,"objects-saved");prior={x["object"] for x in before["images"]}
    created=[x for x in saved["images"] if x["object"] not in prior];assert len(created)==1
    artifact=created[0];assert (artifact["object"],artifact["owner"],artifact["version"])==(complete["object"],complete["owner"],complete["version"])
    assert Path(artifact["path"]).parent.name=="documents"
    assert artifact["width"]==artifact["height"]==1024 and artifact["bytes"]==3145782 and artifact["unique_pixels"]>1
    proof["objects_saved"]=saved
    guest.boot(False);after=guest.authenticate();assert after[16:20]==identity[16:20]
    proof["boot_resources"].append(boot_resources(guest,proof["preparation"]))
    guest.launch("command",5);guest.command("preview "+artifact["path"]);time.sleep(1)
    proof["reboot_preview_screenshot"]=str(guest.stable_screenshot("image-reboot-preview",(0,0,guest.width,guest.height)))
    guest.stop();restored=export_images(guest,work,"objects-rebooted");assert restored["images"]==saved["images"]
    for image in saved["images"]:
        filename=image["object"]+".bmp"
        assert (export_destination(guest,work,"objects-saved")/filename).read_bytes()==(export_destination(guest,work,"objects-rebooted")/filename).read_bytes()
    proof["objects_rebooted"]=restored;proof["installed_image_persistence"]=True
    proof["cli_generation_persistence_verified"]=True
    proof["full_surface_acceptance"]=proof["widget_routing_verified"] and proof["installed_cancel_verified"]

# ------------------------=
# FUNC: main
# DESC: Prepares or safely resumes an explicitly named private image QA clone under build-kit, preserving each attempt's evidence and stopping its own guest.
# ------------------=
def main():
    assert os.environ.get("INFINITY_BUILD_KIT_ACTIVE")=="1", "Use ./build-kit run python3 tools/image-installed-test.py"
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("--work",type=Path,required=True);parser.add_argument("--prepare-only",action="store_true")
    parser.add_argument("--phase",choices=("full","cli-persistence","widget-routing"),default="full",help="full runs both gates; cli-persistence verifies explicit CLI generation, save and reboot; widget-routing verifies natural widget admission and cancellation only")
    parser.add_argument("--full-model",action="store_true",help="Keep verified current Bonsai plus Hermes and SDXL: 32 GiB RAM, 16 GiB appended ESP, 64 GiB sparse private disk")
    parser.add_argument("--bonsai-payload",type=Path,help="Prepared current P3 shard directory, required with --full-model; every byte is verified before boot")
    parser.add_argument("--resume",action="store_true",help="Verify and reuse an existing stopped private disk; preserve the original result and use a new attempt directory")
    parser.add_argument("--update-kernel-with-resume",action="store_true",help="After verifying old kernel/loader/model identities, apply only the current QEMU kernel through the bounded update helper")
    args=parser.parse_args()
    if args.update_kernel_with_resume and not args.resume:parser.error("--update-kernel-with-resume requires --resume")
    work=args.work.absolute();assert work.parent==ROOT/"build" and work.name.startswith("image-installed-")
    assert work.resolve()==work and not work.is_symlink()
    if args.resume:
        if args.prepare_only or args.bonsai_payload:parser.error("Resume verifies the installed payload; omit --prepare-only and --bonsai-payload")
        assert work.is_dir() and (work/"preparation.json").is_file() and (work/"result.json").is_file()
        previous=json.loads((work/"preparation.json").read_text());mode=mode_configuration(previous["mode"]["full_model"])
        assert previous["mode"]==mode and (not args.full_model or mode["full_model"])
        attempts=work/"attempts";assert attempts.resolve()==attempts;attempts.mkdir(exist_ok=True)
        evidence=attempts/f"a-{time.time_ns():x}"
        assert len(os.fsencode(evidence/"node-1/qmp.sock"))<104, "Private QMP socket exceeds the Darwin path limit"
        evidence.mkdir()
    else:
        if args.full_model!=bool(args.bonsai_payload):parser.error("--full-model and --bonsai-payload must be provided together")
        assert not work.exists();work.mkdir();mode=mode_configuration(args.full_model);evidence=work
    kernel=ROOT/"build/aarch64/installed-kernel-qemu.elf";efi=ROOT/"build/aarch64/BOOTAA64.EFI"
    proof=dict(installed_image_persistence=False,canonical_release_media=False,fresh_install=False,events=[],work=str(work),cpu_count=8,
        memory_mib=mode["memory_mib"],mode=mode,resumed=args.resume,evidence=str(evidence),journal=str(evidence/"progress.jsonl"),
        selected_phase=args.phase,widget_routing_verified=False,installed_cancel_verified=False,
        cli_generation_persistence_verified=False,full_surface_acceptance=False)
    guest=None
    try:
        if args.resume:
            proof["preparation"],proof["resume"]=resume_preparation(work,evidence,kernel,efi,mode,args.update_kernel_with_resume)
            proof["active_kernel_sha256"]=proof["resume"]["current"]["kernel_sha256"]
        else:
            proof["preparation"]=prepare(work,kernel,efi,mode,args.bonsai_payload)
            proof["active_kernel_sha256"]=proof["preparation"]["kernel_sha256"]
        if not args.prepare_only:
            subprocess.run(["rustc","--edition=2021","-O","-Awarnings",str(ROOT/"tools/image-object-export.rs"),"-o",str(evidence/"image-object-export")],check=True)
            guest=ImageGuest(work,mode,evidence);exercise(guest,work,proof)
    except BaseException as error:
        proof["failure"]=repr(error)
        if guest is not None and guest.process is not None and guest.process.poll() is None:
            try:
                proof["failure_snapshot"]=image_state(guest);proof["failure_diagnostics"]=classifier_diagnostics(guest)
                journal(guest,"failure",proof["failure_snapshot"],proof["failure_diagnostics"],failure=repr(error))
                proof["failure_screenshot"]=str(guest.screenshot("image-failure"))
            except BaseException as capture_error:proof["capture_failure"]=repr(capture_error)
        raise
    finally:
        if guest is not None:proof["last_diagnostics"]=guest.last_diagnostics
        try:
            if guest is not None:guest.stop()
        except BaseException as stop_error:
            proof["cleanup_failure"]=repr(stop_error);raise
        finally:
            (evidence/"result.json").write_text(json.dumps(proof,indent=2)+"\n")
            print(json.dumps(dict(result=str(evidence/"result.json"),selected_phase=proof["selected_phase"],
                installed_image_persistence=proof["installed_image_persistence"],widget_routing_verified=proof["widget_routing_verified"],
                installed_cancel_verified=proof["installed_cancel_verified"],full_surface_acceptance=proof["full_surface_acceptance"])),flush=True)

if __name__=="__main__":main()

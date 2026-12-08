#!/usr/bin/env python3
"""Pinned native coding model acquisition and P6 packaging; no runtime host dependency."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess

ROOT=Path(__file__).resolve().parents[1]
MODEL=ROOT/'model-cache/qwen2.5-coder-7b-instruct-q4_k_m.gguf'
REVISION='13fb94bfda8c8cf22497dc57b78f391a9acb426a'
LENGTH=4_683_073_536
SHA256='509287f78cb4d4cf6b3843734733b914b2c158e43e22a7f4bf5e963800894d3c'
SHARD=536_870_912
NOTICES=('Qwen-Coder-Apache-2.0.txt','Qwen-Coder-NOTICE.txt')

# ------------------------=
# FUNC: verified
# DESC: Checks the entire pinned model before accepting cached or downloaded weights.
# ------------------=
def verified(path):
    if path.stat().st_size!=LENGTH: raise ValueError('Coding model length mismatch')
    digest=hashlib.sha256()
    with path.open('rb') as source:
        for chunk in iter(lambda:source.read(1024*1024),b''): digest.update(chunk)
    if digest.hexdigest()!=SHA256: raise ValueError('Coding model digest mismatch')

# ------------------------=
# FUNC: ensure
# DESC: Publishes only the exact pinned upstream artifact into the local build cache.
# ------------------=
def ensure():
    if MODEL.is_file(): verified(MODEL);return
    MODEL.parent.mkdir(parents=True,exist_ok=True)
    partial=MODEL.with_suffix('.gguf.part')
    url=f'https://huggingface.co/Qwen/Qwen2.5-Coder-7B-Instruct-GGUF/resolve/{REVISION}/{MODEL.name}'
    subprocess.run(['curl','--fail','--location','--retry','3','--continue-at','-','--output',str(partial),url],check=True)
    verified(partial);partial.replace(MODEL)

# ------------------------=
# FUNC: package
# DESC: Splits the verified coding artifact into exact FAT-safe P6 shards and includes its license notices.
# ------------------=
def package(directory):
    directory.mkdir(parents=True,exist_ok=True)
    if any(directory.glob('P6-*.BIN')): raise ValueError('Coding staging directory contains stale shards')
    verified(MODEL)
    with MODEL.open('rb') as source:
        for part in range((LENGTH+SHARD-1)//SHARD):
            remaining=min(SHARD,LENGTH-part*SHARD)
            with (directory/f'P6-{part:03}.BIN').open('xb') as target:
                while remaining:
                    chunk=source.read(min(1024*1024,remaining))
                    if not chunk: raise ValueError('Short coding model')
                    target.write(chunk);remaining-=len(chunk)
    for name in NOTICES: shutil.copyfile(ROOT/'docs/licenses'/name,directory/name)

# ------------------------=
# FUNC: verify_esp
# DESC: Verifies installed FAT shard boundaries and the pinned artifact digest without byte-for-byte comparison copies.
# ------------------=
def verify_esp(image):
    digest=hashlib.sha256();total=0
    for part in range((LENGTH+SHARD-1)//SHARD):
        child=subprocess.Popen(['mtype','-i',image,f'::/EFI/INFINITY/PAYLOAD/P6-{part:03}.BIN'],stdout=subprocess.PIPE)
        size=0
        for chunk in iter(lambda:child.stdout.read(1024*1024),b''):size+=len(chunk);digest.update(chunk)
        if child.wait()!=0 or size!=min(SHARD,LENGTH-total):raise ValueError('Invalid installed coding shard')
        total+=size
    if total!=LENGTH or digest.hexdigest()!=SHA256:raise ValueError('Installed coding digest mismatch')
    for name in NOTICES:
        actual=subprocess.check_output(['mtype','-i',image,f'::/EFI/INFINITY/PAYLOAD/{name}'])
        if actual!=(ROOT/'docs/licenses'/name).read_bytes():raise ValueError('Installed coding notice mismatch')

# ------------------------=
# FUNC: main
# DESC: Requires the repository build lease for model acquisition, packaging and verification.
# ------------------=
def main():
    if os.environ.get('INFINITY_BUILD_KIT_ACTIVE')!='1':raise SystemExit('Use ./build-kit run python3 tools/coding-model.py ...')
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('command',choices=('ensure','package','verify-esp'));parser.add_argument('path',nargs='?')
    args=parser.parse_args()
    if args.command=='ensure':ensure()
    elif args.command=='package':package(Path(args.path))
    else:verify_esp(args.path)

if __name__=='__main__':main()

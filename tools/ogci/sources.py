"""Fetch only public diagnostic inputs and verify each source before use."""
import argparse
import json
from pathlib import Path
from urllib.request import urlopen
from hashlib import sha256

PARQUETS={
    'arc':'allenai/ai2_arc/resolve/210d026faf9955653af8916fad021475a3f00453/ARC-Challenge/test',
    'wino':'allenai/winogrande/resolve/01e74176c63542e6b0bcb004dcdea22d94fb67b5/winogrande_xl/validation',
    'mmlu':'TIGER-Lab/MMLU-Pro/resolve/b189ec765aa7ed75c8acfea42df31fdae71f97be/data/validation',
    'hella':'Rowan/hellaswag/resolve/218ec52e09a7e7462a5400043bb9a69a41d06b76/data/validation',
}

# ------------------------=
# FUNC: url
# DESC: Resolve only the assessment's predeclared external sources.
# ------------------=
def url(name):
    if name.endswith('.parquet'):
        return 'https://huggingface.co/datasets/'+PARQUETS[Path(name).stem]+'-00000-of-00001.parquet'
    if name.endswith('.grid'):
        return 'https://raw.githubusercontent.com/fchollet/ARC-AGI/master/data/evaluation/'+Path(name).stem+'.json'
    if name=='gsm.jsonl':
        return 'https://raw.githubusercontent.com/openai/grade-school-math/master/grade_school_math/data/test.jsonl'
    raise ValueError(name)

# ------------------------=
# FUNC: fetch
# DESC: Reject changed, missing or oversized public artifacts without overwriting a local file.
# ------------------=
def fetch(dest,offline):
    sources=json.loads(Path(__file__).with_name('ogci-v1.lock.json').read_text())['sources']
    dest.mkdir(parents=True,exist_ok=True)
    for name,digest in sources.items():
        path=dest/name
        if Path(name).name!=name:
            raise ValueError(name)
        if path.exists() or offline:
            data=path.read_bytes()
        else:
            with urlopen(url(name),timeout=45) as fh:
                data=fh.read(8*1024*1024)
        if sha256(data).hexdigest()!=digest:
            raise ValueError('source drift '+name)
        if not path.exists():
            with path.open('xb') as f:
                f.write(data)

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('directory',type=Path)
    p.add_argument('--offline',action='store_true')
    args=p.parse_args()
    fetch(args.directory,args.offline)

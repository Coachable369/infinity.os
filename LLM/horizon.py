"""Train a character n-gram encoder and small recurrent decimal transducer on CPU."""
import collections
import hashlib
import json
import os
from pathlib import Path
import re

import torch
from torch import nn
from torch.nn import functional as F

ROOT = Path(__file__).resolve().parent
WIDTH = 4096


# ------------------------=
# FUNC: features
# DESC: Hash boundary-aware character spans with exactly the same arithmetic as the Rust encoder.
# ------------------=
def features(text):
    text = ' '+' '.join(re.findall('[a-z]+|[#@+\u002d]', text.lower()))+' '
    ids = []
    for i in range(len(text)):
        h = 2166136261
        for j, c in enumerate(text[i:i+5]):
            h = ((h ^ ord(c))*16777619) & 0xffffffff
            if j >= 2:
                ids.append(h % WIDTH)
    return ids


# ------------------------=
# FUNC: language
# DESC: Learn utterance roles from varied paraphrases, counterexamples and the existing dialogue curriculum.
# ------------------=
def language():
    rows = collections.defaultdict(list)
    for line in (ROOT/'data/phrasing.tsv').read_text().splitlines():
        label, examples = line.split('\t')
        rows[label].extend(examples.split('|'))
    for i,line in enumerate((ROOT/'data/exchanges.tsv').read_text().splitlines()):
        for j, forms in enumerate(line.split('\t')[::2]):
            label = ('overload','deadline','start')[j] if i == 0 else f'x{i}_{j}'
            rows[label].extend(forms.split('|'))
    for i,line in enumerate((ROOT/'data/inquiry.tsv').read_text().splitlines()):
        rows[f'q{i}'].extend(line.split('\t')[0].split('|'))
    rows['other'].extend('hello|hi|goodbye|open the window|what color is the door|the bag is blue|actually it is green|what is my name|where is my book|my favorite color is orange|i need you to remember something|how old is he|multiply # by #|# times #|what is # divided by #|tell me what happened|turn the screen off|can you write code|i like it|i disagree|that is interesting|i am fine'.split('|'))
    labels = list(rows)
    samples = [(q, i) for i,k in enumerate(labels) for q in rows[k]]
    x = torch.zeros(len(samples), WIDTH)
    for i,(q,_) in enumerate(samples):
        for idx in features(q):
            x[i,idx] += 1
    x = F.normalize(x)
    y = torch.tensor([i for _,i in samples])
    w = nn.Parameter(torch.zeros(len(labels),WIDTH))
    opt = torch.optim.AdamW([w],lr=.12,weight_decay=.03)
    for _ in range(150):
        loss = F.cross_entropy(x@w.T,y)
        opt.zero_grad()
        loss.backward()
        opt.step()
    scale = w.detach().abs().max()/127
    quant = (w.detach()/scale).round().to(torch.int8)
    hits = int(((x@quant.float().T).argmax(1)==y).sum())
    return labels, quant.numpy().tobytes(), dict(examples=len(samples), train_correct=hits, scale=float(scale))


# ------------------------=
# FUNC: cell
# DESC: Fit one shared digit and carry predictor across the complete one-column transition space.
# ------------------=
def cell():
    x, y = [], []
    for mode in range(3):
        for a in range(10):
            for b in range(10):
                for carry in (-1,0,1):
                    value = (a+b, a-b, 2*b-a)[mode]+carry
                    x.append([a,10+b,21+carry,23+mode])
                    y.append(value+10)
    data = F.one_hot(torch.tensor(x),26).float().sum(1)
    target = torch.tensor(y)
    net = nn.Sequential(nn.Linear(26,96),nn.ReLU(),nn.Linear(96,30))
    opt = torch.optim.AdamW(net.parameters(),lr=.03)
    for step in range(800):
        scores = net(data)
        top = scores.topk(2).values
        if (scores.argmax(1)==target).all() and (top[:,0]-top[:,1]).min()>4:
            break
        loss = F.cross_entropy(scores,target)
        opt.zero_grad()
        loss.backward()
        opt.step()
    assert (scores.argmax(1)==target).all()
    return b''.join(t.detach().numpy().astype('<f4').tobytes() for t in net.parameters()), dict(
        transitions=len(x), steps=step, min_margin=float((top[:,0]-top[:,1]).min().detach()))


# ------------------------=
# FUNC: main
# DESC: Stage independent, fingerprinted CPU weights without reading evaluation cases or model replies.
# ------------------=
def main():
    torch.set_num_threads(2)
    torch.manual_seed(825)
    torch.use_deterministic_algorithms(True)
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    labels, encoder, text = language()
    digits, numeric = cell()
    out = {'roles.txt':('\n'.join(labels)+'\n').encode(),'encoder.bin':encoder,'cell.bin':digits}
    for name, blob in out.items():
        (folder/name).write_bytes(blob)
    report = dict(build=folder.name, device='cpu', torch=torch.__version__, seed=825, language=text, numeric=numeric,
                  files={k:hashlib.sha256(v).hexdigest() for k,v in out.items()},
                  inputs={f:hashlib.sha256((ROOT/f).read_bytes()).hexdigest() for f in
                          ('horizon.py','data/phrasing.tsv','data/exchanges.tsv','data/inquiry.tsv')})
    (folder/'training.json').write_text(json.dumps(report,indent=2)+'\n')
    print(folder, text, numeric)


if __name__=='__main__':
    main()

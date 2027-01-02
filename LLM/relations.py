"""Train CPU utterance roles and compile a compact WordNet relationship index."""
from collections import defaultdict
from pathlib import Path
import hashlib
import json
import os
import struct
import zipfile
import torch
import torch.nn.functional as F
from horizon import features

ROOT = Path(__file__).resolve().parent
ARCHIVE = Path('build/ariaes/wordnet.zip')
SHA = 'cbda5ea6eef7f36a97a43d4a75f85e07fccbb4f23657d27b4ccbc93e2646ab59'


# ------------------------=
# FUNC: lexicon
# DESC: Collect noun ancestors, synonyms and opposite senses directly from the pinned dictionary.
# ------------------=
def lexicon():
    if hashlib.sha256(ARCHIVE.read_bytes()).hexdigest()!=SHA:
        raise ValueError('unexpected dictionary')
    archive = zipfile.ZipFile(ARCHIVE)
    terms, edges, ranks = {}, defaultdict(list), defaultdict(list)
    for pos, tag in [('noun','n'),('adj','a'),('verb','v'),('adv','r')]:
        for raw in archive.read('wordnet/data.'+pos).decode('ascii').splitlines():
            if raw.startswith(' '):
                continue
            fields = raw.split('|')[0].split()
            key = tag+fields[0]
            end = 4 + 2*int(fields[3],16)
            terms[key] = [s.split('(')[0].lower() for s in fields[4:end:2]]
            for j in range(end+1,end+1+4*int(fields[end]),4):
                op,target,part,_ = fields[j:j+4]
                if op in ('@','@i','!','&','^','+'):
                    edges[key].append((op,part+target))
        for raw in archive.read('wordnet/index.'+pos).decode('ascii').splitlines():
            if raw.startswith(' '):
                continue
            f = raw.split()
            if f[0].isalpha() and 2<=len(f[0])<=24:
                ranks[f[0]].extend(tag+v for v in f[-int(f[2]):][:5])
    # General vocabulary. Keep words from ordinary English, including the lexicon's
    # less frequent senses. Multiword names are excluded from the compact index.
    common = set(ranks)
    names = sorted(common)
    ids = {w:i for i,w in enumerate(names)}
    encoded = bytearray()
    offsets = []
    for word in names:
        rel = [set(),set(),set(),set()]
        for sid in ranks[word]:
            rel[0].update(terms[sid])
            if sid[0]=='n':
                layer = {sid}
                for _ in range(10):
                    layer = {dst for s in layer for op,dst in edges[s] if op.startswith('@')}
                    if not layer:
                        break
                    for s in layer:
                        rel[2].update(terms[s])
            for op,s in edges[sid]:
                if op in ('^','+'):
                    rel[3].update(terms[s])
                if op=='!':
                    rel[1].update(terms[s])
                if op=='&':
                    rel[0].update(terms[s])
                    for o,t in edges[s]:
                        if o=='!':
                            rel[1].update(terms[t])
        offsets.append(len(encoded))
        encoded.extend(word.encode()+b'\0')
        for group in rel:
            indices = sorted(ids[v] for v in (group & common)-{word})
            encoded.extend(struct.pack('<H',len(indices)))
            for n in indices:
                encoded.extend(n.to_bytes(3,'little'))
    return struct.pack('<I',len(names))+struct.pack('<%dI'%len(names),*offsets)+encoded, len(names)


# ------------------------=
# FUNC: train
# DESC: Fit a character-span classifier from independent role descriptions with varied fillers.
# ------------------=
def train():
    torch.set_num_threads(2)
    torch.manual_seed(579)
    names, examples, targets = [], [], []
    for i,line in enumerate((ROOT/'data/relations.tsv').read_text().splitlines()):
        role,phrases = line.split('\t')
        names.append(role)
        for phrase in phrases.split('|'):
            for term in ['boat','gentle','pebble','machine','warm','artist','water','door','swiftly','word','dawn','']:
                examples.append(features(phrase.replace('@',term)))
                targets.append(i)
    x = torch.zeros(len(targets),4096)
    for row,ids in zip(x,examples):
        for index in ids:
            row[index]+=1
    x = F.normalize(x)
    y = torch.tensor(targets)
    weights = torch.nn.Parameter(torch.zeros(len(names),4096))
    opt = torch.optim.AdamW([weights],lr=.12)
    for _ in range(100):
        loss = F.cross_entropy(x@weights.T,y)
        opt.zero_grad()
        loss.backward()
        opt.step()
    q = (weights.detach()*127/weights.detach().abs().max()).round().to(torch.int8)
    return ('\n'.join(names)+'\n').encode(),q.numpy().tobytes(),len(y),int(((x@q.float().T).argmax(1)==y).sum())


# ------------------------=
# FUNC: main
# DESC: Stage model parameters, source fingerprints and a self-contained dictionary under the build ID.
# ------------------=
def main():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    names,weights,n,hits = train()
    vocab,count = lexicon()
    files = {'roles.txt':names,'roles.bin':weights,'words.bin':vocab}
    for name,data in files.items():
        (folder/name).write_bytes(data)
    meta = dict(build=folder.name,device='cpu',words=count,training_examples=n,train_hits=hits,
                wordnet=SHA,torch=torch.__version__,sha256={k:hashlib.sha256(v).hexdigest() for k,v in files.items()},
                inputs={k:hashlib.sha256((ROOT/k).read_bytes()).hexdigest() for k in
                        ['relations.py','horizon.py','data/relations.tsv']})
    (folder/'training.json').write_text(json.dumps(meta,indent=2)+'\n')
    print(folder,meta,flush=True)


if __name__=='__main__':
    main()

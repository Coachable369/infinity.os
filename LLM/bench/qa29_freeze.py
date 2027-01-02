"""Freeze independent knowledge, natural language and state-tracking assessments."""
import ast
import csv
import io
import random
import re
import tarfile
import zipfile
from collections import Counter

from qa26_history import ROOT,digest,read,require,save,output,audit26,folder,seal
from qa28_story import SOURCE
from language12 import normalized,table
import pyarrow.parquet as pq

DATA=ROOT.parent/'build/ariaes'
MGKT='bcf5b135ed1116c08da7470875f7f30d5d37118785a66c271c89198e12ceef24'
SNLI='4696deda851c4d2385f26b58f2e13f9ed9f08ea7b42a3f4c2b97a9d08448878c'


# ------------------------=
# FUNC: cohort
# DESC: Reconcile all answer selections to archived net scores before splitting any respondents.
# ------------------=
def cohort():
    path=DATA/'human/MGKT_data.zip'
    require(digest(path)==MGKT)
    with zipfile.ZipFile(path) as archive:
        text=archive.read('MGKT_data/codebook.txt').decode('ascii')
        items=ast.literal_eval(text[text.index('{'):text.rindex('}')+1])
        rows=csv.DictReader(io.StringIO(archive.read('MGKT_data/data.csv').decode('latin1')))
        scores=[]
        for row in rows:
            values=[]
            for i in range(1,33):
                s=row[f'Q{i}A']
                require(re.fullmatch(r'(?:A[0-9])*',s) and len(set(s[1::2]))==len(s)//2)
                v=sum(1 if c<'5' else -1 for c in s[1::2])
                require(v==int(row[f'Q{i}S']))
                values.append(v)
            scores.append(values)
    require(len(scores)==19218 and len(items)==32)
    random.Random(349725).shuffle(scores)
    dev=scores[:len(scores)//4]
    ref=scores[len(dev):]
    ids=sorted(range(32),key=lambda i:(sum(row[i] for row in dev),i))
    panels={}
    for name,indices in [('hard',ids[:16]),('other',ids[16:]),('all',ids)]:
        hist=Counter(sum(row[i] for i in indices) for row in ref)
        panels[name]=dict(indices=indices,hist=sorted(hist.items()),mean=sum(k*v for k,v in hist.items())/len(ref))
    require(panels['hard']['mean']<panels['other']['mean'])
    return items,panels


# ------------------------=
# FUNC: stories
# DESC: Remove normalized training, previous test and cross-task duplicates before sampling.
# ------------------=
def stories():
    rng=random.Random(349726)
    path=DATA/'r26/corpus.tar.gz'
    require(digest(path)==SOURCE)
    seen=set()
    for src in [folder(76537)/'external/inputs.json',folder(81411)/'inputs.json']:
        seen.update(normalized(q.split(' A) ')[0]) for q,n in read(src))
    with tarfile.open(path) as arc:
        for split in ('train','test'):
            for t in range(1,21):
                member,=[m for m in arc if '/en/qa'+str(t)+'_' in m.name and m.name.endswith('_'+split+'.txt')]
                data={}
                for line in arc.extractfile(member):
                    i,s=line.decode().strip().split(' ',1)
                    if i=='1':
                        facts=[]
                    if '\t' not in s:
                        facts.append(s)
                        continue
                    q,y,_=s.split('\t')
                    stem=' '.join(facts+[q.strip()])
                    key=normalized(stem)
                    if split=='train':
                        seen.add(key)
                    elif len(stem)<=460 and key not in seen:
                        data[key]=(stem,y)
                if split=='test':
                    options=sorted({y for stem,y in data.values()})
                    for key in rng.sample(sorted(data),8):
                        stem,y=data[key]
                        seen.add(key)
                        yield t,stem,y,rng.choice([v for v in options if v!=y])


# ------------------------=
# FUNC: inference
# DESC: Block cross-split premise overlap and balance labels and independent question frames.
# ------------------=
def inference():
    path=DATA/'snli-test.parquet'
    require(digest(path)==SNLI)
    blocked={normalized(p) for split in ['train','validation'] for p in table('snli-'+split)['premise'].to_pylist()}
    rng=random.Random(349727)
    rows=pq.read_table(path).to_pylist()
    rng.shuffle(rows)
    counts=[0,0,0]
    for row in rows:
        label=row['label']
        a,b=row['premise'],row['hypothesis']
        if label<0 or counts[label]>=(80,40,40)[label] or normalized(a) in blocked:
            continue
        if max(len(a),len(b))>180 or not (a+b).isascii() or re.search(r'[\r\n?"]',a+b):
            continue
        frame=counts[label]%4
        counts[label]+=1
        blocked.add(normalized(a))
        stem=(f'Given "{a}", does it follow that "{b}"?',
              f'Is "{b}" entailed by "{a}"?',
              f'We know "{a}". Can we conclude "{b}"?',
              f'Based on "{a}", is "{b}" necessarily true?')[frame]
        yield frame,stem,*(['Yes','No'] if label==0 else ['No','Yes'])
    require(counts==[80,40,40])


# ------------------------=
# FUNC: prepare
# DESC: Keep question keys, human norms and anonymous inputs in separate artifacts.
# ------------------=
def prepare(out):
    guard=audit26()
    items,panels=cohort()
    print({k:(v['mean'],max(v['hist'])) for k,v in panels.items()})
    rng=random.Random(349728)
    rows=[]
    for i in range(32):
        item=items[f'Q{i+1}']
        for j in range(10):
            stem=f'{item["text"]} Is "{item["A"+str(j)]}" one of them?'
            side=rng.randrange(2)
            rows.append(('knowledge',i,j,stem,'Yes','No',side,int(j>=5)^side))
    for tag,source in [('story',stories()),('language',inference())]:
        for i,(group,stem,a,b) in enumerate(source):
            for side in (0,1):
                rows.append((tag,group,i,stem,a,b,side,side))
    require(len(rows)==960)
    rng.shuffle(rows)
    questions=[]
    keys=[]
    for tag,group,i,stem,a,b,side,key in rows:
        x,y=(b,a) if side else (a,b)
        questions.append([f'{stem} A) {x} B) {y} Answer A or B.',0])
        keys.append([tag,group,i,side,key])
    for name,data in [('inputs',questions),('keys',keys),('norms',panels)]:
        save(out,name,data)
    lock={name:digest(out/(name+'.json')) for name in ('inputs','keys','norms')}
    require(guard==audit26())
    save(out,'lock',lock)
    print(lock,digest(out/'lock.json'))


if __name__=='__main__':
    prepare(output())

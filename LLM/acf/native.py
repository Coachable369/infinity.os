"""CPU adapter for immutable Ariaes states, lexical planes and individual quantized experts."""
from bench.archive_paths import run_file
import hashlib
import os
import re
import select
import struct
import subprocess
import time
from collections import Counter

import numpy as np

from versions import ROOT,read,paths
from verbal import Lexicon,STOP
from .graph import Edge,Graph

MODEL = read()['versions']['0.11.0']
WORKER = ROOT.parent/'build/cargo/release/acf-probe'

# ------------------------=
# FUNC: concepts
# DESC: Keep ordered concept identities, quantities and negation with a hard input bound.
# ------------------=
def concepts(text):
    if not isinstance(text,str) or len(text)>2048:
        raise ValueError('input quota')
    return tuple(dict.fromkeys(w for w in re.findall('[a-z0-9]+',text.lower())
        if len(w)<=32 and (w not in STOP or w in ('not','no','never'))))[:32]

# ------------------------=
# FUNC: unit
# DESC: Normalize finite projections without generating a direction for an empty input.
# ------------------=
def unit(x):
    return x/max(1e-8,float(np.linalg.norm(x)))

# ------------------------=
# FUNC: digest
# DESC: Verify immutable checkpoints with bounded streaming memory.
# ------------------=
def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f,'sha256').hexdigest()

class Native:
    # ------------------------=
    # FUNC: __init__
    # DESC: Load verified word tables and centroid rows, then start an isolated resident expert process.
    # ------------------=
    def __init__(self):
        bank,model = paths(MODEL)
        self.lex = Lexicon(run_file(model),MODEL['model'])
        self.centers = np.fromfile(bank/'core.bin',dtype='<f4',count=512*128,offset=52).reshape(512,128)
        self.worker = subprocess.Popen([WORKER,run_file(model),bank/'core.bin',MODEL['bank']],
                                       stdin=subprocess.PIPE,stdout=subprocess.PIPE,bufsize=0)
        try:
            if self.receive(1,time.monotonic()+12)!=b'\1':
                raise RuntimeError('unverified native worker')
        except BaseException:
            self.close()
            raise

    # ------------------------=
    # FUNC: close
    # DESC: Release the CPU process and both pipes, including interrupted sessions.
    # ------------------=
    def close(self):
        self.worker.stdin.close()
        self.worker.stdout.close()
        try:
            self.worker.wait(timeout=1)
        except subprocess.TimeoutExpired:
            self.worker.kill()
            self.worker.wait()

    # ------------------------=
    # FUNC: receive
    # DESC: Enforce a deadline on the binary protocol and discard an incomplete stream.
    # ------------------=
    def receive(self,count,end):
        p = self.worker
        buf = bytearray()
        while len(buf)<count:
            if not select.select([p.stdout],[],[],max(0,end-time.monotonic()))[0]:
                p.kill()
                raise TimeoutError('expert deadline')
            block = os.read(p.stdout.fileno(),count-len(buf))
            if not block:
                raise RuntimeError('expert exited')
            buf.extend(block)
        return bytes(buf)

    # ------------------------=
    # FUNC: request
    # DESC: Return a detached float32 state and debit remote work against the caller's remaining budget.
    # ------------------=
    def request(self,tag,data,meter=None):
        if meter and not meter.allow(1024):
            return None
        start = time.monotonic_ns()
        deadline = start/1e9+2
        if meter:
            deadline = min((meter.wall+meter.cap.wall_ms*1000000)/1e9,
                           start/1e9+meter.cap.cpu_ms/1000-(time.process_time_ns()-meter.cpu+meter.native_ns)/1e9)
        try:
            self.worker.stdin.write(struct.pack('<H',tag)+data)
            if self.receive(1,deadline)==b'\0':
                return None
            x = np.frombuffer(self.receive(512,deadline),'<f4')
            if not np.isfinite(x).all():
                raise ValueError('invalid state')
            return x
        finally:
            if meter:
                meter.native_ns += time.monotonic_ns()-start

    # ------------------------=
    # FUNC: encode
    # DESC: Let the original transformer initiate exploration when at least one token is in vocabulary.
    # ------------------=
    def encode(self,text,meter=None):
        data = text.lower().encode('ascii','replace')[:512]
        return self.request(32768+len(data),data,meter)

    # ------------------------=
    # FUNC: apply
    # DESC: Activate only one requested expert and record its actual identity.
    # ------------------=
    def apply(self,index,x,meter=None):
        if type(index)!=int or not 0<=index<512 or x.shape!=(128,) or not np.isfinite(x).all():
            raise ValueError('invalid specialist state')
        if meter:
            if index in meter.specialists or len(meter.specialists)>=meter.cap.experts:
                return None
            meter.specialists.append(index)
        return self.request(index,x.astype('<f4').tobytes(),meter)

    # ------------------------=
    # FUNC: route
    # DESC: Rank immutable centroids without evaluating dormant expert weights.
    # ------------------=
    def route(self,x,exclude=()):
        scores = np.einsum('ij,j->i',self.centers,x)
        scores[list(exclude)] = -np.inf
        return int(np.argmax(scores))

    # ------------------------=
    # FUNC: semantic
    # DESC: Pool the resident lexical context plane. Keep this space separate from expert activations.
    # ------------------=
    def semantic(self,text):
        ids = [self.lex.lookup(self.lex.words,w) for w in concepts(text)]
        values = [self.lex.vectors[i,96:].astype('f') for i in ids if i is not None]
        return unit(sum(map(unit,values))) if values else np.zeros(200,'f')

# ------------------------=
# FUNC: source_graph
# DESC: Discover associations through source example co-occurrences and actual centroid routes.
# ------------------=
def source_graph(native,records):
    counts = Counter()
    for subject,explanation,example in records:
        start = concepts(subject)
        end = concepts(explanation+' '+example)
        state = native.encode(subject+' '+explanation)
        route = None if state is None else 's:'+str(native.route(state))
        for w in start:
            a = 'c:'+w
            for t in end:
                if t!=w:
                    counts[a,'c:'+t] += 2
                    counts['c:'+t,a] += 1
            if route:
                counts[a,route] += 3
                counts[route,a] += 2
    graph = Graph()
    for (a,b),n in counts.most_common():
        if len(graph.rows.get(a,{}))<32 and graph.size<graph.limit:
            graph.add(Edge(a,b,'any','source',min(.95,.45+.14*n),.8,cost=.65 if b.startswith('s:') else .05))
    return graph

# ------------------------=
# FUNC: sources
# DESC: Load the existing public training records, excluding all profiles and benchmark paths.
# ------------------=
def sources():
    return [tuple(line.split('\t')) for name in ('world','dialogue')
            for line in (ROOT/'data'/(name+'.tsv')).read_text().splitlines() if line.strip()]

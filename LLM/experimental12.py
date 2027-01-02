"""Explicit, local Ariaes 0.12 research configuration. No registration or promotion."""
from bench.archive_paths import run_file
from release_compat import current_pins
import hashlib
import json
import subprocess

import numpy as np
import torch

from activation import Graph
from contextual import Specialist,parse
from narrative import Events
from verbal import Lexicon,alignment,content,predict,terms
from versions import ROOT,read,paths

RESULT = ROOT/'bench/results/context12'
BIN = ROOT.parent/'build/cargo/release/assess'

# ------------------------=
# FUNC: checked
# DESC: Verify immutable inputs before deserializing tensor or graph data.
# ------------------=
def checked(path,pin):
    with path.open('rb') as stream:
        if hashlib.file_digest(stream,'sha256').hexdigest()!=pin:
            raise ValueError(f'changed input: {path.name}')
    return path

# ------------------------=
# FUNC: lexical_margin
# DESC: Treat exact equivalence as stricter than graded similarity and preserve corroborated direct links.
# ------------------=
def lexical_margin(lex,weights,q,prior):
    pair = terms(q)
    if not pair:
        return prior
    a,b,sign = pair
    value = predict(lex,weights,q)
    if not value:
        return prior
    if ' mean the same as ' in q.lower():
        if sign*value<=0 or sign*prior>0 or lex.features(a,b)[3]:
            return prior
    return value

class Research:
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind the CPU-only specialists to the recorded Ariaes checkpoint and matching manifests.
    # ------------------=
    def __init__(self):
        torch.set_num_threads(1)
        entry = read()['versions']['0.11.0']
        bank,model = paths(entry)
        self.command = [BIN,run_file(model),bank/'core.bin',entry['bank'],'joint']
        self.lex = Lexicon(run_file(model),entry['model'])
        self.words = read(checked(ROOT/'bench/results/candidate12/head.json',
            'ec3f07c04eec829383560156e0e005997ab0c01879e70c8bf80dbf2b7bea7a11'))['weights']
        self.solution = read(checked(RESULT.parent/'candidate12/fit.json',
            '8338fd8473421aadd3628fba17a778cf7b8e76adf2cff35c6114b424d481dff1'))['weights']
        fit,story,act = [read(RESULT/(name+'.json')) for name in ('fit','story','activation')]
        if (fit['weights']!=act['context'] or fit['weights']!=story['context']
                or fit['parent']!=entry['model'] or fit['device']!='cpu'):
            raise ValueError('mismatched experimental components')
        checked(RESULT/'story.json',act['story'])
        for name,pin in [('contextual',fit['encoder']),('narrative',story['code']),('activation',act['code'])]:
            file = name+'.py'
            checked(ROOT/file,current_pins({file:pin})[file])
        self.net = Specialist(self.lex,checked(ROOT/'runs'/fit['build']/'context.pt',fit['weights']),entry['model'])
        self.events = Events(checked(ROOT/'runs'/story['build']/'events.npz',story['events']))
        with np.load(checked(ROOT/'runs'/act['build']/'credit.npz',act['credit']),allow_pickle=False) as data:
            self.graph = Graph(self.events,data['credit'])
        self.weights = np.array(act['fits']['candidate']['weights'][:16])

    # ------------------------=
    # FUNC: infer
    # DESC: Use the task semantics to route a structured request. Bound activation's influence on event logits.
    # ------------------=
    def infer(self,kind,p,a,b=''):
        if kind=='entails':
            return self.net.compare(kind,p,a)
        if kind=='solution':
            src = content(self.lex,p)
            return float((alignment(self.lex,src,content(self.lex,a))-
                          alignment(self.lex,src,content(self.lex,b)))@self.solution)
        features = self.events.features(self.lex,self.net,kind,p,a,b)
        correction = np.r_[features,self.graph.contrast(kind,p,a,b)]@self.weights
        return float(features[-1]+np.clip(correction,-.1,.1))

    # ------------------------=
    # FUNC: batch
    # DESC: Route a batch without labels, item numbers, benchmark identities or inter-question state.
    # ------------------=
    def batch(self,qs):
        if any('\n' in q or '\r' in q for q in qs):
            raise ValueError('one prompt per record')
        raw = subprocess.check_output(self.command,input=('\n'.join(qs)+'\n').encode())
        values = np.frombuffer(raw,dtype='<f4').astype(float).tolist()
        if len(values)!=len(qs) or not np.isfinite(values).all():
            raise ValueError('incomplete native response')
        for i,q in enumerate(qs):
            try:
                kind,p,a,b,sign = parse(q)
            except ValueError:
                values[i] = lexical_margin(self.lex,self.words,q,values[i])
            else:
                values[i] = sign*self.infer(kind,p,a,b)
        return values

if __name__=='__main__':
    import argparse
    parser = argparse.ArgumentParser(description='Ariaes experimental sentence comparison (CPU only)')
    parser.add_argument('relation',choices=['cause','effect','solution','entails'])
    parser.add_argument('premise')
    parser.add_argument('first')
    parser.add_argument('second',nargs='?')
    args = parser.parse_args()
    fields = [args.premise,args.first] + ([] if args.second is None else [args.second])
    if (args.relation=='entails')!=(args.second is None) or not all(s.strip() for s in fields):
        parser.error('use one hypothesis for entailment, two alternatives otherwise')
    value = Research().infer(args.relation,args.premise,args.first,args.second or '')
    options = ('no','yes') if args.relation=='entails' else ('B','A')
    print(json.dumps(dict(experimental=True,choice=options[value>0] if value else None,margin=value)))

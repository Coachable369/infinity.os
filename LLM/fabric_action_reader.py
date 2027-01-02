"""Opt-in experimental reader. Only structured solution requests can reach the extra action graph."""
import argparse
import gzip
import hashlib
import io
import json
from acf.reader import Reader
from acf.tasks import parse_task
from fabric_actions import Actions
from versions import ROOT

PATH = ROOT/'bench/results/acf/weights/actions-0.1.0.json.gz'
PACK = 'ccd7bfb1d6bb947e0db9c50a07e03b8acba8f4a4d4591249d423001d4d24b873'
PIN = 'a96db782120207a60edd327edeafb94800ddf9fc581583367a1599d023cbe57f'


class Checkpoint:
    # ------------------------=
    # FUNC: open
    # DESC: Authenticate the compressed data before bounded streaming decompression and payload verification.
    # ------------------=
    def open(self,mode):
        with PATH.open('rb') as f:
            raw = f.read(155295)
        if mode!='rb' or hashlib.sha256(raw).hexdigest()!=PACK:
            raise ValueError('invalid packaged action graph')
        return gzip.GzipFile(fileobj=io.BytesIO(raw),mode=mode)


class ActionReader(Reader):
    # ------------------------=
    # FUNC: __init__
    # DESC: Verify the local graph against the expected bank and model before enabling the research route.
    # ------------------=
    def __init__(self):
        super().__init__()
        try:
            self.actions,self.coef = Actions.load(self.native,Checkpoint(),PIN)
            self.routed = 0
        except BaseException:
            self.close()
            raise

    # ------------------------=
    # FUNC: batch
    # DESC: Dispatch on goal type alone. Leave ambiguous actions with the unchanged general reader.
    # ------------------=
    def batch(self,prompts):
        answers = [0.]*len(prompts)
        other = []
        for i,text in enumerate(prompts):
            if '\n' in text or '\r' in text:
                raise ValueError('one prompt per record')
            try:
                goal,_ = parse_task(text)
            except ValueError:
                goal = None
            if goal is not None and goal.output=='solution':
                choice = self.actions.choose(goal,self.coef)
                if choice is not None:
                    answers[i] = float(1-2*choice)
                    self.routed += 1
                    self.requests += 1
                    continue
            other.append(i)
        if other:
            rest = super().batch([prompts[i] for i in other])
            for i,v in zip(other,rest,strict=True):
                answers[i] = v
        return answers

if __name__=='__main__':
    parser = argparse.ArgumentParser(description='Opt-in Ariaes two-choice reasoning')
    parser.add_argument('prompt')
    args = parser.parse_args()
    reader = ActionReader()
    try:
        v = reader.batch([args.prompt])[0]
        print(json.dumps(dict(choice=None if not v else int(v<0),action_route=bool(reader.routed))))
    finally:
        reader.close()

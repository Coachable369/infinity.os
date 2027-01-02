"""CPU research reader. All new decisions are ephemeral and limited to unbound choice requests."""
from collections import defaultdict,Counter
from pathlib import Path
import re
from zipfile import ZipFile

from ard_reason import separate
from discourse_state import discourse,Finding,NUMBER
from sentence_inference import pair,UNSAFE
from story_induction import StoryReader


class Taxonomy:
    # ------------------------=
    # FUNC: __init__
    # DESC: Read only noun terms and parent edges from the local pinned lexical archive.
    # ------------------=
    def __init__(self,path):
        path=Path(path)
        with path.open('rb') as f:
            from hashlib import file_digest
            if file_digest(f,'sha256').hexdigest()!='cbda5ea6eef7f36a97a43d4a75f85e07fccbb4f23657d27b4ccbc93e2646ab59':
                raise ValueError('dictionary mismatch')
        self.parents={}
        self.terms=defaultdict(list)
        with ZipFile(path) as z, z.open('wordnet/data.noun') as stream:
            for line in stream:
                if line.startswith(b' '):
                    continue
                f=line.partition(b'|')[0].decode('ascii').split()
                end=4+2*int(f[3],16)
                for term in f[4:end:2]:
                    self.terms[term.replace('_',' ').lower()].append(f[0])
                self.parents[f[0]]=tuple(f[i+1] for i in range(end+1,end+1+4*int(f[end]),4)
                                         if f[i] in ('@','@i') and f[i+2]=='n')

    # ------------------------=
    # FUNC: member
    # DESC: Require positive ancestry with a bounded traversal, never infer negatives from omissions.
    # ------------------=
    def member(self,term,category):
        candidates={category}
        if category.endswith('s') and not category.endswith('ss'):
            candidates.add(category[:-1])
        if category.endswith('ies'):
            candidates.add(category[:-3]+'y')
        targets={x for word in candidates for x in self.terms.get(word,())}
        if not targets:
            return
        layer=set(self.terms.get(term,()))
        seen=set()
        for depth in range(10):
            if target:=layer & targets:
                return Finding('yes','taxonomy',(term,category,min(target),depth))
            seen.update(layer)
            if not layer or len(seen)>256:
                return
            layer={x for sid in layer for x in self.parents.get(sid,())}-seen

    # ------------------------=
    # FUNC: query
    # DESC: Interpret a singular membership question or a reference to an immediately preceding category.
    # ------------------=
    def query(self,text):
        if len(text)>320 or UNSAFE.search(text):
            return
        text=' '.join(text.lower().split())
        if m:=re.fullmatch(r'(?:which|who) (?:of )?these (?:are|were) ([a-z -]+)\? is "([^"]+)" one of them\?',text):
            category,term=m.groups()
        elif m:=re.fullmatch(r'is (?:an? |the )?([a-z -]+?) (?:a type of|a kind of|a|an) ([a-z -]+)\?',text):
            term,category=m.groups()
        else:
            return
        return self.member(term,category)


# ------------------------=
# FUNC: normalize
# DESC: Compare equivalent surface forms only after a complete semantic answer is available.
# ------------------=
def normalize(value):
    value=value.strip().rstrip('.').lower()
    if value in NUMBER:
        return str(NUMBER.index(value))
    if ',' in value:
        return ','.join(sorted(s.strip() for s in value.split(',')))
    return value


class Reading:
    # ------------------------=
    # FUNC: __init__
    # DESC: Reuse the versioned parent without modifying any model or profile.
    # ------------------=
    def __init__(self,reader,rules,language,taxonomy):
        self.parent=StoryReader(reader,rules)
        self.language=language
        self.taxonomy=taxonomy
        self.counts=Counter()

    # ------------------------=
    # FUNC: infer
    # DESC: Separate semantic estimates from state proofs, never treating confidence as independent evidence.
    # ------------------=
    def infer(self,stem,reason='unbound'):
        if not isinstance(stem,str) or len(stem)>1536 or not stem.isascii() or UNSAFE.search(stem):
            return
        if reason=='unbound':
            if self.language and (sentences:=pair(stem)):
                p=self.language.predict(*sentences)
                if p is not None and abs(p-.5)>=.15:
                    return Finding('yes' if p>.5 else 'no','entailment',(p,))
                return
            if self.taxonomy and (fact:=self.taxonomy.query(stem)):
                return fact
        if reason in ('unbound','no_unique_choice','case_collision') and '. ' in stem:
            return discourse(stem)

    # ------------------------=
    # FUNC: batch
    # DESC: Retain prior commitments and explicitly record every recovered choice and reason.
    # ------------------=
    def batch(self,lines):
        margins=self.parent.batch(lines)
        self.traces=self.parent.reader.traces
        self.counts.clear()
        for i,(q,v,t) in enumerate(zip(lines,margins,self.traces,strict=True)):
            if i in self.parent.proofs:
                t.update(final=v,reading=self.parent.proofs[i],changed=True)
                self.counts['projection']+=1
            if v:
                continue
            stem,options=separate(q)
            if len(options)!=2 or not all(options):
                continue
            finding=self.infer(stem,t['semantic']['reason'])
            if not finding:
                continue
            labels=[normalize(x) for x in options]
            value=normalize(finding.value)
            if labels.count(value)!=1:
                continue
            v=1.-2*labels.index(value)
            margins[i]=v
            t.update(final=v,changed=True,reading=vars(finding))
            self.counts[finding.operation]+=1
        return margins

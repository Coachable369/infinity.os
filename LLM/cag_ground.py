"""Data-only grounding. A score proposes a comparison. Independent constraints decide validity."""
from dataclasses import asdict
from itertools import permutations
import json
import re
from cag import Frame,checked,same_law
from cag_model import load,probability,structural_features


# ------------------------=
# FUNC: inspect_concept
# DESC: Provide a bounded diagnostic of public lexical evidence and candidate senses.
# ------------------=
def inspect_concept(model,word,context=()):
    checked(context)
    f = model.frame(word)
    ids = set(model.senses.get(word,()))
    for cue in context:
        overlap = ids.intersection(model.senses.get(cue,()))
        if overlap:
            ids = overlap
    return dict(frame=asdict(f),interpretations=sorted(ids),clarify=len(ids)!=1,
                question='Which meaning do you intend?' if len(ids)!=1 else None,
                channels=f.encode(model.metric).tolist())


# ------------------------=
# FUNC: status
# DESC: Refuse contradictory evidence and missing requirements before propagating a claim.
# ------------------=
def status(f,observed=(),absent=()):
    yes,no = set(checked(observed)),set(checked(absent))
    if yes & no or set(f.requires)&set(f.excludes):
        return 'conflict'
    if yes.intersection(f.excludes) or no.intersection(f.requires):
        return 'inapplicable'
    if set(f.requires)-yes or set(f.excludes)-no:
        return 'unknown'
    return 'valid'


# ------------------------=
# FUNC: match
# DESC: Keep a learned affinity separate from verification of roles, units and supplied preconditions.
# ------------------=
def match(model,a,b,observed=(),absent=()):
    for f in (a,b):
        state = status(f,observed,absent)
        if state!='valid':
            return state,0.
    if a.quantities or b.quantities:
        if sorted(a.quantities)!=sorted(b.quantities):
            return 'unknown',0.
    if a.relations!=b.relations:
        return 'unsupported',0.
    if a.law or b.law:
        score = float(probability(structural_features(a,b,model.metric),model.structural)) if model else 0.
        return ('equivalent' if same_law(a,b) else 'unsupported'),score
    if a==b:
        return 'identical',1.
    if model is None:
        return 'unknown',0.
    features = model.features(a.entity,b.entity)
    if features[2]:
        return 'opposed',0.
    score = model.compare(a.entity,b.entity)
    if score and (set(a.properties)^set(b.properties) or len(model.senses.get(a.entity,()))>1):
        return 'clarify',score
    return ('possible' if score else 'related' if any(features[3:6]) else 'unknown'),score


# ------------------------=
# FUNC: isomorphic
# DESC: Check every edge under a single bijection within a seven-node search bound.
# ------------------=
def isomorphic(first,second):
    if max(len(first),len(second))>32:
        raise ValueError('edge budget')
    src,dst = [sorted({v for edge in row for v in edge}) for row in (first,second)]
    if len(src)>7 or len(dst)>7 or not src:
        raise ValueError('vertex budget')
    if len(src)!=len(dst) or len(first)!=len(second):
        return False
    target = sorted(second)
    for perm in permutations(dst):
        replace = dict(zip(src,perm))
        if sorted((replace[i],replace[j]) for i,j in first)==target:
            return True
    return False


# ------------------------=
# FUNC: causal
# DESC: Check asserted directed relationships in a restricted fact grammar without inferring intervention from correlation.
# ------------------=
def causal(text):
    claims,denied,yes,no = [],set(),set(),set()
    for sentence in text.lower().strip().rstrip('.').split('. '):
        predicate = re.fullmatch(r'(\w+) (causes|does not cause|correlates with) (\w+)(?: if (\w+))?',sentence)
        prop = re.fullmatch(r'(\w+) is (present|absent)',sentence)
        if prop:
            (yes if prop[2]=='present' else no).add(prop[1])
        elif predicate:
            a,r,b,c = predicate.groups()
            if r=='does not cause' and not c:
                denied.add((a,b))
            elif r=='causes':
                claims.append(Frame(a,relations=((a,r,b),),requires=(c,) if c else ()))
            elif r!='correlates with':
                return None
        else:
            return None
    if yes & no:
        return 'conflict'
    valid = set()
    for claim in claims:
        if status(claim,tuple(yes),tuple(no))=='valid':
            a,_,b = claim.relations[0]
            if (a,b) in denied:
                return 'conflict'
            valid.add(f'{a} causes {b}')
    return next(iter(valid)) if len(valid)==1 else 'unknown' if not valid else None


# ------------------------=
# FUNC: law_frame
# DESC: Parse labeled formulas independently of the identity or topic of their objects.
# ------------------=
def law_frame(text,roles):
    name,sep,law = text.strip().lower().partition(':')
    if not sep:
        raise ValueError('unlabeled law')
    return Frame(name.replace(' ','_'),roles=roles,law=law.strip())


# ------------------------=
# FUNC: decide
# DESC: Compare explicit alternatives only in supported controlled language. Return no vote for unparsed inputs.
# ------------------=
def decide(prompt,model=None,mode='full'):
    if len(prompt)>2048:
        return 0
    chunks = re.split(r'\s+[AB]\)\s+',prompt.removesuffix(' Answer A or B.'))
    if len(chunks)!=3:
        return 0
    stem,*options = chunks
    try:
        if 'Positive inputs.' in stem and 'Roles ' in stem and 'equivalent' in stem:
            terms = stem.split('Roles ',1)[1].split('.',1)[0].split(', ')
            pairs = [term.split(' to ') for term in terms]
            if any(len(pair)!=2 for pair in pairs):
                return 0
            src,dst = zip(*pairs)
            base = law_frame(stem.split('. ',1)[0],src)
            results = [match(model,base,law_frame(s,dst)) for s in options]
            if mode=='metric':
                tests = [score>.5 for _,score in results]
            else:
                tests = [state=='equivalent' for state,_ in results]
        elif mode=='metric':
            return 0
        elif 'directed edge' in stem and '>' in stem:
            rows = [re.findall(r'(\w+)\s*>\s*(\w+)',s) for s in [stem,*options]]
            tests = [isomorphic(rows[0],r) for r in rows[1:]]
        elif ' causes ' in stem or ' correlates with ' in stem:
            verdict = causal(stem.rsplit('. ',1)[0])
            tests = [s.strip().lower()==verdict for s in options]
        else:
            return 0
        return int(tests[0])-int(tests[1])
    except ValueError:
        return 0


if __name__=='__main__':
    import sys
    print(json.dumps(inspect_concept(load(),sys.argv[1],tuple(sys.argv[2:]))))

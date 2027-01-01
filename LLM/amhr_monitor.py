"""Bounded sidecar admission. Preserve spelling and source offsets outside the native vocabulary."""
from dataclasses import dataclass
import re

TOKEN=re.compile(r"[a-zA-Z][a-zA-Z0-9_]*|[0-9]+|[^\s]")
CUES=re.compile(r'\b(?:before|after|earliest|latest|precede[sd]?|follow[sed]*|order|first|last|every|each|all|implies|only|maps?|function|feeds?|connects?|links?|sends?|points|supplies|toggle|flip|switch|reflect|mirror|rotate|turn|above|below|left|right|faster|slower|heavier|lighter|earlier|later)\b',re.I)

@dataclass(frozen=True)
class Admission:
    stem:str
    symbols:tuple
    spans:tuple
    issues:tuple
    active:bool

# ------------------------=
# FUNC: admit
# DESC: Identify scope, unsupported terms and absent predictions without consuming options.
# ------------------=
def admit(stem,lexicon,prior=0):
    if not isinstance(stem,str) or not stem or len(stem)>2048 or not stem.isascii():
        return Admission('',(),(),('scope',),False)
    if not CUES.search(stem):
        return Admission(stem,(),(),('other_task',),False)
    tokens=list(TOKEN.finditer(stem))
    if len(tokens)>192 or any(len(t[0])>64 for t in tokens):
        return Admission('',(),(),('budget',),False)
    ids={}
    spans=[]
    for t in tokens:
        word=t[0]
        if word[0].isalpha() and word.lower() not in lexicon:
            index=ids.setdefault(word,len(ids))
            spans.append((t.start(),t.end(),index))
    if len(ids)>48:
        return Admission('',(),(),('budget',),False)
    issues=[]
    if len(ids)>1:
        issues.append('unknown_entities')
    if not prior:
        issues.append('no_prediction')
    if stem.count('?')>1:
        return Admission(stem,tuple(ids),tuple(spans),('multiple_queries',),False)
    return Admission(stem,tuple(ids),tuple(spans),tuple(issues),True)

# ------------------------=
# FUNC: risks
# DESC: Distinguish unsupported claims, disagreement and missing information in interpreter traces.
# ------------------=
def risks(review):
    flags=set()
    if review.get('disagreement'):
        flags.add('disagreement')
    for branch in review.get('branches',()):
        if branch.get('state') in ('missing','ambiguous','conflict','insufficient'):
            flags.add(branch['state'])
        if branch.get('valid') and not branch.get('proof') and branch.get('state')!='refuted':
            flags.add('unproved')
        if branch.get('confidence',0)>.9 and not branch.get('valid'):
            flags.add('overconfidence')
    return sorted(flags)

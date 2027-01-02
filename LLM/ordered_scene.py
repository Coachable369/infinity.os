"""Compositional queries on explicitly described, ordered groups of entities."""
from dataclasses import dataclass
import re

from discourse_state import Finding
from semantic_roles import ART, WORD, HEDGE
from semantic_state import singular
from sentence_inference import UNSAFE

NOUN=rf'{WORD}(?: {WORD}){{0,3}}'
CONTAINER=rf'(?:on|in|along|across) {ART}{NOUN}'
ORDERING=r'(?:from )?(left to right|right to left|front to back|back to front|first to last|last to first)'
OPPOSITE={'right to left','back to front','last to first'}
LABELS=('first','second','third','fourth','fifth','sixth','seventh','eighth','ninth','tenth')
BLOCKED=set('the a an and or unknown each both some all every several other another between left right from only beside any without two three four five six seven eight nine ten'.split())


@dataclass(frozen=True)
class Scene:
    members:tuple
    axis:str
    taxonomy:object

    # ------------------------=
    # FUNC: locate
    # DESC: Accept only unique whole descriptions or unique head-noun references.
    # ------------------=
    def locate(self,name):
        matches=[i for i,item in enumerate(self.members) if item==name or item.endswith(' '+name)]
        if len(matches)==1:
            return matches[0]

    # ------------------------=
    # FUNC: reference
    # DESC: Resolve one bounded ordinal, relative or nearest-neighbor description in the correct axis.
    # ------------------=
    def reference(self,text):
        if m:=re.fullmatch(rf'(?:the )?({"|".join(LABELS)}|last) (?:\w+)(?: from the (left|right|front|back))?',text):
            ordinal,side=m.groups()
            if side and side not in self.axis.split():
                return
            position=LABELS.index(ordinal) if ordinal!='last' else len(self.members)-1
            if position>=len(self.members):
                return
            i=len(self.members)-1-position if side in ('right','back') else position
            category=text.split()[1+int(text.startswith('the '))]
            if category in ('object','item','one','person','element') or self.members[i].split()[-1]==category:
                return i
            return
        if m:=re.fullmatch(rf'(?:(?:the )?(?:object|item|one|person) (?:that is )?)?(?:immediately |directly |just )?(?:to the |on the )?(left of|right of|before|after|behind|in front of) {ART}({NOUN})',text):
            rel,name=m.groups()
            if ('left' in rel or 'right' in rel) and 'left' not in self.axis:
                return
            if rel in ('behind','in front of') and 'front' not in self.axis:
                return
            i=self.locate(name)
            if i is None:
                return
            delta=-1 if rel in ('left of','before','in front of') else 1
            adjacent=i+delta
            if not 0<=adjacent<len(self.members):
                return
            if not re.search(r'\b(?:directly|just|immediately)\b',text) and 0<=adjacent+delta<len(self.members):
                return
            return adjacent
        if m:=re.fullmatch(rf'(?:(?:the )?(?:item|object|one|person) )?(?:directly )?between {ART}({NOUN}) and {ART}({NOUN})',text):
            a,b=map(self.locate,m.groups())
            if a is not None and b is not None and abs(a-b)==2:
                return (a+b)//2
            return
        return self.locate(text.removeprefix('the '))

    # ------------------------=
    # FUNC: query
    # DESC: Separate identification from property projection, checking attribute type against local evidence.
    # ------------------=
    def query(self,q):
        if m:=re.fullmatch(r'what colou?r (?:is|was) (.+)',q):
            index=self.reference(m[1])
            if index is None or not self.taxonomy:
                return
            value=self.members[index].split()
            if len(value)>=2 and self.taxonomy.member(value[0],'color'):
                return Finding(value[0],'scene_property',(self.axis,index,self.members[index]))
        elif m:=re.fullmatch(r'(?:who|what|which (?:item|person|object)) (?:is|was|comes|stands|sits) (.+)',q):
            index=self.reference(m[1])
            if index is not None and self.members[index]!=m[1].removeprefix('the '):
                return Finding(self.members[index],'scene_reference',(self.axis,index,self.members[index]))
        elif m:=re.fullmatch(rf'how many (\w+) (?:are |stand |sit )?(?:to the |on the )?(left of|right of|before|after) {ART}({NOUN})',q):
            kind,rel,name=m.groups()
            index=self.locate(name)
            if index is None or (rel.endswith(' of') and 'left' not in self.axis):
                return
            subset=self.members[:index] if rel in ('left of','before') else self.members[index+1:]
            if kind not in ('items','objects','elements') and any(x.split()[-1]!=singular(kind) for x in self.members):
                return
            return Finding(str(len(subset)),'scene_count',(self.axis,index,subset))


# ------------------------=
# FUNC: ordered_scene
# DESC: Build an ordered scene only with an explicit direction, a complete list and no hidden updates.
# ------------------=
def ordered_scene(stem,taxonomy):
    if (not isinstance(stem,str) or not 4<=len(stem)<=1536 or not stem.isascii() or
            not stem.isprintable() or not stem.endswith('?') or '?' in stem[:-1] or
            UNSAFE.search(stem) or HEDGE.search(stem)):
        return
    s=' '.join(stem.lower().split())[:-1]
    if HEDGE.search(s) or not re.search(ORDERING,s):
        return
    pieces=re.split(r'[.;] +',s)
    if len(pieces)!=2:
        return
    statement,q=pieces
    lead=rf'(?:{CONTAINER},? )?(?:there (?:are|is) |(?:we|i|you) (?:see|have) |(?:the )?(?:items|objects|order|sequence|lineup) (?:is|are):? )?'
    layout=r'(?:(?:arranged|ordered|lined up) (?:in a row )?)?'
    m=re.fullmatch(rf'{lead}{layout}{ORDERING}(?: as follows)?(?:,|:)? {lead}(.+)',statement)
    if not m:
        m=re.fullmatch(rf'(?:{CONTAINER} (?:are|is|there (?:are|is)) |(?:the )?(?:items|objects|order|sequence|lineup) (?:is|are) |(?:there (?:are|is)|(?:we|i|you) see) )(.+?) (?:arranged |ordered |lined up )?(?:in a row )?{ORDERING}',statement)
        if not m:
            return
        body,axis=m.groups()
    else:
        axis,body=m.groups()
    members=tuple(re.sub(r'^(?:the |a |an )','',x) for x in re.split(r', (?:and )?| and ',body))
    if not 2<=len(members)<=24 or len(set(members))!=len(members):
        return
    if any(not re.fullmatch(NOUN,x) or set(x.split())&BLOCKED for x in members):
        return
    if axis in OPPOSITE:
        members=members[::-1]
    return Scene(members,axis,taxonomy).query(q)

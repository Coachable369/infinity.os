"""Bounded, label-blind state shared by experimental dialogue and choice inference."""
from dataclasses import dataclass, field
import re

from acf.engine import Goal
from acf.graph import Budget
from ard import Edge, Scene
from ard_reason import separate
from ard_structure import paths
from cag import Frame
from discourse_state import Finding
from operation_math import CARD
from semantic_roles import ORDER, WORD, Scope
from roll_reader import RollReader
from record_query import project_table
from semantic_scene import parse_edge, relation_query, expand
from semantic_state import singular
from sentence_inference import UNSAFE
from verified_state import Reasoned, consistency, unique_choice, RESERVED, calendar_reason, WHEN

COUNT = dict(CARD, **dict(zip('thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty'.split(), range(13,21))))
NUMBER = r'(?:[0-9]{1,8}|' + '|'.join(COUNT) + ')'
ARG = rf'({WORD})'
THING = rf'({WORD}(?: {WORD}){{0,3}})'
PREFIX = re.compile(r'^(?:first|then|later|afterwards|finally|next|at first|initially|at the start|after that|lastly)(?:,|:)? ')
UNBOUND = RESERVED | {'without','if','unless','only','except','either','but','maybe','never','possibly','perhaps','might','could','would','this','that'}
TIME = r'(?:at the end(?: of the (?:day|exchanges|trades|swaps|game))?|finally|now|afterwards|after (?:all )?the (?:exchanges|trades|swaps))'
QUERY = r'(?:what|how|where|who|which|when|does|did|was|is|are|can|will|has) '


# ------------------------=
# FUNC: unpack
# DESC: Separate discourse framing, premises and query without accepting gaps or embedded instructions.
# ------------------=
def unpack(text):
    if (not isinstance(text,str) or not 4<=len(text)<=1536 or not text.isascii()
            or not text.isprintable() or UNSAFE.search(text) or '?' in text[:-1]):
        return
    s = ' '.join(text.split()).removesuffix('?').removesuffix('.')
    if not re.fullmatch(r"[a-zA-Z0-9 /,.:;'_\-]+",s):
        return
    parts = re.split(r'[.;] +',s)
    if not 2<=len(parts)<=33 or any(not p or len(p)>384 for p in parts):
        return
    # A speaker's spelling is identity-bearing, even when the surrounding grammar is folded.
    spellings = {}
    for term in re.findall(r'\b[A-Za-z][A-Za-z0-9_]*\b',s):
        if term.lower() not in {'a','the','is','are','in','who','what','which','after','before','does','at','all','it','they','then','and','he','she','how','where','this','that','first','last','now','an','there','today','yesterday','tomorrow','initially','later','next','finally'} and spellings.setdefault(term.lower(),term)!=term:
            return
    parts = [p.lower() for p in parts]
    parts[0] = re.sub(r'^(?:(?:context|facts|question|premises|story|scenario|q): |(?:please )?(?:consider|evaluate) the following (?:facts|statements|scenario|situation): )','',parts[0])
    q = re.sub(r'^(?:question|query|conclusion|q): ','',parts.pop())
    # A comma can join an opening context to its first assertion, but never discard an unknown premise.
    parts[0] = re.sub(r'^given (?:the following (?:facts|statements)|that)[:,]? ','',parts[0])
    if match:=re.fullmatch(r'(?:can you tell me|please tell me|find out) (whether|if) (\w+) (is|was) (.+)',q):
        q = f'{match[3]} {match[2]} {match[4]}'
    q = re.sub(rf'^{TIME},? ','',q)
    q = re.sub(r'^(?:so|therefore|given (?:this|these facts)|based on (?:this|these statements)),? (?='+QUERY+')','',q)
    # Resolve cloze-style ownership questions without needing the candidate completions.
    if missing:=re.fullmatch(rf"{ARG}(?:'s ({WORD}) is| (?:has|holds|owns|is holding|is carrying))(?: an?| the)?",q):
        q = ('which '+missing[2] if missing[2] else 'what')+' does '+missing[1]+' have'
    if not re.match(QUERY,q):
        return
    return tuple(PREFIX.sub('',p) for p in parts),q


# ------------------------=
# FUNC: count
# DESC: Decode bounded integer quantities independently of answer labels.
# ------------------=
def count(s):
    return int(s) if s.isdigit() else COUNT[s]


@dataclass
class Workspace:
    scope: Scope
    facts: tuple
    query: str
    graph: Scene = field(default_factory=Scene)
    actions: list = field(default_factory=list)
    audit: dict = field(default_factory=dict)

    # ------------------------=
    # FUNC: result
    # DESC: Preserve proof provenance and a structured snapshot without persisting user text.
    # ------------------=
    def result(self,value,kind):
        support = tuple((e.source,e.kind,e.target,e.negative) for e in self.graph.edges)
        self.audit.update(operation=kind,bindings=tuple(self.scope.evidence),relations=support,
                          events=tuple(self.actions))
        return Finding(str(value),'workspace_'+kind,support+tuple(self.actions))

    # ------------------------=
    # FUNC: quantities
    # DESC: Partition a population into exceptions and affected members with explicit unit checks.
    # ------------------=
    def quantities(self):
        if len(self.facts)!=2:
            return
        start,change = self.facts
        initial = re.fullmatch(rf'(?:(?:an? |the )?{WORD} (?:has|had|owns|keeps|holds)|there (?:are|were)) ({NUMBER}) {ARG}',start)
        delta = re.fullmatch(rf'all (?:but|except(?: for)?) ({NUMBER})(?: (?:of the )?(?!(?:were|are|have) ){ARG})? (?:were |are |have |have been )?(escape[ds]?|left|leave|departed|depart|broke|broken|removed|sold|lost|disappeared|destroyed|taken|died)',change)
        ask = re.fullmatch(rf'how many(?: (?!(?:were|are|have|still) ){ARG})? (?:are |were |have )?(?:still )?(left|remain|remained|remaining|escape[ds]?|departed|sold|removed|lost|destroyed|taken|died)',self.query)
        if not (initial and delta and ask):
            return
        n,k = count(initial[1]),count(delta[1])
        if k>n or any(unit and unit!=initial[2] for unit in (delta[2],ask[1])):
            return
        self.actions.append((initial[2],n,delta[3],n-k,'remaining',k))
        if ask[2] in ('remain','remained','remaining') or ask[2]=='left' and re.search(r' (?:are|were) ',self.query):
            return self.result(k,'partition')
        if ask[2]==delta[3]:
            return self.result(n-k,'partition')

    # ------------------------=
    # FUNC: testimony
    # DESC: Resolve explicit attribution and polarity before invoking the signed consistency graph.
    # ------------------=
    def testimony(self):
        clauses = []
        for fact in self.facts:
            m = re.fullmatch(rf'{ARG} (?:(?:says|said|states|reports|claims|asserts)(?: that|:)? {ARG} )?(lies|lied|is lying|is a liar|is dishonest|is honest|is truthful|tells the truth|told the truth|is telling the truth)',fact)
            if not m or m[1] in UNBOUND or m[2] in UNBOUND:
                return
            negative = m[3] in ('lies','lied','is lying','is a liar','is dishonest')
            clauses.append(m[1]+(' says '+m[2] if m[2] else '')+(' lies' if negative else ' is honest'))
            self.graph.edges.append(Edge(m[1],'endorses',m[2] or 'truth',negative=negative))
        query = re.sub(r'^(?:does|did) (\w+) tell the truth$',r'is \1 truthful',self.query)
        query = re.sub(r'^is (\w+) a liar$',r'is \1 dishonest',query)
        value = consistency(clauses,query)
        if value is not None:
            return self.result(value,'testimony')

    # ------------------------=
    # FUNC: possessions
    # DESC: Bind possessions, apply chronological exchanges and transfers, then query the resulting state.
    # ------------------=
    def possessions(self):
        owners = {}
        moving = False
        participants = set()
        for line in self.facts:
            # A coordinated introduction declares a set. Require every member to be bound.
            if not owners and not participants and (group:=re.fullmatch(
                    rf'({WORD}(?:(?:, |, and | and ){WORD}){{1,11}}) (?:are|each have|each hold) (?:each )?(?:holding |carrying )?(?:a |an )?({WORD})',line)):
                names = re.split(r', (?:and )?| and ',group[1])
                if len(names)!=len(set(names)) or set(names)&UNBOUND:
                    return
                participants = set(names)
                self.actions.append(('group',tuple(names),group[2]))
                continue
            if line.startswith('they ') and len(owners)==2 and not moving:
                line = ' and '.join(owners)+line[4:]
            if m:=re.fullmatch(rf'{ARG} and {ARG} (?:swap|exchange|trade|swapped|exchanged|traded)(?: (?:their )?{THING})?',line):
                a,b,kind = m.groups()
                if a==b or a not in owners or b not in owners:
                    return
                if kind and kind not in ('items','objects','things','possessions','belongings') and any(
                        singular(kind)!=owners[x].split()[-1] for x in (a,b)):
                    return
                owners[a],owners[b] = owners[b],owners[a]
                self.actions.append(('swap',a,b))
                moving = True
            elif m:=re.fullmatch(rf'{ARG} (?:gives|gave|hands|handed|passes|passed) (?:the |a |an )?{THING} to {ARG}',line):
                a,item,b = m.groups()
                if owners.get(a)!=item or b in owners or b in UNBOUND or b==a:
                    return
                owners[b] = owners.pop(a)
                self.actions.append(('transfer',a,item,b))
                moving = True
            elif not moving:
                for clause in re.split(r', (?:and )?| and ',line):
                    m = re.fullmatch(rf'{ARG} (?:has|had|held|holds|owns|starts with|begins with|carries|is holding|is carrying|was given|gets) (?:the |a |an )?{THING}',clause)
                    if not m or m[1] in owners or m[1] in UNBOUND or set(m[2].split()) & UNBOUND:
                        return
                    owners[m[1]] = m[2]
                    self.actions.append(('initial',m[1],m[2]))
            else:
                return
        if participants:
            _,_,kind = self.actions[0]
            bound = {event[1] for event in self.actions if event[0]=='initial'}
            if participants!=bound or any(item.split()[-1]!=kind for item in owners.values()):
                return
        if not owners or len(self.actions)>48:
            return
        q = re.sub(rf' {TIME}$','',self.query)
        if m:=re.fullmatch(rf'(?:what|which {ARG}) (?:does|is) {ARG} (?:now )?(?:have|hold|own|carry|holding|carrying)',q):
            item = owners.get(m[2])
            if item and (not m[1] or item.split()[-1]==m[1]):
                return self.result(item,'possession')
        if m:=re.fullmatch(rf'who (?:now )?(?:has|holds|owns|carries|is holding|is carrying) (?:the )?{THING}',q):
            matches = [who for who,item in owners.items() if item==m[1]]
            if len(matches)==1:
                return self.result(matches[0],'possession')

    # ------------------------=
    # FUNC: dependencies
    # DESC: Compose learned predicates, local definitions and typed constraints in one ARD scene.
    # ------------------=
    def dependencies(self,engine):
        if len(self.facts)>12:
            return
        last = None
        for raw in self.facts:
            if m:=re.fullmatch(rf'{ARG} (?:means|denotes|stands for) (.+)',raw):
                if not self.scope.define(m[1],m[2]):
                    return
                continue
            if raw.startswith(('it ','he ','she ','they ')):
                return
            if m:=re.fullmatch(r'(?:the )?(former|latter) (.+)',raw):
                if not last:
                    return
                raw = last[m[1]=='latter']+' '+m[2]
            rows = expand([raw])
            if not rows:
                return
            last = None
            for row in rows:
                edge = parse_edge(row,self.scope)
                if not edge or edge.kind not in ORDER|{'causes','association','owns','supports','feeds'}:
                    return
                if edge.source in UNBOUND or edge.target in UNBOUND:
                    return
                self.graph.edges.append(edge)
                if len(rows)==1:
                    names = re.fullmatch(rf'(?:the )?{ARG} .+ (?:the )?{ARG}',row)
                    last = names.groups() if names else None
        if not 1<=len(self.graph.edges)<=8:
            return
        links,denied,_ = paths(self.graph,extra_ordered=ORDER)
        if denied.intersection(links) or any(a==b and k in ORDER for a,k,b in links):
            self.audit['issue']='contradiction'
            return
        q = self.query
        # Resolve a nested description only when exactly one intermediate entity is supported.
        m = re.fullmatch(rf'(who|what|which) (.+?) (?:the (?:one|object|entity|item|person) (?:that|which|who) )(.+? {WORD})',q)
        if m:
            mid = relation_query('what '+m[3],self.scope,self.graph.edges)
            if not mid or mid.issue or type(mid.value)!=str:
                return
            q = m[1]+' '+m[2]+' '+mid.value
            self.actions.append(('bind',mid.value))
        if m:=re.fullmatch(r'(?:who|what|which (?:object|item|person|one)) (?:is|was|came|finished) (?:the )?([a-z]+)',q):
            k = self.scope.bind(m[1])
            if not k or k.lstrip('-') not in ORDER or not m[1].endswith('est'):
                return
            axis = k.lstrip('-')
            pairs = {(b,a) if k.startswith('-') else (a,b) for a,r,b in links if r==axis}
            nodes = sorted({x for e in self.graph.edges for x in (e.source,e.target)})
            if not 2<=len(nodes)<=10:
                return
            # The neural fabric orders witnesses. A winner still needs proof against every peer.
            if engine and pairs:
                goal = Goal(q,tuple(nodes),'analogy','relations',examples=tuple(sorted(pairs)[:8]))
                frame = Frame(nodes[0],relations=tuple((e.source,e.kind,e.target) for e in self.graph.edges if not e.negative))
                review = engine.activate(goal,frame=frame,budget=Budget(steps=3,experts=2,activations=24))
                self.audit['review'] = {k:review.stats.get(k) for k in ('specialists','bridges_used','cycles','junctions')}
                self.audit['review']['proposed'] = review.index
                if review.index is not None:
                    nodes.insert(0,nodes.pop(review.index))
            for rank,candidate in enumerate(nodes,1):
                self.audit['checked'] = rank
                if all(candidate==peer or (candidate,peer) in pairs for peer in nodes):
                    return self.result(candidate,'extremum')
            return
        result = relation_query(q,self.scope,self.graph.edges)
        if result and not result.issue and result.value is not None:
            value = result.value
            if type(value) is bool:
                value = 'yes' if value else 'no'
            return self.result(value,'relation')

    # ------------------------=
    # FUNC: solve
    # DESC: Dispatch by target shape, clearing incomplete candidate state before each alternative.
    # ------------------=
    def solve(self,engine=None):
        if ' date ' in self.query:
            anchors = []
            for fact in self.facts:
                match = re.fullmatch(r'(today|tomorrow|yesterday|the day (?:before yesterday|after tomorrow)) (?:is|was|will be|falls on) (.+)',fact)
                if not match or match[1] not in WHEN:
                    return
                anchors.append(match[1]+' is '+match[2])
            q = re.sub(r'^(what (?:is|was|will be) (?:the )?date) (?:on |of )?(?:the )?(day (?:before yesterday|after tomorrow))',r'\1 the \2',self.query)
            q = re.sub(r'^(what (?:is|was|will be) (?:the )?date) (?:one |a )?(day|week|year|month) (before|after|from) ',r'\1 1 \2 \3 ',q)
            q = re.sub(r' in (mm/dd/yyyy|yyyy-mm-dd) format$',r' in \1',q)
            try:
                date = calendar_reason(anchors,q)
            except (ValueError,OverflowError):
                return
            if date:
                self.actions.extend(('anchor',i) for i in range(len(anchors)))
                return self.result(date,'calendar')
            return
        if self.query.startswith('how many ') and (answer:=self.quantities()):
            return answer
        # The parent owns chronological inference and checks the original surface
        # forms. Retrying it after normalization loses identity and timing cues.
        if re.search(r'\b(?:truth|truthful|honest|dishonest|lying|lie|liar)\b',self.query):
            return self.testimony()
        if self.query.startswith(('what ','who ','which ')):
            answer = self.possessions()
            if answer:
                return answer
            self.actions.clear()
        return self.dependencies(engine)


class Integrated(Reasoned):
    """Share the verified runtime and its topic boundaries, never its benchmark inputs."""

    # ------------------------=
    # FUNC: __init__
    # DESC: Use the same authenticated language projection and frozen fabric as the release reader.
    # ------------------=
    def __init__(self,reader,*args,review=True,literal=False):
        super().__init__(reader,*args)
        self.runtime = reader.reader if isinstance(reader,RollReader) else reader
        self.review = review
        self.literal = literal

    # ------------------------=
    # FUNC: ground
    # DESC: Construct a fresh scene, checking the vocabulary revision on either side of interpretation.
    # ------------------=
    def ground(self,stem):
        if isinstance(stem,str) and stem.isascii() and stem.isprintable() and not UNSAFE.search(stem):
            if record:=project_table(stem):
                return record,dict(operation='records',schema=record.support[0])
        parts = unpack(stem)
        if not parts:
            return None,{'issue':'unsupported_frame'}
        lex = self.runtime.lang.lex
        if lex.index:
            lex.index.check()
        scope = Scope(self.runtime.roles,lex,self.literal)
        workspace = Workspace(scope,*parts)
        proof = workspace.solve(self.runtime.parent.base if self.review else None)
        if lex.index:
            lex.index.check()
        return proof,workspace.audit or {'issue':'insufficient_binding'}

    # ------------------------=
    # FUNC: infer
    # DESC: Preserve the previous reader for internal dispatch and every committed standalone answer.
    # ------------------=
    def infer(self,stem,reason=None):
        prior = super().infer(stem,reason)
        if reason is not None or prior:
            return prior
        return self.ground(stem)[0]

    # ------------------------=
    # FUNC: respond
    # DESC: Share the current topic's explicit observations and reset policy with conversational inference.
    # ------------------=
    def respond(self,text):
        runtime = self.runtime
        if isinstance(text,str) and text.endswith('?') and not text.startswith('/') and len(text)<=1536:
            if runtime.routing.index:
                runtime.routing.index.check()
            key = runtime.session.active
            standalone = bool(re.search(r'[.;] +',text))
            prefix = '' if standalone or not runtime.memory else runtime.contexts.get(key,'')
            if prefix is not None:
                proof,audit = self.ground((prefix+' '+text).strip())
                if proof or audit.get('issue')=='contradiction' or audit.get('clarification'):
                    if standalone:
                        runtime.contexts.pop(key,None)
                    if not proof:
                        return dict(route='clarify',reason=audit['issue'],workspace=audit,
                                    reply=audit.get('clarification','Which of the conflicting relationships should I use?'))
                    return dict(route='answer',value=proof.value,reason=proof.operation,
                                workspace=audit,reply=proof.value+'.')
        return runtime.respond(text)

    # ------------------------=
    # FUNC: ground_choices
    # DESC: Bind evidence without seeing labels and preserve the legacy comparison policy.
    # ------------------=
    def ground_choices(self,stem):
        return self.ground(stem)

    # ------------------------=
    # FUNC: compare_choices
    # DESC: Keep the original exact choice matcher unless the experimental reader opts in.
    # ------------------=
    def compare_choices(self,proof,options):
        return unique_choice(proof,options)

    # ------------------------=
    # FUNC: batch
    # DESC: Leave prior decisions untouched and bind only uniquely supported values after inference.
    # ------------------=
    def batch(self,lines):
        values = super().batch(lines)
        self.before_workspace = values.copy()
        cache = {}
        for i,(text,t) in enumerate(zip(lines,self.traces,strict=True)):
            if values[i] or t.get('semantic',{}).get('reason') not in ('unbound','missing','case_collision'):
                continue
            if ' A) ' not in text.partition(' B) ')[0] or len(text)>8192:
                continue
            stem,options = separate(text)
            if len(options)!=2:
                continue
            reused = stem in cache
            if not reused:
                if len(cache)>=256:
                    cache.clear()
                cache[stem] = self.ground_choices(stem)
            proof,audit = cache[stem]
            vote = self.compare_choices(proof,options)
            t['workspace'] = dict(audit,reused=reused,matched=vote is not None)
            if vote is None:
                continue
            values[i] = vote
            self.counts[proof.operation] += 1
            t.update(final=vote,route='answer',called=True,changed=True,reason=proof.operation,reading=vars(proof))
        return values

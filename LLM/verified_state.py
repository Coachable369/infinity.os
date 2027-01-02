"""Bounded, request-local proofs for closed expressions, assertions and ownership changes."""
import re
from collections import defaultdict, deque
from datetime import date, timedelta
from ard_reason import separate
from composition_reader import Composed
from discourse_state import Finding, PRONOUNS
from operation_math import expression
from semantic_roles import WORD
from sentence_inference import UNSAFE

NAME = rf'({WORD})'
STATUS = r'(tells the truth|is telling the truth|is truthful|is honest|lies|is lying|is dishonest)'
POSITIVE = {'tells the truth', 'is telling the truth', 'is truthful', 'is honest'}
CLAIM = rf'{NAME} (?:(?:says|states|claims|reports) (?:that )?{NAME} )?{STATUS}'
RESERVED = PRONOUNS | {'a', 'an', 'the', 'and', 'or', 'not', 'both', 'each', 'either', 'every', 'all', 'no', 'none'}
ITEM = rf'{WORD}(?: {WORD}){{0,3}}'
OWN = rf'{NAME} (?:has|holds|owns|carries|starts with|is holding|gets) (?:a |an |the )?({ITEM})'
SWAP = rf'{NAME} and {NAME} (?:swap|trade|exchange)(?: (?:their )?({ITEM}))?'
ACTION = r'(?:first|then|next|later|afterwards|finally|last|after that|at the start|initially),? '
WHEN = {'today':0, 'yesterday':-1, 'tomorrow':1, 'the day before yesterday':-2, 'the day after tomorrow':2}
ANCHOR = '|'.join(WHEN)
MONTHS = 'january february march april may june july august september october november december'.split()
COUNT = r'(?:\d{1,4}|a|an|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)'


# ------------------------=
# FUNC: calendar_date
# DESC: Decode absolute dates without locale assumptions for unlabeled ambiguous numeric dates.
# ------------------=
def calendar_date(s, us=False):
    if m := re.fullmatch(r'(\d{4})-(\d{2})-(\d{2})',s):
        return date(*map(int,m.groups()))
    if m := re.fullmatch(r'(\d{1,2})/(\d{1,2})/(\d{4})',s):
        if us or int(m[2])>12 or int(m[1])==int(m[2]):
            return date(int(m[3]),int(m[1]),int(m[2]))
    if m := re.fullmatch(r'([a-z]+) (\d{1,2}),? (\d{4})',s):
        return date(int(m[3]),MONTHS.index(m[1])+1,int(m[2]))


# ------------------------=
# FUNC: calendar_shift
# DESC: Apply elapsed intervals or civil calendar offsets without guessing invalid end-of-month conventions.
# ------------------=
def calendar_shift(day, count, unit):
    if unit in ('month','year'):
        year,month = divmod(day.year*12+day.month-1+count*(12 if unit=='year' else 1),12)
        return date(year,month+1,day.day)
    if unit=='hour':
        if count%24:
            return
        count //= 24
    return day+timedelta(days=count*(7 if unit=='week' else 1))


# ------------------------=
# FUNC: calendar_reason
# DESC: Reconcile independent day anchors before computing a relative date in the requested format.
# ------------------=
def calendar_reason(facts, query):
    us = query.endswith(' in mm/dd/yyyy')
    q = query.removesuffix(' in mm/dd/yyyy').removesuffix(' in yyyy-mm-dd')
    m = re.fullmatch(r'what (?:is|was|will be) (?:the )?date (?:of |on )?(.+)',q)
    if not m:
        return
    anchors = set()
    for fact in facts:
        pair = re.fullmatch(rf'({ANCHOR}) (?:is|was|will be) (.+)',fact)
        if not pair or not (day:=calendar_date(pair[2],us)):
            return
        anchors.add(day-timedelta(days=WHEN[pair[1]]))
    if len(anchors)!=1:
        return
    today = anchors.pop()
    if m[1] in WHEN:
        result = today+timedelta(days=WHEN[m[1]])
    elif delta := re.fullmatch(rf'({COUNT}) (day|week|month|year|hour)s? (?:(before|after|from) ({ANCHOR})|(ago|later))',m[1]):
        count,unit,direction,base,relative = delta.groups()
        words = 'zero one two three four five six seven eight nine ten eleven twelve'.split()
        n = int(count) if count.isdigit() else 1 if count in ('a','an') else words.index(count)
        if relative=='ago' or direction=='before':
            n = -n
        result = calendar_shift(today+timedelta(days=WHEN[base or 'today']),n,unit)
    else:
        return
    if result:
        return f'{result.month:02d}/{result.day:02d}/{result.year:04d}' if us else result.isoformat()


# ------------------------=
# FUNC: consistency
# DESC: Propagate signed assertions, including reverse edges, while checking every connected component.
# ------------------=
def consistency(facts, query):
    ask = re.fullmatch(rf'(?:does {NAME} (tell the truth|lie)|is {NAME} (truthful|honest|lying|dishonest|telling the truth))', query)
    if not ask:
        return
    target = ask[1] or ask[3]
    graph = defaultdict(list)
    for fact in facts:
        m = re.fullmatch(CLAIM, fact)
        if not m or m[1] in RESERVED or m[2] in RESERVED:
            return
        who, about, predicate = m.groups()
        # A truthful speaker endorses the proposition. A liar endorses its inverse.
        flip = predicate not in POSITIVE
        graph[who].append((about, flip))
        graph[about].append((who, flip))
    grounded = None
    assigned = {}
    for root in (None, *graph):
        if root in assigned:
            continue
        assigned[root] = True
        queue = deque([root])
        while queue:
            source = queue.popleft()
            for dest, flip in graph[source]:
                value = assigned[source] ^ flip
                if dest in assigned:
                    if assigned[dest] != value:
                        return
                else:
                    assigned[dest] = value
                    queue.append(dest)
        if root is None:
            grounded = assigned.get(target)
    if grounded is not None:
        negative = (ask[2] or ask[4]) in {'lie', 'lying', 'dishonest'}
        return 'yes' if grounded ^ negative else 'no'


# ------------------------=
# FUNC: exchange
# DESC: Apply permutations to unique holders, refusing undeclared participants and partial chronologies.
# ------------------=
def exchange(facts, query):
    holders = {}
    moving = False
    for line in facts:
        line = re.sub('^'+ACTION, '', line)
        if m := re.fullmatch(SWAP, line):
            a,b,kind = m.groups()
            if a == b or a not in holders or b not in holders:
                return
            if kind and kind not in ('items','objects','things','belongings') and not all(
                kind == holders[name].split()[-1]+'s' for name in (a,b)
            ):
                return
            moving = True
            holders[a],holders[b] = holders[b],holders[a]
            continue
        if moving:
            return
        for clause in re.split(r', (?:and )?| and ', line):
            m = re.fullmatch(OWN, clause)
            if not m or m[1] in holders or m[1] in RESERVED or set(m[2].split()) & (RESERVED | {'if','unless','except','without','never'}):
                return
            holders[m[1]] = m[2]
    if m := re.fullmatch(rf'what (?:does {NAME} (?:have|hold|own|carry)|is {NAME} holding)(?: now| at the end)?',query):
        return holders.get(m[1] or m[2])
    if m := re.fullmatch(rf'who (?:now )?(?:has|holds|owns|carries|is holding) (?:the )?({ITEM})',query.removesuffix(' now')):
        matches = [owner for owner,thing in holders.items() if thing == m[1]]
        if len(matches)==1:
            return matches[0]


# ------------------------=
# FUNC: derive
# DESC: Require a complete parse before considering any response labels.
# ------------------=
def derive(stem):
    if not isinstance(stem,str) or len(stem)>1536 or not stem.isascii() or not stem.isprintable() or UNSAFE.search(stem):
        return
    s = ' '.join(stem.lower().split()).removesuffix('?').removesuffix('.')
    if not s or re.search(r'\d{13}',s):
        return
    if re.fullmatch(r'(?:\d|[ ()+*=-]|true|false|and|or|not|is)+',s):
        try:
            value = expression(s)
        except (ArithmeticError,ValueError,SyntaxError,RecursionError):
            return
        if value is not None:
            return Finding(str(value).lower(),'closed_expression',(0,))
        return
    parts = re.split(r'[.;] ',s)
    if not 2 <= len(parts) <= 41:
        return
    facts,query = parts[:-1],parts[-1]
    op = exchange if query.startswith(('who ', 'what ')) else consistency
    if ' date ' in query:
        op = calendar_reason
    try:
        result = op(facts,query)
    except (ValueError,OverflowError):
        return
    if result is not None:
        return Finding(result,op.__name__,tuple(range(len(facts))))


# ------------------------=
# FUNC: unique_choice
# DESC: Match complete labels and refuse ambiguous aliases or two false alternatives.
# ------------------=
def unique_choice(proof, options):
    if not proof or len(options)!=2:
        return
    labels = [s.removesuffix('.').strip().lower() for s in options]
    if proof.operation=='closed_expression':
        if proof.value in ('true','false'):
            labels = [{'yes':'true','no':'false'}.get(x,x) for x in labels]
            if set(labels)!={'true','false'}:
                return
        else:
            if not all(re.fullmatch(r'[+-]?[0-9]{1,200}',x) for x in labels):
                return
            labels = [str(int(x)) for x in labels]
    if proof.operation=='consistency' and set(labels)!={'yes','no'}:
        return
    if all(labels) and labels.count(proof.value)==1:
        return 1.0 if labels[0]==proof.value else -1.0


class Reasoned(Composed):
    """Only complete proofs can challenge existing votes. Keep the previous margin for audit."""

    # ------------------------=
    # FUNC: infer
    # DESC: Share free-response semantics without changing internal fallback dispatch.
    # ------------------=
    def infer(self,stem,reason=None):
        if reason is None and (proof:=derive(stem)):
            return proof
        return super().infer(stem,reason)

    # ------------------------=
    # FUNC: batch
    # DESC: Apply exact verified implications after ordinary reading, caching only within this request.
    # ------------------=
    def batch(self,lines):
        values = super().batch(lines)
        self.before_reasoning = values.copy()
        cache = {}
        for i,(text,trace) in enumerate(zip(lines,self.traces,strict=True)):
            if len(text)>1536 or ' A) ' not in text or ' B) ' not in text:
                continue
            stem,options = separate(text)
            if len(options)!=2 or ' A) ' not in text.partition(' B) ')[0]:
                continue
            if stem not in cache:
                cache[stem] = derive(stem)
            proof = cache[stem]
            vote = unique_choice(proof,options)
            if vote is None:
                continue
            prior = values[i]
            trace['adjudication'] = dict(prior=prior,proof=vars(proof),changed=prior*vote<=0)
            self.counts[proof.operation] += 1
            if prior*vote<=0:
                values[i] = vote
                trace.update(final=vote,changed=True,reading=vars(proof),reason='verified_state')
        return values

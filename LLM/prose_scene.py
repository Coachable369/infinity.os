"""Bounded semantic frames for availability, object collections and their attributes."""
import re
from discourse_state import Finding
from operation_math import CARD
from semantic_roles import ART, WORD
from semantic_state import singular
from ordered_scene import Scene, NOUN, BLOCKED

CLOCK=r'(?:[01]?\d|2[0-3])(?::[0-5]\d)?(?: ?[ap]m)?'
SPAN=rf'(?:from |between )?({CLOCK}) ?(?:to|until|through|and|-|–) ?({CLOCK})'
PLACE=rf'{WORD}(?: {WORD}){{0,4}}'


# ------------------------=
# FUNC: minutes
# DESC: Convert twelve or twenty-four hour observations without guessing an unmarked meridiem.
# ------------------=
def minutes(value):
    m=re.fullmatch(r'(\d{1,2})(?::([0-5]\d))? ?(am|pm)?',value)
    if not m:
        return
    hour=int(m[1])
    if m[3]:
        if not 1<=hour<=12:
            return
        hour=hour%12+12*int(m[3]=='pm')
    elif not m[2] or hour>=24:
        return
    return hour*60+int(m[2] or 0)


# ------------------------=
# FUNC: interval
# DESC: Accept only ascending intervals within a single day.
# ------------------=
def interval(text):
    if m:=re.fullmatch(SPAN,text.strip().rstrip('.')):
        a,b=map(minutes,m.groups())
        if a is not None and b is not None and a<b:
            return a,b


# ------------------------=
# FUNC: available
# DESC: Intersect a single participant's observed schedule with opening and closing boundaries.
# ------------------=
def available(text):
    if not text.endswith('?') or not re.search(r'\b(?:when|times?|available|free|window)\b',text):
        return
    facts=re.split(r'[.;?] +',text[:-1])
    if not 3<=len(facts)<=30:
        return
    query=facts.pop()
    q=re.fullmatch(rf'(?:when|between (?:which|what) times|at what time) (?:could|can|did) ({WORD}) (?:have )?(?:go(?:ne)? to|visit(?:ed)?|reach) {ART}({PLACE})',query)
    if q:
        actor,dest=q.groups()
    elif q:=re.fullmatch(rf'(?:when (?:is|was) ({WORD}) (?:free|available)|what (?:time )?(?:slot|window) is available for ({WORD}))',query):
        actor,dest=q[1] or q[2],None
    else:
        return
    if actor in ('they','he','she','it','we','someone'):
        return
    lower=[]
    upper=[]
    busy=[]
    for fact in facts:
        fact=re.sub(r'^(?:today,? |we know that: |schedule: |observations: |then,? )','',fact)
        if dest and fact in (f'{actor} went to the {dest}',f'{actor} went to {dest}',f'{actor} visited the {dest}'):
            continue
        if dest and fact in ('between what times could they have gone','when could they have gone'):
            continue
        if m:=re.fullmatch(rf'{actor} (?:woke up|arrived|started work|was available|is available|starts work) (?:at|from) ({CLOCK})',fact):
            lower.append(minutes(m[1]))
        elif m:=re.fullmatch(rf'{actor} (?:leaves|left|finished work|finishes work|went to sleep|ends work) at ({CLOCK})',fact):
            upper.append(minutes(m[1]))
        elif dest and (m:=re.fullmatch(rf'{ART}{dest} (?:was |is )?(closed after|closed before|closes at|closed at|opens at|opened at) ({CLOCK})',fact)):
            (lower if m[1] in ('closed before','opens at','opened at') else upper).append(minutes(m[2]))
        elif m:=re.fullmatch(rf'{actor} (?:works|is working|is available|can work|was available) ((?:from|between) .+)',fact):
            bounds=interval(m[1])
            if not bounds:
                return
            lower.append(bounds[0])
            upper.append(bounds[1])
        elif m:=re.fullmatch(rf'(?:{WORD} (?:saw|observed|watched) )?{actor} (.+?) ((?:from|between) .+)',fact):
            activity,span=m.groups()
            pair=interval(span)
            if (not pair or not re.fullmatch(r'[a-z0-9 ,\x27-]{1,112}',activity)
                    or re.search(r'\b(?:free|available|open|before|after|except|until|unless|instead|maybe|or|and|not|from|between)\b',activity)
                    or (dest and re.search(r'\b'+dest+r'\b',activity))):
                return
            if not re.search(r'\b(?:busy|booked|occupied|unavailable|\w+ing|attended|met|worked|at|in)\b',activity):
                return
            busy.append(pair)
        else:
            return
    if not (lower and upper and busy) or None in lower+upper:
        return
    start,end=max(lower),min(upper)
    if start>=end:
        return
    cursor=start
    gaps=[]
    for a,b in sorted(busy):
        if a>=end:
            break
        if a>cursor:
            gaps.append((cursor,a))
        cursor=max(cursor,b)
    if cursor<end:
        gaps.append((cursor,end))
    if len(gaps)!=1:
        return
    a,b=gaps[0]
    value=f'{a//60:02d}:{a%60:02d} to {b//60:02d}:{b%60:02d}'
    return Finding(value,'available_window',(actor,dest,start,end,tuple(sorted(busy)),gaps[0]))


# ------------------------=
# FUNC: noun
# DESC: Canonicalize only the final plural head of a multiword noun phrase.
# ------------------=
def noun(name):
    head,_,tail=name.rpartition(' ')
    return (head+' '+singular(tail)).strip()


# ------------------------=
# FUNC: collection
# DESC: Count or filter an explicit inventory and resolve unique attribute references in a row.
# ------------------=
def collection(text,taxonomy):
    if not taxonomy or ',' not in text or not text.endswith('?'):
        return
    pieces=re.split(r'[.;] +',text[:-1])
    if len(pieces)!=2:
        return
    fact,q=pieces
    m=re.fullmatch(rf'(?:(?:on|in|along|across) {ART}({NOUN}),? )?(?:there (?:are|is)|(?:we|i|you) (?:see|have|notice)|(?:the )?(?:inventory|collection|list) (?:contains|includes)) (.+)',fact)
    if not m:
        return
    location,items=m.groups()
    row=re.fullmatch(r'(?:(?:a (?:group|set|bunch|collection) of |some )?(?:objects|things|items) (?:arranged |lined up |placed )?in a row|a row of (?:objects|items|things))[:,] (.+)',items)
    parts=re.split(r', (?:and )?| and ',row[1] if row else items)
    if not 2<=len(parts)<=32:
        return
    inventory=[]
    for part in parts:
        match=re.fullmatch(rf'(a|an|the|\d{{1,4}}|{"|".join(CARD)}) ({WORD}) ({NOUN})',part)
        if not match:
            return
        count,color,kind=match.groups()
        n=int(count) if count.isdigit() else CARD.get(count,1)
        if not n or not taxonomy.member(color,'color') or set(kind.split())&BLOCKED:
            return
        inventory.append((n,color,noun(kind)))
    colors={color for _,color,_ in inventory}
    kinds={name for _,_,name in inventory}
    if row and all(n==1 for n,_,_ in inventory):
        names=tuple(c+' '+k for _,c,k in inventory)
        if len(set(names))!=len(names):
            return
        q=q.replace('what is the color of ','what color is ').replace('what is the colour of ','what color is ')
        if ref:=re.search(r'\b(\w+) (?:object|item|thing)$',q):
            targets=[name for name in names if name.split()[0]==ref[1]]
            if len(targets)!=1:
                return
            q=q[:ref.start()]+targets[0]
        scene=Scene(names,'left to right',taxonomy)
        if proof:=scene.query(q):
            return proof
    if not re.search(r'\bhow many\b',q):
        return

    # ------------------------=
    # FUNC: select
    # DESC: Map typed property restrictions to complete inventory rows, refusing ambiguous words.
    # ------------------=
    def select(description):
        kind=noun(description)
        attribute=None
        if ' ' in kind and kind.split()[0] in colors:
            attribute,kind=kind.split(' ',1)
        if kind not in kinds and kind not in ('item','object','thing'):
            return
        return {i for i,(_,c,k) in enumerate(inventory)
                if (not attribute or attribute==c) and (kind not in kinds or k==kind)}

    allowed=set(range(len(inventory)))
    if removal:=re.fullmatch(rf'if (?:i|you|we) (?:remove|take away|discard) (?:all )?(?:the )?({NOUN})(?: from the ({NOUN}))?, (how many .+)',q):
        phrase,place,q=removal.groups()
        if place and place!=location:
            return
        deleted=select(phrase)
        if deleted is None:
            return
        allowed-=deleted
    if m:=re.fullmatch(rf'how many ({NOUN}?)(?: (?:are there|were there|remain|are left|remain on it|remain in it))?',q):
        phrase=m[1]
    elif m:=re.fullmatch(rf'how many ({NOUN}?) (?:are|were) (?:neither ({WORD}) nor ({WORD})|not ({WORD})|({WORD}))',q):
        phrase,a,b,negative,positive=m.groups()
        if not all(taxonomy.member(x,'color') for x in (a,b,negative,positive) if x):
            return
        allowed={i for i in allowed if (inventory[i][1]==positive if positive else inventory[i][1] not in (a,b,negative))}
    else:
        return
    wanted=select(phrase)
    if wanted is not None:
        return Finding(str(sum(inventory[i][0] for i in allowed&wanted)),'attribute_count',tuple(inventory))


# ------------------------=
# FUNC: calendar
# DESC: Normalize dated observations into unique day anchors and use existing civil calendar arithmetic.
# ------------------=
def calendar(text):
    from datetime import timedelta
    from verified_state import ANCHOR, COUNT, MONTHS, WHEN, calendar_date, calendar_reason
    if ' date ' not in text or not text.endswith('?'):
        return
    s=re.sub(r'\b([a-z]{3,4})\. (?=\d)',r'\1 ',text[:-1])
    parts=re.split(r'[.;] +',s)
    if not 2<=len(parts)<=6:
        return
    query=parts.pop().replace(' ago from today',' ago')
    anchors=set()
    for raw in parts:
        raw=re.sub(r'\b(\d{1,2})(?:st|nd|rd|th)\b',r'\1',raw)
        for name in MONTHS:
            raw=re.sub(r'\b'+name[:3]+r'\b(?= \d)',name,raw)
        raw=re.sub(r'\bsept\b(?= \d)','september',raw)
        delta=0
        if m:=re.fullmatch(rf'({ANCHOR}) (?:is|was|will be) (.+)',raw):
            delta=WHEN[m[1]]
            stamp=m[2]
        elif m:=re.fullmatch(rf'it (?:was|will be) (.+) ({COUNT}) (day|week)s? (ago|from now)',raw):
            stamp,n,unit,sign=m.groups()
            delta=(int(n) if n.isdigit() else CARD.get(n,1))*(7 if unit=='week' else 1)*(-1 if sign=='ago' else 1)
        elif m:=re.fullmatch(rf'(.+) (?:is|was|will be) ({ANCHOR})',raw):
            stamp,delta=m[1],WHEN[m[2]]
        else:
            return
        try:
            day=calendar_date(stamp,query.endswith(' in mm/dd/yyyy'))
            if not day:
                return
            anchors.add(day-timedelta(days=delta))
        except (ValueError,OverflowError):
            return
    if len(anchors)!=1:
        return
    day=next(iter(anchors)).isoformat()
    try:
        value=calendar_reason(['today is '+day],query)
    except (ValueError,OverflowError):
        return
    if value:
        return Finding(value,'relative_calendar',(day,query))

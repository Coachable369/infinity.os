"""Generic typed task adapters shared by the CLI and research controls."""
import re
from .graph import Graph,Edge
from .engine import Goal
from .native import concepts,unit

# ------------------------=
# FUNC: relations
# DESC: Accept only bounded directed links from a request, never executable commands or durable writes.
# ------------------=
def relations(items,domain):
    if len(items)>64:
        raise ValueError('relation quota')
    graph = Graph(64)
    for a,b in items:
        graph.add(Edge('c:'+a,'c:'+b,domain,'given',.95,.95,cost=.01))
    return graph

# ------------------------=
# FUNC: parse_task
# DESC: Parse explicit relations and choice prompts without access to answer keys.
# ------------------=
def parse_task(text):
    if len(text)>2048:
        raise ValueError('task quota')
    m = re.fullmatch(r'(.+) Which is the more likely (cause|effect|solution)\? A\) (.+) B\) (.+) Answer A or B\.',text)
    if m:
        p,k,a,b = m.groups()
        return Goal(p,(a,b),k),None
    m = re.fullmatch(r'Links: ([a-z0-9 >,]+)\. Avoid: ([a-z0-9, ]*)\. From ([a-z0-9]+) which is reachable\? A\) ([a-z0-9]+) B\) ([a-z0-9]+) Answer A or B\.',text)
    if m:
        links,avoid,start,a,b = m.groups()
        g = relations([item.strip().split('>') for item in links.split(',')],'query')
        return Goal(start,(a,b),'recall','query',forbidden=tuple(avoid.split())),g
    m = re.fullmatch(r'(.+) is to (.+) as (.+) is to which\? A\) (.+) B\) (.+) Answer A or B\.',text)
    if m:
        a,b,p,x,y = m.groups()
        return Goal(p,(x,y),'analogy',examples=((a,b),)),None
    raise ValueError('unsupported task')

# ------------------------=
# FUNC: decide_text
# DESC: Dispatch through one parser shared by all modes and supply an optional frozen reader margin.
# ------------------=
def decide_text(fabric,text,mode='full',prior=None,**kw):
    goal,context = parse_task(text)
    return fabric.decide(goal,context=context,mode=mode,prior=prior,**kw)

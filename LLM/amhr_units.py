"""Conservative normalization of typed units. Reject unknown scope before transformation."""
import re
from amhr_graph import COUNT
from amhr_binding import BLOCK

NUMBER='|'.join(w for w in COUNT if COUNT[w] and w not in ('double','once','twice','thrice'))
NUMBER_WORD=re.compile(rf'\b({NUMBER})(?= (?:times|degrees?|quarters?|halves|turns?|revolutions?)\b)')
ANGLE=re.compile(r'\b(?:(\d|a|an) )?(quarter|half|whole|full)(?:s)?(?:[- ](?:turn|rotation|circle|revolution)s?)?\b')
FLOW=re.compile(r'\b(?:sends?|routes?|carries|transmits?|delivers?|passes?|directs?) (?:the )?(?:water|signals?|current|data|power|energy|traffic|flow|fluid) (?:to|into)\b')
DOMAIN=re.compile(r'\b(?:turn|rotate|rotation|mirror|reflect|maps?|function|sequence|order|schedule|vertex|node|switch|toggle|flip)\b',re.I)

# ------------------------=
# FUNC: degrees
# DESC: Convert explicit fractions of a rotation and reject invalid multiplicities.
# ------------------=
def degrees(match):
    n=match[1]
    size={'quarter':90,'half':180,'full':360,'whole':360}[match[2]]
    angle=size*(int(n) if n and n.isdigit() else 1)
    return str(angle)+' degrees' if 0<angle<=360 else match[0]

# ------------------------=
# FUNC: normalize
# DESC: Translate units and surface variants only in the corresponding operator scope.
# ------------------=
def normalize(stem):
    if not stem.isascii() or len(stem)>1536 or not DOMAIN.search(stem) or BLOCK.search(stem):
        return stem
    text=stem.lower()
    if re.search(r'\b(?:maps|function|turn|rotate)\b',text):
        text=NUMBER_WORD.sub(lambda m:str(COUNT[m[1]]),text)
    if re.search(r'\b(?:turn|rotate)\b',text):
        text=ANGLE.sub(degrees,text)
        text=re.sub(r'\b(around|about) (?:zero|\(0, ?0\))(?=[.;?]|$)',r'\1 the origin',text)
        text=re.sub(r'\b(?:to the )?(left|right) by ',r'\1 ',text)
    if re.search(r'\b(?:node|vertex|graph|network)\b',text):
        text=FLOW.sub('feeds',text)
    if re.search(r'\b(?:before|after|follows?|precedes?)\b',text):
        text=re.sub(r'\b(?:chronological|temporal|time|processing|event) (order|sequence|schedule)\b',r'\1',text)
    if re.search(r'\b(?:switch|toggle|flip)\b',text):
        text=re.sub(r'\b(on|off) (?:at first|initially|at the start)(?=[.;])',r'\1',text)
        text=re.sub(r'\b(change|transition) between (?:two |a pair of )?(?:neighboring|consecutive|successive|adjacent|next) (?:digits|bits|symbols|values)\b',r'\1',text)
        text=re.sub(r'\b(?:what|which) (?:is (?:the |its )?)?(?:final )?state (?:after|following) the last (?:digit|bit|symbol|value)\?$', 'final state?',text)
    # Reject any case-fold collision between identifiers before lowercasing for compilation.
    names=re.findall(r'[A-Za-z][A-Za-z0-9_]*',stem)
    if len({w for w in names if w.lower() not in ('a','an','the','it','is','in','what','which','only','and','then','turn','rotation')})!=len(
        {w.lower() for w in names if w.lower() not in ('a','an','the','it','is','in','what','which','only','and','then','turn','rotation')}):
        return stem
    return text if text!=stem.lower() else stem

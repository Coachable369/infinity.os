"""Interpret small prose-delimited relations with an explicit schema, key and typed predicates."""
from dataclasses import dataclass
import re
from semantic_roles import WORD
from discourse_state import Finding

FIELD = rf'{WORD}(?: {WORD})?'
CELL = rf'(?:{FIELD}|-?[0-9]{{1,9}})'
DELIM = re.compile(r'\s*[,|]\s*')
OPS = {'less than':'lt','below':'lt','under':'lt','younger than':'lt','shorter than':'lt',
       'more than':'gt','over':'gt','above':'gt','older than':'gt','taller than':'gt',
       'greater than':'gt','at least':'ge','at most':'le','exactly':'eq'}
DIM = {'younger':'age','older':'age','taller':'height','shorter':'height',
       'youngest':'age','oldest':'age','shortest':'height','tallest':'height',
       'heaviest':'weight','lightest':'weight'}


# ------------------------=
# FUNC: fields
# DESC: Reject missing, malformed and inconsistent cell boundaries.
# ------------------=
def fields(row):
    cells=DELIM.split(row.strip().strip('|').strip())
    if 2<=len(cells)<=8 and all(re.fullmatch(CELL,c) for c in cells):
        return cells


@dataclass
class Records:
    columns: list
    rows: dict

    # ------------------------=
    # FUNC: project
    # DESC: Look up one value, rank a complete column or count rows satisfying a numeric condition.
    # ------------------=
    def project(self,q):
        if m:=re.fullmatch(rf'what is (?:the )?({FIELD}) (?:of|for) ({FIELD})',q):
            row=self.rows.get(m[2])
            if row and m[1] in self.columns:
                return row[self.columns.index(m[1])]
            return
        if m:=re.fullmatch(rf'(?:who|which {WORD}) (?:is|has) (?:the )?({WORD})(?: ({WORD}))?',q):
            rank,field=m.groups()
            if rank in DIM:
                field=DIM[rank]
            else:
                if rank not in ('lowest','highest','minimum','maximum','least','greatest'):
                    return
            pairs=self.numeric(field)
            if pairs:
                best=(min if rank in ('lowest','minimum','least','lightest','shortest','youngest') else max)(pairs.values())
                winners=[k for k,v in pairs.items() if v==best]
                if len(winners)==1:
                    return winners[0]
            return
        m=re.fullmatch(rf'how many {WORD} (?:are |have |have an? |with )?(?:({WORD})(?: of| is)? )?({"|".join(OPS)}) (-?\d{{1,9}})(?: years old)?',q)
        if not m:
            return
        field,phrase,number=m.groups()
        dimension=DIM.get(phrase.split()[0])
        if field and dimension and field!=dimension:
            return
        pairs=self.numeric(field or dimension)
        if not pairs:
            return
        n=int(number)
        return str(sum({'lt':v<n,'gt':v>n,'ge':v>=n,'le':v<=n,'eq':v==n}[OPS[phrase]] for v in pairs.values()))

    # ------------------------=
    # FUNC: numeric
    # DESC: Never compare mixed units or exclude a row that fails conversion.
    # ------------------=
    def numeric(self,field):
        if field in self.columns[1:]:
            i=self.columns.index(field)
            if all(re.fullmatch(r'-?\d+',row[i]) for row in self.rows.values()):
                return {k:int(row[i]) for k,row in self.rows.items()}


# ------------------------=
# FUNC: project_table
# DESC: Require a complete local table and replay explicit insertions and removals before projection.
# ------------------=
def project_table(text):
    if not (',' in text or '|' in text) or not text.endswith('?') or len(text)>1536:
        return
    s=' '.join(text.lower().split())[:-1]
    intro,sep,body=s.partition(': ')
    if sep:
        if (not re.fullmatch(r"(?:here is |this is |the following is |there is |below is )?(?:an? |the )?(?:table|list|dataset|records)(?: (?:of|for|about|with|describing) [a-z0-9 ,\-]{1,110})?",intro)
                or re.search(r'\b(?:not|except|without|ignore|only|unless|if|excluding)\b',intro)):
            return
    else:
        body=s
    match=re.search(r'(?:[.;] | )((?:which|who|what|how many) .+)$',body)
    if not match:
        return
    data,q=body[:match.start()],match[1]
    blocks=re.split(r'[.;] ',data)
    raw=blocks.pop(0)
    if '|' in raw and ',' not in raw:
        rows=[x.strip() for x in raw.split('||')]
    elif '|' in raw:
        rows=raw.strip('| ').split('|')
    else:
        rows=[raw]
        while blocks and ',' in blocks[0] and fields(blocks[0]):
            rows.append(blocks.pop(0))
    if not 2<=len(rows)<=33 or not (columns:=fields(rows.pop(0))):
        return
    if len(set(columns))!=len(columns) or not all(re.fullmatch(FIELD,c) for c in columns):
        return
    records=Records(columns,{})
    log=[]
    for row in rows:
        cells=fields(row)
        if not cells or len(cells)!=len(columns) or cells[0] in records.rows:
            return
        records.rows[cells[0]]=cells
    for block in blocks:
        if m:=re.fullmatch(rf'(?:remove|delete|exclude) (?:the row (?:for|named) )?({FIELD})',block):
            if not records.rows.pop(m[1],None):
                return
            log.append(('remove',m[1]))
        elif m:=re.fullmatch(r'(?:add|insert)(?: the row)? (.+)',block):
            cells=fields(m[1])
            if not cells or len(cells)!=len(columns) or cells[0] in records.rows:
                return
            records.rows[cells[0]]=cells
            log.append(('insert',cells[0]))
        else:
            return
    value=records.project(q)
    if value is not None:
        return Finding(value,'workspace_records',(tuple(columns),tuple(records.rows),tuple(log)))

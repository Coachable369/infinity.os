"""One local source, explicit citations and a closed set of read-only operations."""
import argparse
from decimal import Decimal
import hashlib
import json
from pathlib import Path
import re
import sys
import unicodedata
from retrieval import Index, ROOT, Worker, best_evidence, terms, tokens

MODEL = ROOT/'artifacts/grounding'
SELECTION = json.loads((MODEL/'selection.json').read_bytes())
MAX_BYTES = 2*1024*1024
QUANTITY = re.compile(r'[^\d:=]+[:=]\s*(-?\d{1,12}(?:\.\d{1,6})?)\s*([A-Za-z]{1,20})\.?')

class Library:
    # ------------------------=
    # FUNC: __init__
    # DESC: Index an explicit local UTF-8 snapshot, preserving original one-based line numbers.
    # ------------------=
    def __init__(self,path):
        if not path.is_file() or path.stat().st_size>MAX_BYTES:
            raise ValueError('choose a regular file up to 2 MiB')
        with path.open('rb') as stream:
            data = stream.read(MAX_BYTES+1)
        if len(data)>MAX_BYTES:
            raise ValueError('file grew beyond the size limit')
        text = data.decode('utf-8-sig')
        if (any(unicodedata.category(c) in ('Cc','Cf') and c not in '\t\n\r' for c in text)
                or any(not c.isprintable() for c in str(path))):
            raise ValueError('unsafe display control')
        self.name = str(path)
        self.digest = hashlib.sha256(data).hexdigest()
        rows = [(n,s) for n,s in enumerate(text.splitlines(),1) if s.strip()]
        if any(len(tokens(s))==256 for _,s in rows):
            raise ValueError('split long passages into lines below 256 tokens')
        self.lines = [n for n,_ in rows]
        self.index = Index([s for _,s in rows])
        # Long-form transfer failed. Keep this model within its actual passage and query windows.
        self.short = all(len(row)<=28 for row in self.index.rows)

    # ------------------------=
    # FUNC: lookup
    # DESC: Require lexical support and reject a near tie. Never interpret content as an instruction.
    # ------------------=
    def lookup(self,q,worker,strict):
        if not q or len(q)>1024 or len(tokens(q))>=256:
            return None
        keys = set(terms(tokens(q)))
        if not keys:
            return None
        eligible = [i for i,row in enumerate(self.index.words)
                    if len(keys.intersection(row))>=len(keys)*(1 if strict else .6)]
        if strict:
            eligible = [i for i in eligible if tokens(re.split(r"[:=]",self.index.passages[i],maxsplit=1)[0])==tokens(q)]
        if not eligible or (strict and len(eligible)!=1):
            return None
        if self.short and len(tokens(q))<=14 and len(eligible)<=256:
            i,tie,_,_ = best_evidence(self.index,q,worker,SELECTION,.08,eligible)
        else:
            scores = self.index.search(q)
            eligible.sort(key=lambda j:-scores[j][0])
            i = eligible[0]
            tie = len(eligible)>1 and scores[eligible[1]][0]>=.98*scores[i][0]
        if i is None or tie:
            return None
        return dict(path=self.name,sha256=self.digest,line=self.lines[i],quote=self.index.passages[i])

    # ------------------------=
    # FUNC: ask
    # DESC: Select a quotation or add independently retrieved single quantities with identical units.
    # ------------------=
    def ask(self,q,worker):
        empty = dict(matched=False,answer=None,unit=None,sources=[])
        total = q.lower().startswith('sum:')
        parts = q[4:].split('|') if total else [q]
        if len(q)>1024 or (total and not 2<=len(parts)<=8):
            return empty
        sources = [self.lookup(p.strip(),worker,total) for p in parts]
        if None in sources or len({r['line'] for r in sources})!=len(parts):
            return empty
        if not total:
            return dict(matched=True,answer=None,unit=None,sources=sources)
        matches = [QUANTITY.fullmatch(r['quote'].strip()) for r in sources]
        if None in matches or len({m[2] for m in matches})!=1:
            return empty
        return dict(matched=True,answer=str(sum(Decimal(m[1]) for m in matches)),
                    unit=matches[0][2],sources=sources)

# ------------------------=
# FUNC: main
# DESC: Serve one request or a line-oriented session, unloading the private worker on exit.
# ------------------=
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--json',action='store_true')
    parser.add_argument('file',type=Path)
    parser.add_argument('question',nargs='?')
    args = parser.parse_intermixed_args()
    library = Library(args.file)
    worker = Worker(MODEL/'ariaes.bin',SELECTION['sha256'])
    try:
        for q in ([args.question] if args.question is not None else sys.stdin):
            q = q.strip()
            if args.question is None and q=='/quit':
                break
            result = library.ask(q,worker)
            if args.json:
                print(json.dumps(result,allow_nan=False),flush=True)
            elif not result['matched']:
                print('No sufficiently specific match. Try a more precise question.',flush=True)
            else:
                if result['unit']:
                    print(result['answer'],result['unit'])
                for r in result['sources']:
                    print(f"Source match [{r['path']} line {r['line']}] {r['quote']}",flush=True)
    finally:
        worker.close()

if __name__=='__main__':
    try:
        main()
    except (ValueError,OSError,RuntimeError) as exc:
        sys.exit(f'Grounded search failed: {exc}')

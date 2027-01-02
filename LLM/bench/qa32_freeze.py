"""Seal disjoint source paragraphs and number-masked stories before candidate development."""
import random
from qa30_freeze import arithmetic,passages,normalized,DATA,PINS
from qa31_eval import prompts,folder,PIN,COMMITMENT,read,output,require,digest,save
from evidence_reader import separate


# ------------------------=
# FUNC: freeze
# DESC: Exclude old paragraph bodies, questions and arithmetic templates from the new draw.
# ------------------=
def freeze(out):
    for name,pin in PINS.items():
        require(digest(DATA/name)==pin)
    bodies=set()
    questions=set()
    stories=set()
    for src,pin in [(folder(85572),COMMITMENT),(folder(86456),PIN)]:
        for q,(label,g,i,side) in zip(prompts(src,pin),read(src/'keys.json'),strict=True):
            if label=='reading':
                body,question=separate(q)[0].removeprefix('Passage: ').rsplit(' Question: ',1)
                bodies.add(normalized(body))
                questions.add(normalized(question))
            else:
                stories.add(g)
    rng=random.Random(320170)
    rows=[]
    for label,source in [('reading',passages),('math',arithmetic)]:
        groups=set()
        i=0
        pool=source(rng,bodies,questions,640) if label=='reading' else source(rng)
        for g,text,a,b in pool:
            if label=='reading':
                parts=text.removeprefix('Passage: ').rsplit(' Question: ',1)
                body,q=map(normalized,parts)
                if body in bodies or q in questions:
                    continue
                bodies.add(body)
                questions.add(q)
            elif g in stories:
                continue
            else:
                stories.add(g)
            if len(text)+len(a)+len(b)>865:
                continue
            groups.add(g)
            for side,(x,y) in enumerate([(a,b),(b,a)]):
                line=f'{text} A) {x} B) {y} Answer A or B.'
                require(line.isascii() and line.isprintable() and len(line)<900)
                rows.append(([line,0],[label,g,i,side]))
            i+=1
            if i==96:
                break
        print(label,i,len(groups))
        require(i==96)
    rng.shuffle(rows)
    require(len({q for (q,_),k in rows})==384)
    save(out,'inputs',[q for q,k in rows])
    save(out,'keys',[k for q,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ['inputs','keys']})
    print(digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())

"""Balanced two-order adaptation of four public BIG-Bench Hard tasks, never used in training."""
import random
import sys
from qa14_base import ROOT,read,require,save,output,digest

PINS={
    'boolean_expressions':'ea6c754ec005e2d3f2d085d349a740f593b5764f32ea4638ffed4cfc0061b12a',
    'multistep_arithmetic_two':'c9d5a6433c9b78256422a15c78463949c8bec8d85607aa28b52d7234ad4a8595',
    'navigate':'b7944dfd3c81da5c4815bd75b00d6fa3c64140823498e78ed496f4c3d36f7f0d',
    'object_counting':'8acef14dbbdd40d2326ef7755750b6b5fe919fef06276af1bab3f1c297f022ff',
}


# ------------------------=
# FUNC: freeze
# DESC: Pick questions independently of outputs and choose numeric foils from the remaining answer pool.
# ------------------=
def freeze(out,replicate=False):
    rng=random.Random(350817)
    rows=[]
    for name,pin in PINS.items():
        path=ROOT.parent/'build/ariaes/r35'/(name+'.json')
        require(digest(path)==pin)
        data=read(path)['examples']
        answers=sorted({row['target'] for row in data})
        draw=rng.sample(data,32)
        if replicate:
            pool=[x for x in data if x['input'] not in {d['input'] for d in draw}]
            trial=random.Random(57340+len(rows))
            sample=trial.sample(pool,40)
        else:
            sample=draw
        for i,row in enumerate(sample):
            q=' '.join(row['input'].split('Options:')[0].split())
            y=row['target']
            n=(trial if replicate else rng).choice([a for a in answers if a!=y])
            for side,(a,b) in enumerate(((y,n),(n,y))):
                rows.append(([f'{q} A) {a} B) {b} Answer A or B.',0],[name,i,side]))
        if replicate:
            for x in draw:
                rng.choice([a for a in answers if a!=x['target']])
    rng.shuffle(rows)
    require(len(rows)==len({q for (q,_),k in rows})==(320 if replicate else 256))
    save(out,'inputs',[q for q,k in rows])
    save(out,'keys',[k for q,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ('inputs','keys')})
    print(digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output(),'--replicate' in sys.argv)

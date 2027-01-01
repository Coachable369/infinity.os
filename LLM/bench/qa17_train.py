"""Independent development examples. No import of the evaluation generator, items or solutions."""
import time
import random
import shutil
import numpy as np
from qa14_base import output,save,require,digest,ROOT,resource
from ard import encode,extract
from ard_memory import LABELS
from ard_model import Projection,basis
from ard_reason import infer

# Predicate supervision is restricted to single relations and two-step development examples.
# Vocabulary is generic. Object names, domains, rule programs and choice targets are not features.
CORPUS = {
 'above':'above|high over|higher up|positioned over|upward of|on top of|overhead|over|taller than',
 '-above':'below|lower than|beneath|under|underneath the surface of|under the level of|lower down than',
 'before':'before|precedes|beat|earlier in time|sooner than|comes first before|prior to|predates',
 '-before':'after|later in time|succeeds|follows|delayed until after|subsequent to|behind in time',
 'inside':'inside|within|occupies|kept inside|enclosed within|nested in|belongs inside|stored within',
 '-inside':'contains|surrounds|encloses|holds within|houses|includes|wraps around',
 'left':'left|leftward|west|westward|westwards|on the left side of',
 '-left':'right|east|rightward|eastwards|eastward|on the right side of',
 'feeds':'feeds into|feeds|provides|supplies energy to|powers|passes to|upstream|delivers current to',
 '-feeds':'powered by|fed by|receives from|depends for power on|draws from|downstream|supplied by',
 'causes':'causes|cause|trigger|makes|activates|induces|produces|initiates|sets off|leads to|brings on|responsible for',
 '-causes':'caused by|result of|triggered by|induced by|arises from|activated by|stems from|due to',
 'association':'correlates with|associated with|seen with|observed near|alongside|varies together with|coincides with|matches',
 'parent':'parent|father of|mother of|ancestor|gave birth to',
 '-parent':'child|offspring|daughter of|descendant of|son of',
 'heavier':'heavier|weighs more than|greater mass than|outweighs its rival|more massive than',
 '-heavier':'lighter|has less mass than|weighs less than|less heavy than',
 'property':'has color|has a texture|has shape|has material|has length',
 'unknown':'touches|resembles|walks by|opposes|reports|may or may not|has a theory about|possibly linked to|near|unrelated to|went to'
}
DEV = [('located above','above'),('below the level of','-above'),('ended before','before'),('started after','-before'),
       ('inside the boundary of','inside'),('surrounds completely','-inside'),('left of','left'),('right of','-left'),
       ('directly feeds','feeds'),('receives energy from','-feeds'),('repeatedly causes','causes'),
       ('usually caused by','-causes'),('often correlates with','association'),('biological parent','parent'),
       ('youngest child','-parent'),('much heavier','heavier'),('slightly lighter','-heavier'),('merely resembles','unknown')]


# ------------------------=
# FUNC: curriculum
# DESC: Grow from isolated assertions to noisy paraphrases, reverse roles, conditions and domain changes.
# ------------------=
def curriculum():
    rng = random.Random(71403)
    stages = [('',''),('generally ',''),('already ',' in sequence'),('usually ',''),
              ('sometimes ',''),('directly ',' at rest'),('typically ',' at work')]
    names = ['Maple','Pine','Pear','Alder','Ash','Rowan','Birch','Hazel']
    for stage,(prefix,suffix) in enumerate(stages):
        for label,phrases in CORPUS.items():
            for phrase in phrases.split('|'):
                a,b,c = rng.sample(names,3)
                span = prefix+phrase+suffix
                text = f'{a} {span} {b}.'
                if stage==2:
                    text += f' {b} {phrase} {c}.'
                elif stage==3:
                    text = f'{c} is blue. '+text
                elif stage==4:
                    text = f'{a} {span} {b} if {c} is present. {c} is absent.'
                elif stage>=5:
                    text = ('In the workshop, ' if stage==5 else 'On the prairie, ')+text
                for _,segment,_ in extract(text).spans:
                    yield stage,segment,label


# ------------------------=
# FUNC: train
# DESC: Fit a regularized phrase-to-role bridge and validate disjoint wording, role reversal and null predictions.
# ------------------=
def train(out):
    require(shutil.disk_usage(ROOT).free>536870912)
    start,cpu = time.monotonic(),time.process_time()
    data = list(curriculum())
    require(set(LABELS)==set(CORPUS))
    x = np.stack([encode(s) for _,s,_ in data]).astype(float)
    target = basis()[[LABELS.index(y) for _,_,y in data]]
    active = np.flatnonzero(np.any(x,axis=0))
    part = x[:,active]
    w = np.zeros((x.shape[1],target.shape[1]),'<f4')
    w[active] = np.linalg.solve(part.T@part+.5*np.eye(len(active)),part.T@target)
    path = out/'projection.bin'
    path.write_bytes(w.tobytes())
    pin = digest(path)
    model = Projection(path,pin)
    predictions = [(s,y,model(s)[:1]) for s,y in DEV]
    hits = sum(bool(p) and p[0][0]==y for _,y,p in predictions)
    record = dict(hash=pin,n=len(data),active=len(active),parameters=w.size,nonzero=int(np.count_nonzero(w)),
                  stages=[sum(i==k for i,_,_ in data) for k in range(7)],dev=predictions,hits=hits,
                  cpu=time.process_time()-cpu,wall=time.monotonic()-start,
                  rss=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    save(out,'fit',record)
    print({k:v for k,v in record.items() if k!='dev'})
    require(hits>=15 and min(record['stages'])>0)


if __name__=='__main__':
    train(output())

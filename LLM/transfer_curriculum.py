"""Additional examples for sparse continuation. No evaluation resources or prompts are loaded."""
import random
from corpus import words
from cognition import CHAINS, BINARY
from recall import EXTRA

# ------------------------=
# FUNC: expand
# DESC: Teach lexical bridges, transformations, grid symmetry, serial position and symbolic substitution.
# ------------------=
def expand(vocab,groups,cal):
    rng = random.Random(835817)
    index = {w:i for i,w in enumerate(vocab)}
    seen = {tuple(x) for rows in [*groups.values(),cal] for x,_,_ in rows}
    # ------------------------=
    # FUNC: add
    # DESC: Require a losslessly encodable example and disjoint training and calibration inputs.
    # ------------------=
    def add(domain,question,answer):
        tokens = words(question,True)
        if not set(tokens+[answer])<=index.keys():
            return
        x = [2]+[index[t] for t in tokens]+[3]
        if tuple(x) not in seen:
            groups.setdefault(domain,[]).append((x,[index[answer],4],question))
            seen.add(tuple(x))
    chains = CHAINS+EXTRA
    for a,b,c in chains:
        for w in [a,c]:
            negative = rng.choice([t[1] for t in chains if t[1]!=b])
            for other in [b,negative]:
                for fmt in ['same meaning {} and {}','{} is like {}','{} and {} are similar']:
                    add('bridges',fmt.format(w,other)+BINARY,'A' if other==b else 'B')
    for _ in range(1600):
        symbols = rng.sample('0123456789',8)
        p = rng.sample(range(4),4)
        v = p.copy()
        if rng.getrandbits(1):
            j,k = rng.sample(range(4),2)
            v[j],v[k] = v[k],v[j]
        first,second = symbols[:4],symbols[4:]
        example = ' '.join(first+['to']+[first[i] for i in p])
        target = ' '.join(second+['to']+[second[i] for i in v])
        add('reorder',example+' and '+target+BINARY,'A' if v==p else 'B')
        seq = rng.choices('0123456789',k=rng.randint(3,9))
        i = rng.randrange(len(seq))
        add('ordinal','list '+' '.join(seq)+' number '+str(i+1),seq[i])
        letters = rng.sample('abcdefghijklmnopqrstuvwxyz',9)
        add('mapping','list '+' '.join(letters)+' number '+str(i+1),letters[i])
        pixels = [rng.choice('01') for _ in range(16)]
        rotated = [pixels[4*(3-x)+y] for y in range(4) for x in range(4)]
        flip = rng.getrandbits(1)
        if flip:
            j = rng.randrange(16)
            rotated[j] = str(1-int(rotated[j]))
        add('grid','turn right '+' '.join(pixels)+' to '+' '.join(rotated)+BINARY,'B' if flip else 'A')
    return {k:len(groups[k]) for k in ('bridges','reorder','ordinal','mapping','grid')}

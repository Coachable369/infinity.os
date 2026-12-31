"""Calibrate pathways with training premises only. Leave the complete validation partition untouched."""
import hashlib
import os
import random
from language12 import normalized,table
from standard import ROOT,seal
from acf.engine import Goal
from acf.reader import Reader
from dam_causal import Causal,calibrate,evidence

# ------------------------=
# FUNC: source
# DESC: Separate calibration from later experience with a deterministic shuffle and unique premises.
# ------------------=
def source():
    blocked = set()
    for name in ('ecare-validation','piqa','snli-validation','rte','copa'):
        blocked.update(normalized(r.get('premise',r.get('goal'))) for r in table(name).to_pylist())
    rows = table('ecare-train').to_pylist()
    random.Random(92751).shuffle(rows)
    for r in rows:
        p,a,b = (r[k].strip() for k in ('premise','choice1','choice2'))
        key = normalized(p)
        if (key in blocked or not all(map(normalized,(p,a,b))) or max(len(p),len(a),len(b))>500
                or r['label'] not in (0,1) or r['question'] not in ('cause','effect')):
            continue
        blocked.add(key)
        yield Goal(p,(a,b),r['question'],r['question']),1-2*r['label']

# ------------------------=
# FUNC: fit
# DESC: Fit the four competing activation paths and validate by actual signed comparisons and round trip.
# ------------------=
def fit():
    dataset = list(source())
    examples = dataset[:2048]
    reader = Reader()
    try:
        samples = [(g.output,evidence(reader,g),y) for g,y in examples]
        data = calibrate(samples)
        pin = hashlib.sha256(data).hexdigest()
        head = Causal(data,pin)
        if any(sum(r['wins'])==0 or sum(r['losses'])==0 for r in head.rows.values()):
            raise ValueError('one-sided data')
        for (g,_),(_,v,_) in zip(examples,samples,strict=True):
            if Causal.rank(g,v,head)[0]!=-Causal.rank(g,-v,head)[0]:
                raise ValueError('asymmetric preference')
        folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        folder.mkdir()
        (folder/'causal.json').write_bytes(data)
        print(folder,pin,len(dataset),seal([(vars(g),y) for g,y in examples]),len(data))
    finally:
        reader.close()

if __name__=='__main__':
    fit()

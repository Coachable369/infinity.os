"""Independent retrieval audit. SimVerb-3500, Gerz et al. (2016), CC BY 4.0, see simverb.py."""
import secrets
import tempfile
import time
from zipfile import ZipFile
from qa14_base import output,save,require,digest,canonical
from simverb import ARCHIVE,SOURCE_SHA
from dam import Store,RIGHTS
from dam_learning import Learner,attest,observation
from dam_route import Index


# ------------------------=
# FUNC: run
# DESC: Score both directions across fixed groups of 16 without disclosing target terms or labels to storage.
# ------------------=
def run(out):
    require(digest(ARCHIVE)==SOURCE_SHA)
    with ZipFile(ARCHIVE) as z:
        rows = [s.split() for s in z.read('data/SimVerb-3000-test.txt').decode().splitlines()]
    save(out,'lock',dict(source=SOURCE_SHA,width=16,directions=2,labels=['SYNONYMS','ANTONYMS']))
    results = {}
    for label in ('SYNONYMS','ANTONYMS'):
        pairs = [(a,b) for a,b,_,_,relation in rows if relation==label]
        hits,other,times = [],[],[]
        for side in range(2):
            with tempfile.TemporaryDirectory(dir=out) as root:
                db = Store(root,'audit',secrets.token_bytes(32),RIGHTS)
                k = secrets.token_bytes(32)
                try:
                    learner = Learner(db,{'verified':k},lambda a,b:len(b)<=len(pairs))
                    rows_in = [observation('r:group'+str(i//16),'s:'+str(i),'language','semantic',
                                (p[side],),True,'term'+str(i)) for i,p in enumerate(pairs)]
                    for rev,start in enumerate(range(0,len(rows_in),128)):
                        batch = rows_in[start:start+128]
                        learner.learn(rev,batch,attest(k,'audit',rev,batch))
                    idx = Index(db)
                    for i,p in enumerate(pairs):
                        t = time.process_time_ns()
                        scores = idx.query('language',(p[1-side],)).biases('r:group'+str(i//16))
                        times.append(time.process_time_ns()-t)
                        wanted = 's:'+str(i)
                        best = max(scores,key=scores.get,default=None)
                        hits.append(int(best==wanted if label=='SYNONYMS' else wanted not in scores))
                        other.append(int(best is not None and best!=wanted))
                finally:
                    db.close()
        results[label] = dict(n=len(hits),correct=sum(hits),hits=hits,other=sum(other),cpu_ns=sum(times))
        print(label,len(hits),sum(hits),sum(other),sum(times))
    save(out,'lexical',results)


if __name__=='__main__':
    run(output())

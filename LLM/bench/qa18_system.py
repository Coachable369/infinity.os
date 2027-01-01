"""Intervention and verification probes on development language only."""
from qa18_base import *
from qa17_eval import Store,RIGHTS,Learner,propose,attest
from nsg_reader import SemanticReader,models,open_reader
import tempfile,secrets

# ------------------------=
# FUNC: exercise
# DESC: Compare one private interpretation before and after authorized evidence with identical questions.
# ------------------=
def exercise(out):
    parent=open_reader()
    pair=models()
    try:
        with tempfile.TemporaryDirectory(dir=out) as root:
            key=secrets.token_bytes(32)
            db=Store(root,'ard',secrets.token_bytes(32),RIGHTS)
            learn=Learner(db,{'verified':key},lambda a,b:len(b)<=8)
            before=SemanticReader(parent,pair,db)
            prompt='Storm dorvulates Fire. Does Storm cause Fire?'
            prior=before.examine(prompt)[1]
            events=[propose('dorvulates','causes',True,'test01')]
            learn.learn(0,events,attest(key,'ard',0,events))
            try:
                before.examine(prompt)
            except ValueError:
                pass
            else:
                require(False)
            current=SemanticReader(parent,pair,db)
            after=current.examine(prompt)[1]
            print(prior,after,current.examine(prompt)[0].scene)
            require(after.value is True and prior.value is not True and after.stats['experience']==1)
            turns=['Rain is above Sand.','Sand is above Water.','Is Rain above Water?']
            _,v,_=list(current.dialogue(turns))[-1]
            _,b,_=list(SemanticReader(parent,pair,db,bridges=False).dialogue(turns))[-1]
            _,none,_=list(SemanticReader(parent,pair,db,memory=False).dialogue(turns))[-1]
            _,number,_=current.examine('Two days yield four coins. Three days yield six coins. How many coins for five days?')
            data=dict(before=prior.value,after=after.stats,spatial=v.stats,no_bridge=b.stats,
                      no_memory=none.value,numeric=number.value,procedure=number.stats)
            save(out,'interventions',data)
            print(data)
            require(v.value is True and none.value is not True and not b.stats['bridges'] and
                    v.stats['bridges'] and after.stats['specialists']!=v.stats['specialists'] and
                    number.value==10 and 'cpp' in number.stats)
            db.close()
    finally:
        parent.base.base.close()

if __name__=='__main__':
    exercise(output())

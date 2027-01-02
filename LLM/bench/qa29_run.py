"""Blind CPU inference and historical replay for the unregistered reading experiment."""
import argparse
from pathlib import Path
from qa26_history import ROOT,output,audit26,require,read,save,metrics,digest,folder
from qa28_story import train
from pose_release import open_verified
from reader_release import resolve
from reading_experiment import Reading,Taxonomy
from sentence_inference import Entailment
from story_induction import StoryReader
from qa29_score import report,verify
from qa27_history import replay


# ------------------------=
# FUNC: run
# DESC: Bind every model and data source, collecting decisions before invoking the scorer.
# ------------------=
def run(out,form,weights,pin,mode):
    guard=audit26()
    save(out,'before',guard)
    verify(form)
    rules=train(out)
    require(digest(out/'projections.json')=='9f97dc0bf33f2fa992e846e5e3fb6af460c9d70eded4b196ff3e5012ff2ca6c8')
    _,release=resolve('0.13.0')
    rows=read(form/'inputs.json')
    require(len(rows)==960 and all(n==0 for q,n in rows))
    inputs=[q for q,n in rows]
    arms={}
    modes=['promoted','previous','state','full'] if mode=='compare' else ['full']
    try:
        for name in modes:
            start=metrics()
            reader=open_verified(release)
            try:
                if name=='promoted':
                    model=reader
                elif name=='previous':
                    model=StoryReader(reader,rules)
                else:
                    full=name=='full'
                    model=Reading(reader,rules,Entailment(weights,pin) if full else None,
                                  Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip') if full else None)
                if mode=='history':
                    replay(out,model)
                    require(read(out/'CAG.json')['margins']==read(folder(79153)/'CAG.json')['margins'])
                    return
                loaded=metrics()
                answers=model.batch(inputs)
                arms[name]=answers
                if name!='promoted':
                    require(all(not a or a==b for a,b in zip(arms['promoted'],answers,strict=True)))
                if name in ('state','full'):
                    require(all(not a or a==b for a,b in zip(arms['previous'],answers,strict=True)))
                print(name,getattr(model,'counts',{}),flush=True)
            finally:
                reader.close()
            end=metrics()
            save(out,name,dict(predictions=answers,counts=dict(getattr(model,'counts',{})),cpu=end[1]-start[1],
                 elapsed=end[0]-start[0],setup=loaded[0]-start[0],peak=end[2:],weights=pin if name=='full' else None))
        report(form,out,arms)
    finally:
        after=audit26()
        save(out,'after',after)
        require(after==guard)


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('mode',choices=['compare','history'])
    p.add_argument('form',type=Path)
    p.add_argument('weights',type=Path)
    p.add_argument('pin')
    args=p.parse_args()
    run(output(),args.form,args.weights,args.pin,args.mode)

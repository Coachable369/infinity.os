"""Opt-in local reader for the frozen CPU experiment. No evaluation data, retraining or writes."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

from pose_release import open_verified
from reader_dispatch import check_workers
from reader_release import ROOT,resolve
from reading_experiment import Reading,Taxonomy
from sentence_inference import Entailment
from story_induction import Projection

LANGUAGE='2f0f0f7d4485b73a5ccb9c3ddb260a3473c68d694ba515bd375693143064e605'
RULES='9f97dc0bf33f2fa992e846e5e3fb6af460c9d70eded4b196ff3e5012ff2ca6c8'
EVIDENCE='66df8d3facba6a2f4625254691800db5db283bf9e5eae8d78b4d47292a5c5b8d'
QUANTITIES='226bef865c90f0e652e9ed8c4c52b8a75599745f407dab09ed743ceb841051d0'


# ------------------------=
# FUNC: load_rules
# DESC: Load only the reviewed, bounded, data-only projections.
# ------------------=
def load_rules(path):
    with path.open('rb') as stream:
        raw=stream.read(16231)
    if len(raw)!=16230 or sha256(raw).hexdigest()!=RULES:
        raise ValueError('invalid story projections')
    return [Projection(**row) for row in json.loads(raw)['rules']]


# ------------------------=
# FUNC: answer
# DESC: Return a typed decision or abstention for one isolated input.
# ------------------=
def answer(reader,text):
    if not text or len(text)>1536 or not text.isascii() or not text.isprintable():
        raise ValueError('expected one printable ASCII question of at most 1536 characters')
    if ' A) ' in text and ' B) ' in text:
        value=reader.batch([text])[0]
        return dict(choice=int(value<0) if value else None,margin=value,operations=dict(reader.counts))
    finding=reader.infer(text)
    if not finding and hasattr(reader,'standalone') and (result:=reader.standalone(text)):
        return dict(value=result[0],proof=result[1],experimental=True)
    return vars(finding) if finding else dict(value=None)


# ------------------------=
# FUNC: run
# DESC: Open the existing CPU reader once and close its worker even on invalid input.
# ------------------=
def run(weights,projections,requests,evidence=None,quantities=None,verify=False,roll_sha256=None,relations=False,compose=False,reason=False,workspace=False,chat=False,events=False,prose=False):
    if prose and not events:
        raise ValueError("prose grounding requires event binding")
    if events and not workspace:
        raise ValueError("event binding requires the workspace")
    if chat and not workspace:
        raise ValueError("integrated chat requires the workspace")
    if workspace and not reason:
        raise ValueError("workspace requires state verification")
    if reason and not compose:
        raise ValueError('state verification requires composition')
    if compose and not relations:
        raise ValueError('composition requires relational proofs')
    if relations and not verify:
        raise ValueError('relational proofs require verification mode')
    if roll_sha256 is not None and not verify:
        raise ValueError('rotation review requires verification mode')
    if verify and quantities is None:
        raise ValueError('verification requires the quantity adapter')
    if quantities is not None and evidence is None:
        raise ValueError('quantity selection requires the evidence layer')
    check_workers()
    _,release=resolve('0.13.0')
    rules=load_rules(projections)
    language=Entailment(weights,LANGUAGE)
    taxonomy=Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip')
    engine=open_verified(release)
    try:
        if evidence is None:
            model=Reading(engine,rules,language,taxonomy)
        else:
            from evidence_reader import Grounded,Evidence
            base=Evidence(evidence,EVIDENCE)
            if quantities is None:
                model=Grounded(engine,rules,language,taxonomy,base)
            else:
                from quantity_reader import Quantitative,Quantities
                from verified_reader import Verified
                cls=Verified if verify else Quantitative
                if relations:
                    from relation_reader import Relational
                    cls=Relational
                if compose:
                    from composition_reader import Composed
                    cls=Composed
                if reason:
                    from verified_state import Reasoned
                    cls=Reasoned
                if workspace:
                    from understanding import Integrated
                    cls=Integrated
                if events:
                    from event_binding import EventReader
                    cls=EventReader
                if prose:
                    from prose_reader import ProseReader
                    cls=ProseReader
                reader=engine
                if roll_sha256 is not None:
                    from roll_reader import RollReader
                    reader=RollReader(engine,roll_sha256)
                model=cls(reader,rules,language,taxonomy,base,Quantities(quantities,QUANTITIES))
        for request in requests:
            text=request.strip()
            if chat and not (' A) ' in text and ' B) ' in text):
                yield model.respond(text)
            else:
                yield answer(model,text)
    finally:
        engine.close()


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('weights',type=Path)
    p.add_argument('projections',type=Path)
    p.add_argument('--evidence',type=Path,help='Enable the experimental passage and word problem rankers')
    p.add_argument('--quantities',type=Path,help='Add experimental question-only calculation selection')
    p.add_argument('--verify',action='store_true',help='Verify quantity roles and passage context')
    p.add_argument('--relations',action='store_true',help='Enable request-local proofs for types, orders and routes')
    p.add_argument('--compose',action='store_true',help='Compose exact transformations and linked observations for unanswered questions')
    p.add_argument('--reason',action='store_true',help='Check signed statements, ownership changes and closed calculations before accepting guesses')
    p.add_argument('--workspace',action='store_true',help='Enable shared role binding and state inference')
    p.add_argument('--chat',action='store_true',help='Use the workspace in a topic-aware dialogue session')
    p.add_argument('--events',action='store_true',help='Track participant roles and prior states across exchanges')
    p.add_argument('--prose',action='store_true',help='Ground descriptions, ranks and time windows in the event reader')
    p.add_argument('--roll-sha256',help='Opt into experimental rotation review using a trusted local build digest')
    args=p.parse_args()
    for item in run(args.weights,args.projections,sys.stdin,args.evidence,args.quantities,args.verify,args.roll_sha256,args.relations,args.compose,args.reason,args.workspace,args.chat,args.events,args.prose):
        print(json.dumps(item,allow_nan=False),flush=True)

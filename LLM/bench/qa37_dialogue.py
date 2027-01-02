"""Build a randomly blinded dialogue packet. Only independent raters can complete the review."""
import secrets
import sys
from qa34_eval import ROOT,check_workers,open_verified,resolve,output,audit26,save,require,read,folder,digest,HERMES
from chat import run
from conversation_review import CASES


# ------------------------=
# FUNC: packet
# DESC: Run identical independent scenarios, keep every missing reply and separate the private key.
# ------------------=
def packet(out):
    baseline=audit26()
    check_workers()
    require(digest(ROOT.parent/'model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf')==HERMES)
    ariaes=[]
    engine=open_verified(resolve('0.13.0')[1])
    try:
        for i,turns in enumerate(CASES):
            engine.respond('/reset')
            for j,text in enumerate(turns,1):
                result=engine.respond(text)
                ariaes.append(dict(case=i,turn=j,prompt=text,reply=result.get('reply','')))
    finally:
        engine.close()
    save(out,'ariaes',ariaes)
    reference=run('hermes',[[[q] for q in turns] for turns in CASES],quiet=True)
    save(out,'hermes',reference)
    other=reference['rows']
    require([(r['case'],r['turn'],r['prompt']) for r in ariaes]==[(r['case'],r['turn'],r['prompt']) for r in other])
    key=[]
    sheet=[]
    for i,turns in enumerate(CASES):
        switch=secrets.randbelow(2)
        key.append(switch)
        answers=[[r['reply'] for r in model if r['case']==i] for model in (ariaes,other)]
        require(all(len(a)==len(turns) for a in answers))
        sheet.append(dict(id=i,prompts=turns,first=answers[switch],second=answers[1-switch]))
    save(out,'private-key',key)
    save(out,'review',dict(criteria=['accuracy','continuity','relevance','clarity','appropriate uncertainty'],
        instruction='Read the complete exchange. Prefer one response sequence overall or mark a tie. Penalize omissions and invented details.',
        exchanges=sheet))
    require(audit26()==baseline)
    print(len(sheet),len(ariaes),sum(bool(r['reply']) for r in ariaes),sum(bool(r['reply']) for r in other))


if __name__=='__main__':
    packet(output())

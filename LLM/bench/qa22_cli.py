"""Concurrent local dispatcher, memory isolation and answer-independence checks."""
import json,subprocess,concurrent.futures
from qa22_history import audit22,output,save,require,ROOT,flip

# ------------------------=
# FUNC: ask
# DESC: Read typed responses from isolated real CLI processes.
# ------------------=
def ask(mode,queries):
    p=subprocess.run([ROOT/'ariaes','--amhr','--json',mode],input='\n'.join(queries)+'\n',
                     text=True,capture_output=True,check=True,timeout=90)
    responses=[json.loads(x) for x in p.stdout.splitlines()]
    require(len(responses)==len(queries))
    return responses

if __name__=='__main__':
    out=output()
    pins=audit22()
    stem='Sand follows Clay. Clay follows Rain. What is the order?'
    q=stem+' A) Rain Clay Sand B) Clay Sand Rain Answer A or B.'
    distract=stem+' A) Clay Rain Sand B) Clay Sand Rain Answer A or B.'
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        first=pool.submit(ask,'--inspect',[q,flip(q),distract,q])
        other=pool.submit(ask,'--conversation',['Rain before Sand.','Sand before Ice.','Who comes first?',
            '/reset','Who comes first?',stem,'High before Low. Low before High. Who comes first?'])
        a,b=first.result(),other.result()
    require([t['choice'] for t in a]==[0,1,None,0] and bool(a[0]['specialists']))
    for t in a:
        require(all(t['amhr'][k]==a[0]['amhr'][k] for k in ('result','proof','hypotheses','context','specialists')))
    require(b[2]['value']=='rain' and b[4].get('value') is None and b[5]['value']==a[0]['amhr']['result'])
    require(b[6]['route']=='clarify' and b[6].get('value') is None)
    save(out,'clients',dict(choices=a,conversation=b,verified=audit22()==pins))
    require(pins==audit22())

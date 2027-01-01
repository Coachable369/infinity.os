"""Fail closed on mismatched research evidence. Never register or write a release."""
from qa22_history import *
from qa22_eval import measure,delta,holm

# ------------------------=
# FUNC: finish
# DESC: Recount transitions, establish no regression and separate promotion from a valid negative study.
# ------------------=
def finish(out,hist,study,stress,cli):
    rows,queries,tag=locked22()
    pins=audit22()
    baseline=folder(65351)
    require(pins==read(hist/'before.json')==read(hist/'after.json') and pins['protected']==tag['pins'])
    require(read(cli/'clients.json')['verified'])
    stress_result=read(stress/'stress.json')
    s=stress_result['info']
    require(s['no_match']==s['same_proof']==264 and not s['losses'])
    regression=read(hist/'regression.json')
    require(regression['same_index'] and regression['same_details'])
    require(all(not x['losses'] for x in regression['scores'].values()))
    for file,n in [('CAG',6570),('additional',3960)]:
        old,new,prev=[read(root/(file+'.json')) for root in (baseline,hist,folder(66179))]
        require(len(new['margins'])==n and new['margins']==prev['margins'])
        require(all(x<=y for x,y in zip(old['hits'],new['hits'],strict=True)))
    t=read(study/'traces.json')
    require(len(t)==len(queries)==528)
    keys=('goal','premises','hypotheses','result','proof','context','verified')
    require(all(all(a['amhr'][k]==b['amhr'][k] for k in keys) for a,b in zip(t[:264],t[264:],strict=True)))
    result=read(study/'summary.json')
    arms=result['arms']
    for name,arm in arms.items():
        raw=read(folder(65162)/'Hermes.json')['margins'] if name=='Hermes' else read(study/(name+'.json'))['values']
        require(arm==measure(raw,rows) and arm==read(folder(66128)/'summary.json')['arms'][name])
    require(all(result[x]['losses']==0 for x in ('history','transfer')))
    curve=read(study/'curve.json')
    for n in ('0','10','100','1000','10000'):
        before=read(study/'curve0.json')['values']
        after=read(study/('curve'+n+'.json'))['values']
        require(after==before and curve[n]['hits']==264)
    # Paired effects use the original orientation. Reversed-order stability remains a separate diagnostic.
    b=arms['adaptive']['transfer']['hits']
    tests=holm({k:delta(b,arms[k]['transfer']['hits'],10) for k in result['paired']})
    opportunity={}
    for old,new in [('integrated','integrated'),('novel','ACA'),('retained','retained')]:
        past=read(folder(60000)/(old+'.json'))['items']
        latest=read(hist/(new+'.json'))
        require([x['actual'] for x in past]==read(folder(58999)/(new+'.json'))['values'])
        pairs=list(zip(past,latest['hits'],strict=True))
        opportunity[new]=dict(recoverable=sum(x['oracle'] and not x['correct'] for x,h in pairs),
            recovered=sum(h and not x['correct'] for x,h in pairs),
            forced_gains=sum(x['forced_correct'] and not x['correct'] for x,h in pairs),
            retained_gains=sum(x['forced_correct'] and not x['correct'] and h for x,h in pairs),
            forced_losses=sum(not x['forced_correct'] and x['correct'] for x,h in pairs),
            destructive=sum(not h and x['correct'] for x,h in pairs))
    print('diagnostic',opportunity)
    gates=dict(historical_no_loss=True,performance=regression['perf_gate'],
        beats_controls=all(tests[k]['pp']>0 and tests[k]['holm']<.05 for k in ('fixed','rule','forced','confidence')),
        detection=all(result[k]['detection_f1']>=.85 for k in ('history','transfer')),
        independent_language=regression['scores']['retained']['after']/192>=.85)
    counts={k:{x:(v[x]['correct'],v[x]['both'],v[x]['ci']) for x in ('history','transfer')} for k,v in arms.items()}
    save(out,'audit',dict(gates=gates,comparisons=tests,counts=counts,opportunity=opportunity,protected=len(pins['protected']),
             runs=[root.name for root in (hist,study,stress,cli)],promotion=False))
    print(gates,tests,flush=True)

if __name__=='__main__':
    finish(output(),*(folder(int(n)) for n in sys.argv[1:]))

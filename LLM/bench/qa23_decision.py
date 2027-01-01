"""Read-only review. Failed scientific gates never authorize a registry change."""
from qa23_eval import *
import sys

# ------------------------=
# FUNC: decision
# DESC: Recompute paired outcomes and preserve an explicit veto for every unmet condition.
# ------------------=
def decision(out,history,study,learning,cli,regression,*suites):
    require(len(suites)>=3)
    for i in (history,study,learning,cli,regression,*suites):
        manifest,=(ROOT.parent/'builds'/'manifests').glob('*-'+str(i)+'.json')
        require(read(manifest)['result']=='passed')
    pins=audit22()
    h=folder(history)
    s=folder(study)
    prof=folder(learning)
    checks=read(folder(regression)/'verified.json')
    require(pins==read(h/'before.json')==read(h/'after.json')==read(folder(67248)/'after.json'))
    require(checks['pins']==pins['protected'] and len(checks['versions'])==11)
    require(sum(row['repeat'] for row in checks['checks'].values())==320)
    require(read(folder(cli)/'clients.json')['verified'])
    require(digest(ROOT/'amhr_binding.json')==digest(folder(67569)/'binding.json')==PIN)
    require(digest(folder(67379)/'lock.json')==LOCK)
    history_data=read(h/'regression.json')
    scores=read(h/'continuation.json')
    require(history_data['same_index'] and history_data['same_details'])
    require(not any(g['losses'] for g in history_data['scores'].values()))
    for name,g in scores.items():
        before,after=[read(p/(name+'.json')) for p in (folder(67248),h)]
        changed=changes(before['hits'],after['hits'])
        require(not changed['losses'] and all(g[k]==v for k,v in changed.items()))
        if name in ('CAG','additional'):
            require(before['margins']==after['margins'] and len(after['margins'])==(6570 if name=='CAG' else 3960))
    learning_data=read(prof/'transfer.json')
    for n in (0,10,100,1000,10000):
        require(learning_data[str(n)]['verified_correct']==min(n,128))
    restart=read(prof/'restart.json')
    require(restart['identical']==256 and restart['digest']==seal(read(prof/'events10000.json')['margins']))
    prose=read(s/'prose.json')
    diag=read(s/'diagnostic.json')
    require(prose['pin']==PIN and not diag['recode']['changes']['losses'])
    rows=read(folder(67379)/'rows.json')
    require(seal(rows)==read(folder(67379)/'lock.json')['rows'])
    for name,arm in prose['arms'].items():
        if name.startswith('previous_'):
            raw=read(folder(67379)/(name[9:]+'.json'))
        else:
            raw=read((folder(67379) if name=='Hermes' else s)/(name+'.json'))['values']
        require(all(arm[k]==v for k,v in paired(rows,raw).items()))
    require(not prose['arms']['learned']['changes']['losses'])
    previous=read(folder(66741)/'summary.json')
    require(previous['arms']['adaptive']==diag['typed'])
    fixed=holm({k:delta(diag['typed']['transfer']['hits'],previous['arms'][k]['transfer']['hits'],10)
                for k in previous['paired']})
    gates=dict(no_regression=True,performance=history_data['perf_gate'],
        independent_language=scores['retained']['after']/scores['retained']['n']>=.85,
        integrated_language=scores['integrated']['after']/scores['integrated']['n']>=.85,
        later_language=scores['ACA']['after']/scores['ACA']['n']>=.93,
        beats_controls=all(fixed[k]['pp']>0 and fixed[k]['holm']<.05 for k in ('fixed','rule','forced','confidence')),
        prose_superiority=all(v['pp']>0 and v['holm']<.05 for v in prose['effects'].values()),
        detection=all(diag['alarms'][k+'_early']['f1']>=.85 for k in ('history','transfer')),
        selective_detection=all(diag['alarms'][k+'_early']['alarms']<v['total'] for k,v in diag['typed'].items()))
    reasons=[k for k,v in gates.items() if not v]
    save(out,'decision',dict(gates=gates,failed=reasons,review='hold' if reasons else 'eligible_for_full_review',
        sources=sys.argv[1:],history=scores,measured=history_data['timing'],effects=prose['effects'],typed=fixed,
        profile=learning_data,alarms=diag['alarms'],protected=len(pins['protected']),versions=pins['versions'],
        files={p.name:digest(p) for p in ROOT.glob('amhr*.*')}))
    print(gates,flush=True)
    for name,item in prose['arms'].items():
        if 'cpu' in item:
            print(name,item['correct'],item['cpu'],item['calibration'].get('n'),item['calibration'].get('brier'))
    require(pins==audit22())

if __name__=='__main__':
    decision(output(),*map(int,sys.argv[1:]))

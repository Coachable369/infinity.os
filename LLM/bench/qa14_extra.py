"""Additional historical cohorts, unmodified four-choice and open conversation protocols."""
from archive_paths import run_file
from collections import defaultdict
from unittest.mock import patch
from qa14_base import ROOT,read,require,save,output,instance,paths,os,sys,digest
from qa14_battery import probe,BIN,pick,run
from standard import seal
from simverb import trial,LOCK
from transfer12 import sheet
from contrast_generalization import cases
from structure_blind import challenge
from frozen12 import new_rows
from dam_panel import causal,DEST
from acf_replica import first,OUT,panel
from acf_actions import split
from acf_routes import draw
from acf_route_check import normalized
from acf.reader import Reader
from fabric_action_reader import ActionReader
from battery import generate,prompt
from generalization import cases as numeric
from transfer_cpu import contest,trials
from faculties import validate_targets
from transfer import summary
from qa14_experience import fresh


# ------------------------=
# FUNC: extra
# DESC: Verify historical question locks and map every binary trial to positive-for-A orientation.
# ------------------=
def extra():
    rows = []
    sim,stamp = trial()
    require(seal(sim)==read(LOCK)['keys'])
    rows.extend(('simverb',q,y) for q,y in sim)
    ref = read(OUT.parent/'candidate12/transfer.json')['protocol']
    mix = sheet(ref['seed'])
    require(seal(mix)==ref['keys'])
    rows.extend(mix)
    rows.extend(('contrast/'+g,q,y) for g,q,y in cases())
    rows.extend(('frozen/'+g,q,y) for g,q,y in new_rows())
    blind = read(OUT.parent/'releases/0.11.0/blind.json')
    for kind,items in challenge(blind['seed']).items():
        require(seal(items)==blind['panels'][kind]['key'])
        rows.extend(('blind/'+kind,q,int(y)) for q,y in items)
    used = {normalized(first.parse(q)[1]) for _,q,_ in first.trials()+first.new_rows()+first.causal(True)}
    for name,gen in [('lock',first.panel),('replication',panel)]:
        spec = read(OUT/(name+'.json'))
        data = gen(spec['seed'])
        require(seal(data)==spec['keys'])
        rows.extend((name+'/'+g,q,1-y) for g,q,y in data)
        used.update(normalized(first.parse(q)[1]) for g,q,_ in data if g=='ecare-validation')
    for name in ('route','route-replica'):
        spec = read(OUT/(name+'.json'))
        pairs = draw('ecare-validation',spec['n'],spec['seed'],used)
        require(seal(pairs)==spec.get('test',spec.get('rows')))
        rows.extend((name,f'{p} Which is the more likely effect? A) {a} B) {b} Answer A or B.',int(y>0))
                    for p,a,b,y in pairs)
    actions = read(OUT/'action-lock.json')
    parts = split(actions['seed'])[1]
    require(list(map(seal,parts))==actions['panels'])
    rows.extend(('actions',q,1-y) for g,q,y in sum(parts,[]))
    rows.extend(('dam/'+g,q,1-y) for g,q,y in causal(read(DEST/'panel.json')['seed']))
    for i,part in enumerate(fresh()):
        rows.extend(('new'+str(i),q,1-y) for _,q,y in part)
    return rows


# ------------------------=
# FUNC: evaluate
# DESC: Retain each decision as well as the denominator, coverage and hits for every task.
# ------------------=
def evaluate(out,label,rows,margins):
    scores = defaultdict(lambda:[0,0,0])
    hits = []
    for (g,_,y),v in zip(rows,margins,strict=True):
        hits.append(int(v*(2*y-1)>0))
        scores[g][0] += hits[-1]
        scores[g][1] += 1
        scores[g][2] += int(v!=0)
    save(out,label,dict(scores=scores,hits=hits,margins=margins))
    print(label,sum(hits),len(hits),flush=True)


# ------------------------=
# FUNC: open_tasks
# DESC: Keep numeric targets on the scorer side of the native frame boundary.
# ------------------=
def open_tasks():
    groups = read(ROOT/'bench/faculties.json')
    validate_targets(groups)
    suite = {k:read(ROOT/'bench'/(k+'.json')) for k in ('fresh','horizon','paired','scenarios','transfer')}
    suite['faculties'] = [[[q,y] if type(y)==int else [q]] for values in groups.values() for q,y in values]
    return suite


# ------------------------=
# FUNC: choices
# DESC: Reconstruct the original four-way and delayed-choice response formats.
# ------------------=
def choices():
    data = [('battery/'+row['group'],[prompt(row)],row['choices'],row['key']) for row in generate()]
    data += [('numeric/'+row['group'],[row['prompt']],list(map(str,row['choices'])),row['key']) for row in numeric()]
    delayed = [(g,turns,opts,key) for g,turns,opts,key,_ in contest(False)[0]+trials()]
    return data,delayed


# ------------------------=
# FUNC: multi
# DESC: Count exact option IDs only and never translate abstentions into first choices.
# ------------------=
def multi(out,mode,rows,result):
    scores = defaultdict(lambda:[0,0,0])
    for (g,_,opts,key),i in zip(rows,result,strict=True):
        scores[g][0] += int(i==key)
        scores[g][1] += 1
        scores[g][2] += int(0<=i<len(opts))
    save(out,'multi-'+mode,dict(scores=scores,decisions=result))
    print(mode,'choices',sum(v[0] for v in scores.values()),len(rows),flush=True)


# ------------------------=
# FUNC: main
# DESC: Measure supported interfaces separately, without wrapping the reader as a free-generation model.
# ------------------=
def main(out,mode):
    rows = extra()
    binary = [q for _,q,_ in rows]
    data,delayed = choices()
    suite = open_tasks()
    save(out,'lock',dict(binary=seal(rows),four=seal(data),delayed=seal(delayed),chat=seal(suite),
                         names=[g for g,_,_ in rows]))
    print('locked',len(rows),len(data),len(delayed),flush=True)
    if mode=='check':
        return
    if mode=='hermes':
        from hermes_matrix import forward,MODEL
        require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
        unique = list(dict.fromkeys(binary))
        values = {}
        for i in range(0,len(unique),1024):
            qs = unique[i:i+1024]
            logits = forward(qs)
            save(out,'part'+str(i),dict(key=seal(qs),logits=logits))
            values.update({q:a-b for q,(a,b,*_) in zip(qs,logits,strict=True)})
        evaluate(out,'Hermes',rows,[values[q] for q in binary])
        scores = forward([turns[0] for _,turns,_,_ in data])
        decisions = [pick(v) for v in scores]
        logits = forward(['\t'.join(turns) for _,turns,_,_ in delayed],turns=True)
        decisions += [pick(v[:len(opts)]) for (_,_,opts,_),v in zip(delayed,logits,strict=True)]
        multi(out,'Hermes',data+delayed,decisions)
        for group,tests in suite.items():
            raw = run('hermes',tests,quiet=True)
            save(out,'Hermes-'+group,dict(metrics=summary(raw),rows=raw['rows']))
        return
    if mode=='reader':
        e = instance()
        try:
            for label,method in [('previous',Reader.batch),('ACF',ActionReader.batch),('release',type(e).batch)]:
                evaluate(out,label,rows,method(e,binary))
        finally:
            e.close()
        return
    for name,entry in read()['versions'].items():
        bank,model = paths(entry)
        cmd = [BIN/'assess',run_file(model),bank/'core.bin',entry['bank']]
        evaluate(out,name,rows,probe(cmd,'binary',binary,1))
        cfg = dict(ARIAES_RECALL_MODEL=str(run_file(model)),ARIAES_RECALL_BANK=str(bank/'core.bin'),
                   ARIAES_RECALL_SHA256=entry['bank'])
        with patch.dict(os.environ,**cfg):
            for group,tests in suite.items():
                raw = run('recall-chat',tests,quiet=True)
                save(out,name+'-'+group,dict(metrics=summary(raw),rows=raw['rows']))
            observed = run('recall-chat',[[[q] for q in turns] for _,turns,_,_ in data+delayed],quiet=True)
            last = {r['case']:r for r in observed['rows']}
            ids = []
            for i,(_,turns,opts,_) in enumerate(data+delayed):
                require(last[i]['turn']==len(turns))
                answer = last[i]['reply'].strip().casefold() if last[i]['complete'] else ''
                choices_lower = [str(x).casefold() for x in opts]
                ids.append(choices_lower.index(answer) if answer in choices_lower else
                           'abcde'.index(answer) if len(answer)==1 and answer in 'abcde'[:len(opts)] else -1)
            multi(out,name,data+delayed,ids)


if __name__=='__main__':
    main(output(),sys.argv[1])

"""Paired CPU assessment. Freeze hashes before generating a third challenge and retain raw observations."""
from archive_paths import run_file
import os
import sys
import json
import secrets
from standard import ROOT, PARENT, OUT, assess, read, digest, score, gate, seal, locked
from confirm import generate
from form import form

# ------------------------=
# FUNC: challenge
# DESC: Hold out novel wording for a third paired assessment, without changing scoring or deadlines.
# ------------------=
def challenge(folder,seed):
    sheet = form(seed,folder/str(seed))
    sheet['items'] = [(k,q.replace('Is the meaning of','Is the sense of')
        .replace('same type of thing','same class of thing').replace(' becomes ',' maps to ')
        .replace('Same shape','Same figure'),y) for k,q,y in sheet['items']]
    sheet['memory'] = [(s.replace('Remember','Store'),d.replace('Wait','Pause'),qs,y)
                       for s,d,qs,y in sheet['memory']]
    return sheet

# ------------------------=
# FUNC: paired
# DESC: Check native changes per mode and report exact paired gains without inferring human IQ.
# ------------------=
def paired(sheet,old,new):
    result = gate(old,new,sheet)
    wins = {}
    for k in ('unassisted','assisted','augmented'):
        a,b = old[k]['domains'],new[k]['domains']
        wins[k] = {m:b[m]-a[m] for m in ('concept','similarity','fluid','digits','ordered','coding','rotation')}
    result['changes'] = wins
    result['improved'] = result['passed'] and max(wins['unassisted'].values())>=4
    return result

# ------------------------=
# FUNC: run
# DESC: Bind the exact checkpoints and score two reference forms and an independently seeded challenge.
# ------------------=
def run(candidate,base_bank,base_model):
    directory = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    directory.mkdir()
    seed = secrets.randbits(64)
    files = [run_file(base_model),base_bank/'core.bin',run_file(candidate),candidate/'core.bin']
    frozen = [digest(p) for p in files]
    for i,path in enumerate((base_bank,candidate)):
        m = read(path/'core.json')
        if m['device']!='cpu' or frozen[2*i:2*i+2]!=[m['backbone_sha256'],m['sha256']]:
            raise ValueError('unverified weights')
    rep = read(OUT/'replication.json')
    record = dict(build=directory.name,seed=seed,frozen=frozen,human_iq=None,target=145,forms=[])
    (directory/'lock.json').write_text(json.dumps(record)+'\n')
    sheets = [locked(directory/'images'),generate(directory,rep['seed']),challenge(directory,15800028201764375040),challenge(directory,seed)]
    print(directory,seed,flush=True)
    from depth import extend,combined
    import induction
    import geometry_transfer
    record['depth']=extend(base_bank,candidate)
    record['induction']=extend(base_bank,candidate,induction)
    record['geometry']=extend(base_bank,candidate,geometry_transfer)
    import reason_transfer
    record['composition']=extend(base_bank,candidate,reason_transfer)
    import concept_transfer
    record['concepts']=extend(base_bank,candidate,concept_transfer)
    import fluid_transfer
    record['fluid_transfer']=extend(base_bank,candidate,fluid_transfer)
    control_suite=fluid_transfer
    if 'structure' in read(candidate/'core.json'):
        import structure_transfer
        record['structure_transfer']=extend(base_bank,candidate,structure_transfer)
        control_suite=structure_transfer
    if 'walk' in read(candidate/'core.json'):
        import path_transfer
        record['path_transfer']=extend(base_bank,candidate,path_transfer)
        control_suite=path_transfer
    record['weight_control']=reason_transfer.control(base_bank,candidate,control_suite)
    print([t['scores']['after_unassisted'] for t in record['depth']['forms']],flush=True)
    for i,sheet in enumerate(sheets):
        previous = [read(OUT/'augmented.json'),rep['after'],None,None][i]
        if not previous or previous['bank']!=frozen[1] or previous['weights']!=frozen[0]:
            previous = assess(sheet,base_model,base_bank,True)
        after = assess(sheet,candidate,candidate,True)
        result = combined(paired(sheet,previous,after),record['depth']['forms'][i])
        result = combined(result,record['induction']['forms'][i],induction.FORM)
        result = combined(result,record['geometry']['forms'][i],geometry_transfer.FORM)
        result = combined(result,record['composition']['forms'][i],reason_transfer.FORM)
        result = combined(result,record['concepts']['forms'][i],concept_transfer.FORM)
        result = combined(result,record['fluid_transfer']['forms'][i],fluid_transfer.FORM)
        if 'structure_transfer' in record:
            result = combined(result,record['structure_transfer']['forms'][i],structure_transfer.FORM)
        if 'path_transfer' in record:
            result = combined(result,record['path_transfer']['forms'][i],path_transfer.FORM)
        if after['operators']!=previous['operators']:
            raise ValueError('operator mismatch')
        hermes = score(sheet,[read(OUT/'hermes.json'),rep['hermes']][i]) if i<2 else None
        record['forms'].append(dict(form=seal(sheet),before=previous,after=after,gate=result,hermes=hermes))
        print(i,result,after['unassisted']['domains'],flush=True)
        (directory/'scores.json').write_text(json.dumps(record,allow_nan=False)+'\n')
    if frozen!=[digest(p) for p in files]:
        raise ValueError('weights changed')
    if len(record["forms"])==4 and all(x["gate"]["passed"] for x in record["forms"]):
        from inference_gate import compare_generation
        record["generation"] = compare_generation(sheets[0],base_bank,base_model,candidate)
        print(record["generation"]["elapsed_ms"],record["generation"]["regressions"],flush=True)
        (directory/"scores.json").write_text(json.dumps(record,allow_nan=False)+"\n")
    return record

# ------------------------=
# FUNC: release
# DESC: Compare directly to the active release, using no user-supplied scores or cached pass flags.
# ------------------=
def release(candidate,version):
    from versions import read as registry, paths, publish, reserve, reject
    data = registry()
    active = data['versions'][data['promoted']]
    base,model = paths(active)
    meta = read(candidate/'core.json')
    if (candidate.resolve().parent!=ROOT/'runs' or candidate.name!=meta['build']
        or meta['parent_sha256']!=active['bank'] or meta['device']!='cpu'):
        raise ValueError('expected continuation from current release')
    encoder = ROOT/'runs'/meta['encoder']
    training = read(encoder/'training.json')
    if (digest(run_file(encoder))!=meta['encoder_sha256'] or digest(encoder/'state.pt')!=training['optimizer_sha256']
        or digest(candidate/'state.pt')!=meta['optimizer_sha256'] or training['device']!='cpu'):
        raise ValueError('missing or stale optimizer state')
    name=reserve(version,candidate.name)
    try:
        language=meta.get('language')
        if language:
            src=ROOT/'runs'/language['build']
            if (digest(src/'meaning.pt')!=language['optimizer_sha256'] or digest(src/'meaning.bin')!=language['sha256']
                    or language['device']!='cpu' or language.get('bridges',0)):
                raise ValueError('missing or incompatible lexical evidence')
        transfer=None
        if 'spatial' in meta or 'spatial' in read(base/'core.json'):
            from test_spatial import check
            transfer=check(candidate,candidate,base,model)
        from contrast_generalization import acceptance
        contrasts=acceptance(base,candidate)
        report = run(candidate,base,model)
        if all(x['gate']['passed'] for x in report['forms']) and not all(x['gate']['improved'] for x in report['forms']):
            raise ValueError('insufficient replicated gain '+report['build'])
        if not report.get('generation',{}).get('passed'):
            raise ValueError('failed assessment '+report['build'])
        report.update(training=training,bank=meta,contrasts=contrasts)
        if transfer is not None:
            report['spatial_transfer']=transfer
        entry = dict(build=candidate.name,model=meta['backbone_sha256'],bank=meta['sha256'],
                     optimizer=meta['optimizer_sha256'],encoder=meta['encoder'],encoder_optimizer=training['optimizer_sha256'],
                     parent=data['promoted'],assessment=report['build'],candidate=name)
        publish(version,entry,report)
    except Exception as exc:
        reject(name,str(exc))
        raise

if __name__=='__main__':
    release(ROOT/'runs'/sys.argv[1],sys.argv[2])

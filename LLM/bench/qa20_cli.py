"""End-to-end private ACA profile and concurrent command isolation checks."""
import os,json,subprocess,concurrent.futures
from qa20_base import *
from aca_reader import Arbitration,FIT,PIN
from aca_policy import Policy
from aca_memory import feedback
from aca_graph import Branches,Language
from qa19_learn import proposal

# ------------------------=
# FUNC: client
# DESC: Execute the actual dispatcher with a private inherited read descriptor.
# ------------------=
def client(options,queries,grant=None):
    fds=()
    if grant:
        root,key=grant
        fd,w=os.pipe()
        os.write(w,key)
        os.close(w)
        fds=(fd,)
        options=[*options,'--profile',root,'speaker','--key-fd',str(fd)]
    try:
        proc=subprocess.run([ROOT/'ariaes','--aca','--json',*options],input='\n'.join(queries)+'\n',
            capture_output=True,text=True,check=True,timeout=90,pass_fds=fds)
        items=[json.loads(x) for x in proc.stdout.splitlines()]
        require(len(items)==len(queries))
        return items
    finally:
        for fd in fds:
            os.close(fd)

# ------------------------=
# FUNC: test_clients
# DESC: Require visible profile effects in a fresh process with an unprivileged simultaneous control.
# ------------------=
def test_clients(out,root):
    secret,key=secrets.token_bytes(32),secrets.token_bytes(32)
    db=Store(root,'speaker',secret,RIGHTS)
    try:
        teach(db,key,[proposal('drelven','above','dev1'),proposal('nuxen','scale','dev2')])
        query='Fia drelvens Tom. Tom is above Liz. Is Fia above Liz?'
        pair=models()
        c=Branches(Language(pair,db),pair,db).candidates(query)[0]
        require(c.result.value is True and c.result.evidence)
        teach(db,key,[feedback(c,True,'explicitorder')])
    finally:
        db.close()
    choice=query+' A) Yes B) No Answer A or B.'
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        auth=pool.submit(client,['--inspect'],[query,choice,choice],(root,secret))
        public=pool.submit(client,['--conversation'],[query,'/reset','Hello'])
        approved,one,two=auth.result()
        raw=public.result()
    require(raw[0].get('value') is None and raw[-1].get('reply'))
    require(approved['value'] is True and approved['specialists'] and approved['bridges'])
    require(approved['selected'] and any(b['credit']>0 for b in approved['branches']))
    require(one['called'] and one['retrieved'] and one['choice']==two['choice']==0)
    require(all(one[x]==two[x] for x in ('selected','final','candidate','specialists','retrieved')))
    legacy=client(['--legacy'],[choice])[0]
    task=dict(domain='math',cues=['nuxen','difference'],examples=[[[2,4],[3,7]],[[5,6],[9,11]]],query=[8,9])
    proc=client(['--problem'],[json.dumps(task)],(root,secret))[0]
    require(proc['mapped']==1 and proc['value']==[15,17])
    bad=out/'tampered.json'
    bad.write_bytes(FIT.read_bytes()+b' ')
    try:
        Policy(bad,PIN)
    except ValueError:
        pass
    else:
        raise AssertionError('changed fit accepted')
    save(out,'clients',dict(approved=approved,one=one,public=raw,legacy=legacy,proc=proc,pins=identities()))
    require(identities()==panel20()[0]['pins'])
    print('parallel',one['choice'],len(one['specialists']),approved['selected'],proc['value'])

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as root:
        test_clients(out,root)

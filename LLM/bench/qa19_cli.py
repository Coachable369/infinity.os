"""Exercise inherited-profile and unprivileged clients in separate processes."""
import json,os,subprocess
from qa19_learn import *

# ------------------------=
# FUNC: client
# DESC: Supply a private one-shot descriptor rather than a credential in argv.
# ------------------=
def client(options,questions,grant=None):
    fds=()
    if grant:
        root,key=grant
        fd,w=os.pipe()
        os.write(w,key)
        os.close(w)
        fds=(fd,)
        options=[*options,'--profile',root,'speaker','--key-fd',str(fd)]
    try:
        data=subprocess.run([ROOT/'ariaes','--ali','--json',*options],text=True,pass_fds=fds,check=True,
                   input='\n'.join(questions)+'\n',capture_output=True,timeout=75)
        return [json.loads(line) for line in data.stdout.splitlines()]
    finally:
        for f in fds:
            os.close(f)

# ------------------------=
# FUNC: check
# DESC: Require effects in a fresh process, bounded fallback, CLI legacy isolation and verified procedures.
# ------------------=
def check(out,root):
    secret=secrets.token_bytes(32)
    db=Store(root,'speaker',secret,RIGHTS)
    try:
        teach(db,secrets.token_bytes(32),[proposal('drelven','above','dev1'),proposal('nuxen','scale','dev2')])
    finally:
        db.close()
    query='Fia drelvens Tom. Tom is above Liz. Is Fia above Liz?'
    raw=client(['--conversation'],[query,'/reset','Hello'])
    learned=client(['--conversation'],[query,'/reset','/sense drelven'],(root,secret))
    require(raw[0].get('value') is None and bool(raw[-1]['reply']))
    require(learned[0]['value'] is True and learned[0]['specialists'] and learned[0]['bridges'] and learned[-1]['meaning']['verified'])
    problem=dict(domain='math',cues=['nuxen','difference'],examples=[[[2,4],[3,7]],[[5,6],[9,11]]],query=[8,9])
    proc=client(['--problem'],[json.dumps(problem)],(root,secret))[0]
    require(proc['mapped']==1 and proc['value']==[15,17])
    choice=query+' A) Yes B) No Answer A or B.'
    old=client(['--legacy'],[choice])[0]
    new=client(['--choice'],[choice],(root,secret))[0]
    require(new['choice']==0 and new['retrieved'] and new['called'])
    save(out,'endpoints',dict(legacy=old,current=new,conversation=learned[0],procedure=proc,unprivileged=raw[0]))
    print(new['choice'],len(new['specialists']),proc['mapped'],proc['cycles'])

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as root:
        check(out,root)

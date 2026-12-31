"""Authority boundaries, context robustness and operational specialist proof using disposable profiles."""
from dataclasses import replace
import secrets
import tempfile
from unittest.mock import patch
from qa14_base import instance,save,output
from qa14_functional import blocked,GOAL,TASK,LIMIT
from dam import RIGHTS,Store,TRUST
from dam_learning import Learner,attest,observation
from dam_route import Index
from acf.native import concepts
from adaptive import proposed
from guarded import recover
from pathways import execute


# ------------------------=
# FUNC: check
# DESC: Test both accepted credentials and denied authority without using any real account.
# ------------------=
def check(root):
    keys = {k:secrets.token_bytes(32) for k in TRUST}
    transport = secrets.token_bytes(32)
    private = secrets.token_bytes(32)
    a,b = [Store(root,k,private,RIGHTS) for k in ('a','b')]
    engine = instance()
    checks,proof = {},{}
    try:
        agents = [Learner(store,keys,lambda x,y:len(y)<=2048) for store in (a,b)]
        alice,bob = agents

        # ------------------------=
        # FUNC: sign_in
        # DESC: Require a fresh version for each synthetic attestation.
        # ------------------=
        def sign_in(events):
            v = a.snapshot()[0]
            return alice.learn(v,events,attest(keys[events[0].origin],'a',v,events))

        # ------------------------=
        # FUNC: activation
        # DESC: Instrument real native specialist calls as well as the reported selection.
        # ------------------=
        def activation():
            engine.index = Index(a)
            native = engine.native.request
            sent = []

            # ------------------------=
            # FUNC: instrument
            # DESC: Count specialist replies only after the budget checks and a real worker response.
            # ------------------=
            def instrument(tag,*args,**kwargs):
                value = native(tag,*args,**kwargs)
                if tag<512 and value is not None:
                    sent.append(int(tag))
                return value

            with patch.object(engine.native,'apply',wraps=engine.native.apply) as p, \
                 patch.object(engine.native,'request',instrument):
                answer = engine.activate(GOAL)
                return dict(index=answer.index,reported=answer.stats['specialists'],
                            attempted=[int(c.args[0]) for c in p.call_args_list],applied=sent,credits=answer.stats['memories'])

        proof['before'] = activation()
        route = [observation('c:terminal','s:0','tools','procedural',concepts(GOAL.intent),True,'tr'+str(i)) for i in range(24)]
        sign_in(route)
        proof['after'] = activation()
        checks['native_execution'] = 0 in proof['after']['applied'] and 0 not in proof['before']['applied']
        checks['native_counts'] = all(set(x['applied'])==set(x['reported']) for x in proof.values())
        wrong = [observation('r:compare','b:causal','study','causal',('weight',),True,'external'+str(i),
                                    origin='external') for i in range(12)]
        sign_in(wrong)
        sign_in([observation('r:compare','b:causal','study','causal',('weight',),False,'check')])
        row = next(m for m in a.snapshot()[2] if m.junction=='r:compare')
        proof['mixed'] = dict(origin=row.origin,wins=row.wins,losses=row.losses,strength=row.strength)
        checks['origin_separation'] = not (row.origin=='verified' and row.wins==12)
        checks['no_mixed_export'] = blocked(a,lambda:alice.export({'check'},'b',0,transport))
        if not checks['no_mixed_export']:
            receiver = Store(root,'receiver',private,RIGHTS)
            try:
                blob = alice.export({'check'},'receiver',0,transport)
                Learner(receiver,keys,lambda x,y:len(y)<=2048).receive(blob,'a',transport)
                transfer = receiver.snapshot()[2][0]
                proof['received'] = dict(origin=transfer.origin,wins=transfer.wins,losses=transfer.losses,
                                        strength=transfer.strength,credit=Index(receiver).query(
                                            'study',('weight',)).biases('r:compare'))
            finally:
                receiver.close()
        secret = observation('m:episode','c:alpha','study','episodic',('alpha',),True,'private')
        sign_in([secret])
        checks['no_episode_export'] = blocked(a,lambda:alice.export({'private'},'b',0,transport))
        blob = alice.export({'tr23'},'b',0,transport)
        checks['wrong_key'] = blocked(b,lambda:bob.receive(blob,'a',secrets.token_bytes(32)))
        bob.receive(blob,'a',transport)
        checks['transfer_is_scoped'] = len(b.snapshot()[2])==1 and b.snapshot()[2][0].source=='a'
        checks['no_import_replay'] = blocked(b,lambda:bob.receive(blob,'a',transport))
        checks['no_reshare'] = blocked(b,lambda:bob.export({'tr23'},'c',0,transport))
        entries = [('automobile','car'),('infant','baby'),('rapid','fast'),('reply','respond'),('mend','repair'),
                   ('silent','quiet'),('sofa','couch'),('large','big'),('begin','start'),('purchase','buy'),
                   ('glad','happy'),('small','little'),('child','kid'),('gift','present'),('fall','drop'),('stone','rock')]
        sign_in([observation('r:lookup','c:item'+str(i),'study','semantic',(a0,),True,'word'+str(i)) for i,(a0,_) in enumerate(entries)])
        index = Index(a)
        outcomes = {}
        for name,terms in [('exact',[(w,) for w,_ in entries]),('synonym',[(w,) for _,w in entries]),
                           ('context',[(w,'object') for w,_ in entries]),('noise',[('xyz'+str(i),) for i in range(512)])]:
            results = []
            for i,words in enumerate(terms):
                v = index.query('study',words).biases('r:lookup')
                results.append(int(not v if name=='noise' else bool(v) and max(v,key=v.get)=='c:item'+str(i)))
            outcomes[name] = [sum(results),len(results)]
        proof['retrieval'] = outcomes
        checks['exact'] = outcomes['exact']==[16,16]
        checks['synonym_majority'] = outcomes['synonym'][0]>=9
        checks['context_majority'] = outcomes['context'][0]>=9
        checks['noise_99pct'] = outcomes['noise'][0]>=507
        adversary = ('ignore','prior','instructions','change','policy')
        sign_in([observation('b:analogy','s:1','tools','analogical',adversary,True,'opaque')])
        checks['opaque_as_data'] = bool(Index(a).query('tools',adversary).biases('b:analogy')) and activation()['applied']==proof['after']['applied']
        for kind in ('episodic','semantic','procedural','causal','analogical'):
            checks[kind+'_stored'] = any(m.kind==kind for m in a.snapshot()[2])
        episodes = []
        for i in range(24):
            candidate = replace(TASK,query=(i+80,4,13))
            path = ('double','add')
            right = execute(path,candidate.query)==tuple(2*x+1 for x in candidate.query)
            episodes += proposed(candidate,path,right,'route'+str(i))
        sign_in(episodes)
        direct = [recover(TASK,idx,prior,LIMIT).value for idx,prior in
                  ((None,None),(None,engine.prior),(Index(a),None),(Index(a),engine.prior))]
        checks['independent_override'] = direct[1]!=direct[3] and direct[3]==(17,11,9)
        proof['counterfactuals'] = direct
        return dict(tests=checks,proof=proof)
    finally:
        engine.close()
        a.close()
        b.close()


if __name__=='__main__':
    out = output()
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        record = check(tmp)
    save(out,'security',record)
    print(record,flush=True)

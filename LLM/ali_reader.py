"""Opt-in integrated linguistic profile. All decision points are independent of assessment labels."""
from bench.archive_paths import run_file
from dataclasses import asdict
import os,re,struct,subprocess,time
from functools import lru_cache
from versions import ROOT,read,paths
from nsg_reader import SemanticReader,open_reader,models,separate
from ali_language import Language,Session
from ali_vocab import variants,lexical_relation

@lru_cache(maxsize=1)
# ------------------------=
# FUNC: native_words
# DESC: Read the active vocabulary without changing token IDs or embeddings.
# ------------------=
def native_words():
    from reader_release import digest
    rec=read()['versions']['0.11.0']
    path=run_file(paths(rec)[1])
    if digest(path)!=rec['model']:
        raise ValueError('unexpected model')
    raw=path.read_bytes()
    offset=raw.index(b'ORBIT01\x00')
    count=struct.unpack_from('<I',raw,offset+8)[0]
    start=offset+32
    vocab=set()
    for j in range(count):
        length=raw[start]
        start+=1
        if j>=6:
            vocab.add(raw[start:start+length].decode('ascii'))
        start+=length
    return frozenset(vocab)

class Runtime(SemanticReader):
    # ------------------------=
    # FUNC: __init__
    # DESC: Use a single implementation for one-shot, batch and conversational requests.
    # ------------------=
    def __init__(self,parent,pair,store=None,*,seed=723,binding=True,vocabulary=True,memory=True,control=None,domain='language'):
        super().__init__(parent,pair,store,memory=memory)
        self.lang=Language(pair,store,seed=seed,binding=binding,vocabulary=vocabulary,control=control,domain=domain)
        self.session=Session(self)
        self.traces=[]
        self.worker=None
        self.words=native_words()

    # ------------------------=
    # FUNC: inspect
    # DESC: Distinguish token coverage, morphological dictionary coverage and contextual resolution.
    # ------------------=
    def inspect(self,text):
        terms=re.findall('[a-z]+|[^a-z?!.,\\s]',text.lower())
        missing=[w for w in terms if w not in self.words]
        lex=self.parent.base.model
        matched=[w for w in missing if self.lang.vocabulary and any(v in lex.senses for v in variants(w))]
        return dict(unknown=len(missing),lexical=len(matched),unresolved=len(missing)-len(matched))

    # ------------------------=
    # FUNC: reason
    # DESC: Resolve verified procedural cues before bounded executable verification.
    # ------------------=
    def reason(self,task):
        from dataclasses import replace
        from pathways import execute
        cues=[]
        for w in task.cues:
            item=self.lang.lex.resolve(w)
            cues.append(item.concept if item and item.verified and item.concept in
                        ('double','sort','reverse','difference','add','subtract','scale') else w)
        self.procedure=dict(mapped=sum(a!=b for a,b in zip(cues,task.cues)),count=len(cues))
        answer=self.parent.base.reason(replace(task,cues=tuple(cues)))
        if answer.value is not None and any(execute(answer.path,x)!=y for x,y in task.examples):
            raise ValueError('inconsistent procedure')
        return answer

    # ------------------------=
    # FUNC: decide
    # DESC: Trace all attempts and let verified implications fill only matching unresolved decisions.
    # ------------------=
    def decide(self,text,prior=0.,ongoing=False):
        start=time.perf_counter_ns()
        trace=dict(prior=float(prior),called=False,route='fallback',reason='unresolved',specialists=[],bridges=[],
                   lookups=0,retrieved=0,cycles=0,confidence=None,unknown=0,lexical=0,unresolved=0)
        d=v=None
        vote=0
        if not isinstance(text,str) or not text.strip() or len(text)>8192:
            trace.update(route='rejected',reason='input_budget')
        elif not text.isascii():
            trace.update(route='bypass',reason='unsupported_encoding')
        else:
            trace.update(self.inspect(text))
            stem,options=separate(text)
            if not re.search('[A-Za-z]',stem):
                trace.update(route='bypass',reason='nonlinguistic')
            elif len(stem.split())<=1 and not ongoing:
                trace.update(route='bypass',reason='single_token')
            else:
                start_calls=self.lang.lex.calls
                start_hits=self.lang.lex.hits
                trace['called']=True
                try:
                    d,v,vote=self.session.turn(text) if ongoing else self.examine(text)
                except ValueError as e:
                    if str(e) in ('refresh profile','Foreign session','Evidence revision changed. Restart the conversation.'):
                        raise
                    trace.update(route='rejected',reason='scope_or_representation_limit')
                else:
                    trace.update(lookups=self.lang.lex.calls-start_calls,retrieved=self.lang.lex.hits-start_hits+v.stats.get('experience',0),
                       specialists=v.stats.get('specialists',[]),cycles=v.stats.get('cycles',0),bridges=v.stats.get('bridges',[]),
                       state=v.state)
                    confidence=min([e.score for e in v.evidence]+([d.scene.query.score] if d.scene.query else [1.]))
                    trace['confidence']=confidence if d.scene.query else None
                    if d.scene.gaps or d.unresolved or v.state in ('conflict','ambiguous','missing'):
                        trace.update(route='clarify',reason='ambiguous_or_incomplete')
                        vote=0
                    elif d.scene.query and confidence<.51:
                        trace.update(route='clarify',reason='low_confidence')
                        v.value=None
                        v.request='Which relationship did you mean?'
                        vote=0
                    elif vote:
                        trace.update(route='retained' if prior else 'answer',reason='prior_conflict' if prior*vote<0 else
                                     'already_answered' if prior else 'supported_choice')
                    elif options:
                        trace['reason']='no_verified_option'
                    elif v.value is not None:
                        trace.update(route='answer',reason='verified_relation')
                    elif not text.rstrip().endswith('?') and (d.scene.edges or d.scene.properties):
                        trace.update(route='context',reason='evidence_retained')
                    else:
                        trace.update(route='clarify',reason='insufficient_evidence')
        trace.update(candidate=int(vote),final=float(prior or vote),ns=time.perf_counter_ns()-start)
        return d,v,trace

    # ------------------------=
    # FUNC: batch
    # DESC: Preserve signed legacy decisions and retain one bounded trace per item in the last batch.
    # ------------------=
    def batch(self,prompts):
        if len(prompts)>16384:
            raise ValueError('batch quota')
        legacy=self.parent.batch(prompts)
        self.traces=[self.decide(q,y)[2] for q,y in zip(prompts,legacy,strict=True)]
        return [t['final'] for t in self.traces]

    # ------------------------=
    # FUNC: native
    # DESC: Reuse the pinned local CPU conversation worker for unstructured prompts.
    # ------------------=
    def native(self,text):
        if '\n' in text or '\r' in text or len(text.encode())>512:
            raise ValueError('native frame limit')
        if self.worker is None:
            rec=read()['versions']['0.11.0']
            bank,model=paths(rec)
            env=dict(os.environ,ARIAES_RECALL_MODEL=str(run_file(model)),ARIAES_RECALL_BANK=str(bank/'core.bin'),ARIAES_RECALL_SHA256=rec['bank'])
            self.worker=subprocess.Popen([ROOT.parent/'build/cargo/release/ariaes','--frames','recall-chat'],env=env,
                                         stdin=subprocess.PIPE,stdout=subprocess.PIPE)
        p=self.worker
        p.stdin.write((text+'\n').encode())
        p.stdin.flush()
        _,_,_,complete,size,*_=struct.unpack('<8Q',p.stdout.read(64))
        if size>65536:
            raise ValueError('invalid frame')
        data=p.stdout.read(size)
        if len(data)!=size:
            raise EOFError('truncated reply')
        return data.decode(errors='replace'),bool(complete)

    # ------------------------=
    # FUNC: respond
    # DESC: Return a grounded response, targeted clarification or a local language reply.
    # ------------------=
    def respond(self,text):
        if not isinstance(text,str) or len(text)>8192:
            return dict(route='rejected',reason='input_budget',called=False,reply='Please send a shorter description.')
        if text=='/reset':
            self.session=Session(self)
            if self.worker:
                self.native('/reset')
            return dict(route='reset',reason='user_reset',called=False)
        if text.startswith('/topic '):
            try:
                self.session.select(text[7:])
            except (ValueError,OverflowError):
                return dict(route='rejected',reason='topic_budget',called=False,reply='Choose a short topic name or reset the session.')
            return dict(route='topic',reason='explicit_topic',called=False)
        pair=re.fullmatch(r"/compare ([a-z]+) ([a-z]+)",text)
        if pair:
            return dict(route='inspect',reason='lexical_evidence',called=True,
                        **lexical_relation(*pair.groups(),self.parent.base.model))
        sense=re.fullmatch(r"/sense ([a-z]+)(?: means ([a-z ]{1,100}))?",text)
        if sense:
            word,clue=sense.groups()
            ranks=self.lang.classify(clue) if clue else []
            return dict(route='inspect',reason='word_evidence',called=True,
                        meaning=asdict(self.lang.lex.inspect(word,ranks[0][0] if ranks else None)))
        d,v,t=self.decide(text,ongoing=True)
        if t['route']=='answer':
            t.update(value=v.value,reply=('Yes.' if v.value else 'No.') if type(v.value)==bool else str(v.value))
        elif t['route']=='context':
            t['reply']='Understood.'
        elif v and (d.unresolved or d.scene.query or d.scene.edges or v.state=='conflict' or '?' in text and len(d.mentions)>1):
            t['route']='clarify'
            t['reply']=v.request or 'Which relationship should I check?'
        elif t['route']=='rejected' or len(text.encode())>512 or len(text.split())>109:
            t.update(route='clarify',reason='context_budget',reply='Please split the description into smaller statements.')
        else:
            reply,complete=self.native(text)
            t.update(route='fallback',reason='native_conversation',reply=reply,complete=complete)
        if d:
            t.update(references=d.refs,entities=d.mentions,interpretations=[asdict(e) for e in d.scene.edges],
                     evidence=[asdict(m) for m in self.lang.evidence],uncertainty=d.scene.gaps)
        return t

    # ------------------------=
    # FUNC: close
    # DESC: Detach the private worker and the active native specialist process.
    # ------------------=
    def close(self):
        if self.worker:
            self.worker.stdin.close()
            self.worker.wait(timeout=10)
            self.worker.stdout.close()
            self.worker=None
        self.parent.base.base.close()

# ------------------------=
# FUNC: cli
# DESC: Serve ordinary, conversation, choice and typed requests through one selected profile.
# ------------------=
def cli(args,reader=Runtime):
    import argparse,json,sys
    from adaptive_cli import analyze
    p=argparse.ArgumentParser()
    mode=p.add_mutually_exclusive_group()
    for key in ('conversation','choice','problem','legacy','inspect'):
        mode.add_argument('--'+key,action='store_true')
    p.add_argument('--json',action='store_true')
    p.add_argument('--profile',nargs=2,metavar=('PRIVATE_DIRECTORY','USER'))
    p.add_argument('--key-fd',type=int)
    p.add_argument('--domain',default='language')
    p.add_argument('input',nargs='*')
    opts=p.parse_args(args)
    from dam import Store
    from acf.graph import TOKEN
    if bool(opts.profile)!=(opts.key_fd is not None) or not TOKEN.fullmatch(opts.domain):
        p.error('expected a domain and both profile and key descriptor, or neither')
    db=None
    r=None
    try:
        if opts.profile:
            if opts.key_fd<3 or opts.legacy:
                p.error('private descriptor and adaptive mode required')
            with os.fdopen(opts.key_fd,'rb') as channel:
                key=channel.read(32)
            if len(key)!=32:
                p.error('missing profile grant')
            db=Store(*opts.profile,key,rights=('read',))
            if db.snapshot()[0]==0:
                p.error('no authenticated revision')
        r=reader(open_reader(),models(),db,domain=opts.domain)
        for line in ([' '.join(opts.input)] if opts.input else sys.stdin):
            q=line.strip()
            if q=='/quit':
                break
            if not q:
                continue
            if len(q)>8192:
                result=dict(route='rejected',reason='input_budget',called=False)
            elif opts.problem:
                result=analyze(r,q,True)
                result.update(route='procedure',reason='verified_examples',called=True,**r.procedure)
            elif opts.choice or opts.legacy or separate(q)[1]:
                if opts.legacy:
                    head=SemanticReader(r.parent,models())
                    value=head.batch([q])[0]
                    result=dict(route='legacy',reason='explicit_legacy',final=value)
                else:
                    r.batch([q])
                    result=r.traces[0]
                result['choice']=int(result['final']<0) if result['final'] else None
            else:
                result=r.respond(q)
            if opts.inspect and hasattr(r,"inspection"):
                print(r.inspection(result),file=sys.stderr)
            print(json.dumps(result) if opts.json or opts.inspect or 'reply' not in result else result['reply'],flush=True)
    finally:
        if r:
            r.close()
        if db:
            db.close()

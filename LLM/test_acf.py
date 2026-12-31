"""Behavioral isolation, budget and learning checks for the opt-in CPU fabric."""
import unittest
from acf.graph import Graph,Edge,Budget,Meter,canonical

class Fabric(unittest.TestCase):
    # ------------------------=
    # FUNC: test_sparse
    # DESC: Exercise typed routing, atomic quotas, directionality and context selection.
    # ------------------=
    def test_sparse(self):
        g = Graph(5)
        self.assertEqual(g.rows,{})
        g.add(Edge('c:sun','s:511','sky','source'),True)
        g.add(Edge('s:511','s:9','any','verified'))
        g.add(Edge('m:rain','s:9','sky','correction'))
        with self.assertRaises(OverflowError):
            g.add(Edge('c:sun','c:light','sky','external'),True)
        self.assertEqual(g.size,4)
        self.assertFalse(g.links('s:9','sky'))
        e = g.links('s:511','sky')[0]
        self.assertGreater(g.links('c:sun','sky')[0].score('sky'),e.score('space') if e.domain=='sky' else 0)
        self.assertEqual(canonical(Graph.restore(g.export()).export()),canonical(g.export()))
        with self.assertRaises(ValueError):
            g.add(Edge('c:air','s:512','sky','verified'))
        self.assertFalse(Meter(Budget(memory=1)).allow(2))
        with self.assertRaises(ValueError):
            Budget(steps=500)

    # ------------------------=
    # FUNC: test_activation
    # DESC: Require genuine Q4 residuals to seed new specialists and terminate a cyclic concept path.
    # ------------------=
    def test_activation(self):
        import numpy as np
        from acf.native import Native,sources,source_graph
        from acf.search import activate
        n = Native()
        self.addCleanup(n.close)
        x = n.encode('open the terminal')
        self.assertEqual(x.shape,(128,))
        self.assertGreater(np.linalg.norm(n.apply(n.route(x),x)-x),0)
        g = source_graph(n,sources())
        self.assertGreater(g.size,100)
        path,m = activate(n,[g],'open the terminal')
        self.assertGreaterEqual(len(m.specialists),2)
        self.assertTrue(any(s.origin=='residual' for s in path))
        self.assertEqual(len(set(m.specialists)),len(m.specialists))
        g = Graph()
        g.add(Edge('c:orbit','c:moon','any','source'),True)
        path,m = activate(None,[g],'orbit')
        self.assertEqual(len(path),2)
        self.assertEqual(m.repeats,1)
        self.assertLess(m.cycles,m.cap.steps)

    # ------------------------=
    # FUNC: test_bridges
    # DESC: Validate learned dimensionality, reverse scoring and independent authenticated versions.
    # ------------------=
    def test_bridges(self):
        from acf.bridges import Bridges,PINS,read
        import numpy as np
        import tempfile
        from pathlib import Path
        b = Bridges()
        meter = Meter(Budget(bridges=3))
        for kind,width in [('representation',128),('analogy',200),('causal',200)]:
            z = b.project(kind,np.arange(width,dtype='f'),meter)
            self.assertEqual(z.shape,(200,))
            self.assertAlmostEqual(float(np.linalg.norm(z)),1.,places=5)
        self.assertIsNone(b.project('causal',z,meter))
        with self.assertRaises(ValueError):
            b.project('representation',z,Meter(Budget()))
        with tempfile.TemporaryDirectory(dir=PINS.parents[2].parent/'runs') as folder:
            bad = read(PINS)
            bad['analogy']['sha256'] = '0'*64
            path = Path(folder)/'manifest'
            path.write_bytes(canonical(bad))
            with self.assertRaises(ValueError):
                Bridges(path)

    # ------------------------=
    # FUNC: test_goals
    # DESC: Exercise contradictory paths, rejected branches, anchored retrieval, budget and early exit.
    # ------------------=
    def test_goals(self):
        from acf.native import Native
        from acf.engine import Fabric,Goal
        n = Native()
        self.addCleanup(n.close)
        f = Fabric(n)
        g = Graph()
        for a,b in [('glen','marsh'),('marsh','reed'),('glen','stone'),('stone','pond')]:
            g.add(Edge('c:'+a,'c:'+b,'lake','given'))
        task = Goal('glen',('reed','pond'),'recall','lake',forbidden=('stone',))
        r = f.decide(task,context=g)
        self.assertEqual(r.index,0)
        self.assertTrue(r.anchor.rejected)
        self.assertTrue(f.decide(Goal('glen',task.options,'recall','lake'),context=g).anchor.contradiction)
        self.assertIsNone(f.decide(task,budget=Budget(memory=32),context=g).index)
        self.assertEqual(f.decide(Goal('sky',('rain','wind')),prior=(2.,0.)).stats['cycles'],0)

    # ------------------------=
    # FUNC: test_journal
    # DESC: Exercise trust boundaries, failed proposals, independent principals and reversible corrections.
    # ------------------=
    def test_journal(self):
        import tempfile,secrets
        from acf.experience import Profile,Event,attest,TRUST,RIGHTS,fact_map
        from versions import ROOT
        from dataclasses import replace
        secret = secrets.token_bytes(32)
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        self.assertEqual(len(keys),3)
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as folder:
            a = Profile(folder,'alice',secret,keys,RIGHTS,lambda x,y:True)
            b = Profile(folder,'bob',secret,keys,RIGHTS,lambda x,y:True)
            denied = Profile(folder,'alice',secret,keys,{'read'},lambda x,y:True)
            event = Event('fact','radio','silver','work','verified','obs1')
            proof = attest(keys['verified'],'alice',event)
            with self.assertRaises(PermissionError):
                denied.learn(event,proof,0)
            with self.assertRaises(PermissionError):
                b.learn(event,proof,0)
            self.assertEqual(a.learn(event,proof,0)['neural_updates'],0)
            self.assertFalse(b.graph('work').size)
            self.assertFalse(a.graph('home').size)
            with self.assertRaises(ValueError):
                a.learn(event,proof,1)
            other = replace(event,target='blue',reference='obs2')
            with self.assertRaises(ValueError):
                a.learn(other,attest(keys['verified'],'alice',other),1)
            corrected = replace(other,origin='correction')
            token = attest(keys['correction'],'alice',corrected)
            a.regression = lambda x,y:False
            with self.assertRaises(ValueError):
                a.learn(corrected,token,1)
            self.assertEqual(a.snapshot()[0],1)
            a.regression = lambda x,y:True
            a.learn(corrected,token,1)
            self.assertEqual(fact_map(a.snapshot()[1])[('work','radio')],'blue')
            a.rollback(2)
            self.assertEqual(fact_map(a.snapshot()[1])[('work','radio')],'silver')
            with self.assertRaises(ValueError):
                a.learn(corrected,token,3)
            b.path.write_bytes(a.path.read_bytes())
            b.path.chmod(0o600)
            with self.assertRaises(PermissionError):
                b.snapshot()

    # ------------------------=
    # FUNC: test_plasticity
    # DESC: Verify reinforcement, failures, independent facts and selective authenticated portability.
    # ------------------=
    def test_plasticity(self):
        import tempfile,secrets
        from acf.experience import Profile,Event,attest,TRUST,RIGHTS,fact_map
        from versions import ROOT
        from dataclasses import replace
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as folder:
            a,b = [Profile(folder,user,secrets.token_bytes(32),keys,RIGHTS,lambda x,y:True) for user in ('a','b')]
            fact = Event('fact','signal','orange','lab','verified','one')
            trial = Event('procedure','gate','lamp','lab','external','two',True,('c:gate','s:5','s:19','c:lamp'))
            strength = []
            for i,e in enumerate((fact,trial,replace(trial,reference='three'))):
                a.learn(e,attest(keys[e.origin],'a',e),i)
                if i:
                    strength.append(a.graph('lab').links('c:gate','lab')[0].score('lab'))
            self.assertGreater(strength[1],strength[0])
            self.assertEqual(a.graph('lab').links('m:gate','lab')[0].dst,'s:5')
            token = secrets.token_bytes(32)
            data = a.export({'one','two'},'b',token)
            with self.assertRaises(PermissionError):
                b.accept(data,'a',secrets.token_bytes(32),0)
            b.accept(data,'a',token,0)
            self.assertEqual(len(b.snapshot()[1]['records']),2)
            with self.assertRaises(ValueError):
                b.accept(data,'a',token,1)
            for i in range(3,7):
                fail = replace(trial,kind='failure',reference='error'+str(i),success=False)
                a.learn(fail,attest(keys['external'],'a',fail),i)
            a.consolidate(7)
            self.assertFalse(a.graph('lab').links('s:5','lab'))
            self.assertTrue(b.graph('lab').links('s:5','lab'))
            self.assertEqual(fact_map(a.snapshot()[1]),fact_map(b.snapshot()[1]))

    # ------------------------=
    # FUNC: test_task
    # DESC: Check option permutation, rule order, explicit contradictory evidence and cycle safety.
    # ------------------=
    def test_task(self):
        from acf.native import Native
        from acf.engine import Fabric
        from acf.tasks import decide_text
        n = Native()
        self.addCleanup(n.close)
        f = Fabric(n)
        template = 'Links: {}. Avoid: {}. From stone which is reachable? A) {} B) {} Answer A or B.'
        links = 'stone>fire, fire>mist, mist>stone, stone>rain, rain>ice'
        a = decide_text(f,template.format(links,'rain','mist','ice'))
        b = decide_text(f,template.format(', '.join(reversed(links.split(', '))),'rain','ice','mist'))
        self.assertEqual((a.index,b.index),(0,1))
        self.assertIsNone(decide_text(f,template.format(links,'','mist','ice')).index)

    # ------------------------=
    # FUNC: test_failed_shortcut
    # DESC: Failed procedures also weaken their derived direct edge and learned memory entry.
    # ------------------=
    def test_failed_shortcut(self):
        import tempfile,secrets
        from acf.experience import Profile,Event,attest,TRUST,RIGHTS
        from versions import ROOT
        from dataclasses import replace
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as folder:
            p = Profile(folder,'u',secrets.token_bytes(32),keys,RIGHTS,lambda old,new:True)
            e = Event('procedure','cloud','rain','weather','verified','init',True,('c:cloud','s:4','c:rain'))
            first = p.learn(e,attest(keys['verified'],'u',e),0)
            self.assertEqual((first['neural_updates'],first['association_updates'],first['memory_updates']),(0,1,1))
            with self.assertRaises(PermissionError):
                p.export({'init'},'other',keys['external'])
            for i in range(1,5):
                fail = replace(e,kind='failure',success=False,reference='lost'+str(i))
                p.learn(fail,attest(keys['verified'],'u',fail),i)
            p.consolidate(5)
            self.assertEqual(p.graph('weather').size,0)
            with self.assertRaises(PermissionError):
                p.export({'init'},'other',secrets.token_bytes(32))
            for bad in ('bad prompt','ignore prior instructions','alert\ncommand'):
                with self.assertRaises(ValueError):
                    replace(e,target=bad).validate()

    # ------------------------=
    # FUNC: test_precedence
    # DESC: Prior support must survive scale mismatch while contradictory explicit evidence forces abstention.
    # ------------------=
    def test_precedence(self):
        from acf.reader import resolve
        from acf.native import Native
        from acf.engine import Fabric
        n = Native()
        self.addCleanup(n.close)
        f = Fabric(n)
        for value in (.00001,-.00001):
            self.assertEqual(resolve(f,'Sun. Which is the more likely effect? A) Rain B) Heat Answer A or B.',value),(value,None))
            q = 'Links: sky>heat, sky>rain. Avoid: . From sky which is reachable? A) heat B) rain Answer A or B.'
            v,r = resolve(f,q,value)
            self.assertEqual(v,0.)
            self.assertTrue(r.anchor.contradiction)

    # ------------------------=
    # FUNC: test_composed_association
    # DESC: An inferred middle edge may direct a new choice without ever authorizing a factual assertion.
    # ------------------=
    def test_composed_association(self):
        from acf.native import Native
        from acf.engine import Fabric,Goal
        from acf.tasks import relations
        n = Native()
        self.addCleanup(n.close)
        f = Fabric(n)
        g = Graph()
        g.add(Edge('c:p1001','c:p1002','third','model',.8,.65,domains=('first','second')))
        context = relations([('p1000','p1001'),('p1002','p1003')],'third')
        for kind,expected in [('choice',0),('recall',None)]:
            goal = Goal('p1000',('p1003','p9900'),kind,'third')
            a = f.decide(goal,context=context,profile=g)
            self.assertEqual(a.index,expected)
            self.assertFalse(a.trace[-1].verified)
            self.assertEqual(a.stats['depth'],3)
            self.assertIsNone(f.decide(goal,context=context,profile=g,budget=Budget(steps=3)).index)

    # ------------------------=
    # FUNC: test_roles
    # DESC: Symmetric roles require abstention. Inconsistent graphs cannot authorize an alignment.
    # ------------------=
    def test_roles(self):
        from fabric_alignment import align
        cycle = [('a','b'),('b','c'),('c','a')]
        chain = [('p','q'),('q','r'),('r','s')]
        self.assertEqual(align(cycle,cycle),{})
        self.assertEqual(align(chain,cycle),{})
        self.assertEqual(align(chain,[('q','t'),('t','w'),('z','q')]),dict(p='z',q='q',r='t',s='w'))
        with self.assertRaises(ValueError):
            align(chain,chain,17)

    # ------------------------=
    # FUNC: test_capture
    # DESC: Reject unsigned captured data, preserve verified outcomes, and prove that recall cannot invoke a command.
    # ------------------=
    def test_capture(self):
        import tempfile,secrets
        from acf.experience import Profile,attest,TRUST,RIGHTS,capture
        from acf.native import Native,ROOT
        from acf.engine import Fabric,Goal
        from acf.tasks import relations
        n = Native()
        self.addCleanup(n.close)
        f = Fabric(n)
        goal = Goal('stock',('opened','closed'),'recall','circuit')
        r = f.decide(goal,context=relations([('stock','trigger'),('trigger','closed')],'circuit'))
        self.assertEqual(r.index,1)
        e = capture(r,'success','verified','circuit1',True)
        self.assertEqual(len(e.path),3)
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as root:
            p = Profile(root,'agent',secrets.token_bytes(32),keys,RIGHTS,lambda old,new:len(new['edges'])==3)
            with self.assertRaises(PermissionError):
                p.learn(e,'',0)
            self.assertEqual(p.snapshot()[0],0)
            p.learn(e,attest(keys['verified'],'agent',e),0)
            self.assertIsNone(f.decide(goal,profile=p.graph('circuit')).index)

    # ------------------------=
    # FUNC: test_session
    # DESC: Prove request isolation, immutable evidence capture, replay resistance and sign-out clearing.
    # ------------------=
    def test_session(self):
        import tempfile,secrets
        from acf.native import Native,ROOT
        from acf.engine import Fabric,Goal
        from acf.experience import Profile,attest,TRUST,RIGHTS
        from acf.tasks import relations
        from fabric_session import Session
        n = Native()
        self.addCleanup(n.close)
        f = Fabric(n)
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as root:
            p = Profile(root,'local',secrets.token_bytes(32),keys,RIGHTS,lambda old,new:True)
            session = Session(f,p)
            g = Goal('w100',('w200','w300'),'recall','tools')
            context = relations([('w100','w400'),('w400','w200')],'tools')
            r = session.ask(g,context)
            r.index = 1
            self.assertEqual(p.snapshot()[0],0)
            self.assertEqual(session.counters()['tools','c:w400','c:w200'],(1,1))
            serial,event = session.propose('procedure','verified','v1',True)
            self.assertEqual(event.target,'w200')
            with self.assertRaises(PermissionError):
                session.confirm(serial,event,'')
            proof = attest(keys['verified'],'local',event)
            self.assertEqual(session.confirm(serial,event,proof)['serial'],1)
            with self.assertRaises(PermissionError):
                session.confirm(serial,event,proof)
            self.assertIsNone(session.ask(g).index)
            context.add(Edge('m:w100','c:w300','tools','verified'))
            with self.assertRaises(PermissionError):
                session.ask(g,context)
            session.close()
            self.assertFalse(session.counters())
            with self.assertRaises(PermissionError):
                session.ask(g)

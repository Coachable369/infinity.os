"""One-factor CPU proxies. Never substitute these tiny training runs for production scaling laws."""
from qa18_fit import *
from nsg import models
from statistics import median

class Probe(nn.Module):
    # ------------------------=
    # FUNC: __init__
    # DESC: Match information and use the same head size at all widths.
    # ------------------=
    def __init__(self,depth,width,heads,window):
        super().__init__()
        self.word=nn.Embedding(SIZE,32,padding_idx=0)
        self.enc=nn.Linear(32,width)
        self.blocks=nn.ModuleList([nn.TransformerEncoderLayer(width,heads,2*width,0.,batch_first=True)
                                   for _ in range(depth)])
        self.head=nn.Sequential(nn.Linear(width,128),nn.GELU(),nn.Linear(128,len(CLASSES)))
        self.window=window
        a=torch.arange(window)[:,None]*torch.exp(-torch.arange(0,width,2)*9.21/width)
        self.register_buffer('position',.08*torch.cat((a.sin(),a.cos()),1))

    # ------------------------=
    # FUNC: forward
    # DESC: Explicitly reject overflow instead of giving the short model the end of a sample.
    # ------------------=
    def forward(self,x):
        if x.shape[1]>self.window:
            raise ValueError('probe window')
        mask=x[:,:,0]==0
        y=self.enc(self.word(x).sum(2))+self.position[:x.shape[1]]
        for layer in self.blocks:
            y=layer(y,src_key_padding_mask=mask)
        return self.head(y[:,0])

# ------------------------=
# FUNC: probe
# DESC: Fix curriculum and step counts. Log actual cost, parameter count and held-out accuracy.
# ------------------=
def probe(config,seed,tests):
    torch.manual_seed(seed)
    net=Probe(*config)
    opt=torch.optim.AdamW(net.parameters(),lr=.0007)
    rows=list(phrases())
    rng=random.Random(917)
    start=time.process_time()
    for step in range(48):
        part=rng.sample(rows,24)
        x=pack([['read',*ws] for ws,_ in part])
        y=torch.tensor([k for _,k in part])
        loss=F.cross_entropy(net(x),y)
        opt.zero_grad()
        loss.backward()
        nn.utils.clip_grad_norm_(net.parameters(),1)
        opt.step()
    cpu=time.process_time()-start
    net.eval()
    with torch.inference_mode():
        fit=int((net(x).argmax(1)==y).sum())
        truth=torch.tensor([CLASSES.index(k) for q,k,_ in tests])
        hits=[]
        latency=[]
        for pos in [12,108,246,502]:
            if pos>net.window:
                hits.append(None)
                continue
            batch=pack([['read']+['aside']*(pos-len(tokens(q))-1)+tokens(q) for q,k,_ in tests])
            for i in range(3):
                start=time.perf_counter_ns()
                p=net(batch).argmax(-1)
                if pos==12:
                    latency.append((time.perf_counter_ns()-start)/1e6)
            hits.append(int((p==truth).sum()))
        fresh=pack([['read']+tokens(q) for q,k,_ in tests])
        exact=int((net(fresh).argmax(-1)==truth).sum())
    return dict(config=config,seed=seed,fit=fit,n=24,novel=exact,delayed=hits,cpu=cpu,
                parameters=sum(p.numel() for p in net.parameters()),batch_ms=median(latency))

# ------------------------=
# FUNC: main
# DESC: Compare the unchanged interface to direct and learned projections on the same probes.
# ------------------=
def main(out):
    require(shutil.disk_usage(ROOT).free>536870912)
    roles,net=models()
    tests=validate(net)
    results=[]
    for config in [(3,128,4,112),(4,128,4,112),(6,128,4,112),(3,256,4,112),(3,384,4,112),
                   (3,128,8,112),(3,128,4,256),(3,128,4,512)]:
        for seed in (818,819):
            record=probe(config,seed,tests)
            results.append(record)
            print(config,seed,record['novel'],record['cpu'])
    native=Native()
    try:
        truth=targets().numpy()
        results2={}
        with torch.inference_mode():
            x=pack([tokens(q) for q,k,_ in tests])
            y=net(x)
            vectors=dict(original=[native.encode(q) for q,k,_ in tests],
                pooled=(y.sum(1)/x[:,:,0].ne(0).sum(1,keepdim=True)).numpy(),
                adapter=net.project(x).numpy(),dedicated=roles.project(x).numpy())
            for name,rows in vectors.items():
                pairs=[(v,CLASSES.index(k)) for v,(_,k,_) in zip(rows,tests) if v is not None]
                results2[name]=dict(n=len(pairs),nearest=sum(int((truth@v).argmax()==i) for v,i in pairs),
                   route=sum(native.route(v)==native.route(truth[i]) for v,i in pairs))
        save(out,'capacity',dict(runs=results,interface=results2,rss=resource.getrusage(0).ru_maxrss))
        print(results2)
        require(len(results)==16)
    finally:
        native.close()

if __name__=='__main__':
    main(output())

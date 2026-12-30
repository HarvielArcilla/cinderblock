import random,heapq,statistics as st,collections
PER=40  # items per 4 KB block
def world(seed,layers,window):
    """layers: (count, bases per item (lo,hi), inputs per basis (lo,hi), skew). Records of all layers arrive interleaved in time."""
    rnd=random.Random(seed); order=[]
    for l,(c,*_) in enumerate(layers):
        # a layer starts somewhat after the one before
        order+= [(rnd.random()*1.0+l*0.05,l) for _ in range(c)]
    order.sort(); byl=[[] for _ in layers]; D=[]; U=[]; L=[]
    for _,l in order:
        x=len(D); (c,(a,b),(na,nb),skew)=layers[l]; rs=[]
        if l==0 or not byl[l-1]: rs=[()]; l=0
        else:
            for _ in range(rnd.randint(a,b)):
                need=set()
                for _ in range(rnd.randint(na,nb)):
                    pool=byl[l-1]
                    if skew: i=int(len(pool)*rnd.random()**skew)
                    else: i=len(pool)-1-int(min(len(pool),window)*rnd.random())
                    need.add(pool[i])
                rs.append(tuple(need))
        D.append(rs); U.append([]); L.append(l); byl[l].append(x)
        for p in {p for r in rs for p in r}: U[p].append(x)
    return D,U,byl
def sweep(D,U,ask):
    heap=list(ask); heapq.heapify(heap); seen=set(ask); fell=set(); vis=[]
    A=set(ask)
    while heap:
        x=heapq.heappop(heap); vis.append(x)
        if x in A or all(any(p in fell for p in r) for r in D[x]):
            fell.add(x)
            for y in U[x]:
                if y not in seen: seen.add(y); heapq.heappush(heap,y)
    return fell,vis
def cascade(D,U,ask):
    """The usual way: a queue, follow each void item, open every item that uses it and lower its count."""
    cnt={}; dead=set(); fell=set(ask); q=collections.deque(ask); vis=list(ask)
    while q:
        p=q.popleft(); vis.append(p)
        for y in U[p]:
            vis.append(y)
            if y in fell: continue
            for i,r in enumerate(D[y]):
                if p in r: dead.add((y,i))
            if all((y,i) in dead for i in range(len(D[y]))): fell.add(y); q.append(y)
    return fell,vis
def loads(vis,cap):
    c=collections.OrderedDict(); n=0
    for x in vis:
        b=x//PER
        if b in c: c.move_to_end(b)
        else:
            n+=1; c[b]=1
            if len(c)>cap: c.popitem(last=False)
    return n
K=1000
cases=[
("Security advisories",[(20*K,(1,1),(1,1),0),(150*K,(1,2),(1,1),1.5),(250*K,(1,1),(2,6),2),(400*K,(1,1),(1,2),1.5)],0),
("AI agent memory",[(50*K,(1,1),(1,1),0),(500*K,(1,3),(1,1),0),(300*K,(1,2),(1,3),0),(100*K,(1,2),(2,4),0)],20*K),
("Data and ML lineage",[(5*K,(1,1),(1,1),0),(100*K,(1,1),(1,3),1.5),(300*K,(1,1),(1,4),1.3),(300*K,(1,2),(1,2),1.3)],0),
("Access grants",[(20*K,(1,1),(1,1),0),(100*K,(1,2),(1,1),1.5),(300*K,(1,2),(1,1),1.3),(400*K,(1,3),(1,1),1.3)],0),
("Compliance evidence",[(300*K,(1,1),(1,1),0),(150*K,(1,3),(1,3),0),(50*K,(1,1),(3,8),0)],50*K),
("Medical evidence",[(100*K,(1,1),(1,1),0),(100*K,(1,2),(3,8),1.3),(50*K,(1,3),(1,3),1.3)],0),
("Supplier certificates",[(10*K,(1,1),(1,1),0),(200*K,(1,2),(1,2),1.3),(300*K,(1,1),(2,8),1.3)],0),
("Threat intelligence",[(1*K,(1,1),(1,1),0),(600*K,(1,3),(1,1),1.5),(300*K,(1,2),(1,2),1.2)],0),
]
print("| Use case | items | affected | fell | blocks: minimum | sweep | cascade, cache 1% | cascade / sweep |")
for name,layers,w in cases:
    D,U,byl=world(7,layers,w or 1); rnd=random.Random(3); n=len(D); cap=max(1,n//PER//100); rows=[]
    src=[x for x in byl[0] if U[x]]
    # remove sources, weighted to those that matter: 30 random ones and take those with most effect
    for x in rnd.sample(src,200):
        f,v=sweep(D,U,[x]); rows.append((len(v),x))
    rows.sort(); pick=[rows[int(len(rows)*q)][1] for q in (.5,.9,.99)]
    for q,x in zip(("median","p90","p99"),pick):
        f,v=sweep(D,U,[x]); g,c=cascade(D,U,[x]); assert f==g
        low=len({y//PER for y in v}); s=loads(v,1); k=loads(c,cap); assert s==low
        print(f"| {name}, {q} | {n:,} | {len(v):,} | {len(f):,} | {low:,} | {s:,} | {k:,} | {k/s:.1f}x |",flush=True)

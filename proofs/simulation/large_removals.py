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

import sys
print("| case | request | items/block | affected | sweep = minimum | cascade | ratio | whole graph, blocks |")
for name,layers,w in cases:
    D,U,byl=world(7,layers,w or 1); n=len(D); src=[x for x in byl[0] if U[x]]
    for frac in (0.01,0.1):
        ask=sorted(random.Random(5).sample(src,max(1,int(len(src)*frac))))
        f,v=sweep(D,U,ask); r=ask[:]; random.Random(1).shuffle(r); g,c=cascade(D,U,r); assert f==g
        for per in (40,200):
            PER=per; cap=max(1,n//per//100); s_=loads(v,1); assert s_==len({y//per for y in v}); k=loads(c,cap)
            print(f"| {name} | {len(ask):,} sources | {per} | {len(v):,} | {s_:,} | {k:,} | {k/s_:.1f}x | {n//per:,} |",flush=True)

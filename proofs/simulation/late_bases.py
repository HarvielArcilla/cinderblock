# The candidate: count only the bases whose inputs were valid before the item ("early").
import random,sys,collections
src=open(__import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)),'small_removals.py')).read(); exec(src[:src.index('print("| Use case')])
class DB:
    def __init__(s,D,U):
        n=len(D); s.B=[]; s.of=[[] for _ in range(n)]; s.use=[[] for _ in range(n)]
        s.at=[0]*n; s.cnt=[0]*n; s.clock=1; s.work=0
        for x in range(n):
            for r in D[x]: s.put(x,r)
    def put(s,x,r):
        b=len(s.B); miss=sum(s.at[p]==0 for p in r); s.B.append([x,r,miss,False]); s.of[x].append(b)
        for p in r: s.use[p].append(b)
        if miss==0:
            if s.at[x]==0: s.rise([x])
            elif all(s.at[p]<s.at[x] for p in r): s.B[b][3]=True; s.cnt[x]+=1
        return b
    def rise(s,q):
        up=[]
        while q:
            x=q.pop()
            if s.at[x] or not any(s.B[b][2]==0 for b in s.of[x]): continue
            s.at[x]=s.clock; s.clock+=1; up.append(x); s.cnt[x]=0
            for b in s.of[x]:
                s.work+=1; s.B[b][3]=s.B[b][2]==0; s.cnt[x]+=s.B[b][3]
            for b in s.use[x]:
                s.work+=1; s.B[b][2]-=1
                if s.B[b][2]==0 and not s.at[s.B[b][0]]: q.append(s.B[b][0])
        return up
    def cut(s,xs):
        """take the sources away"""
        q=[]
        for x in xs:
            for b in s.of[x]:
                if not s.B[b][1]:
                    s.B[b][2]=1
                    if s.B[b][3]: s.B[b][3]=False; s.cnt[x]-=1; q.append(x)
        down=[]
        while q:
            x=q.pop()
            if not s.at[x] or s.cnt[x]: continue
            s.at[x]=0; down.append(x)
            for b in s.use[x]:
                s.work+=1; B=s.B[b]; B[2]+=1
                if B[3]:
                    B[3]=False; s.cnt[B[0]]-=1
                    if s.cnt[B[0]]==0: q.append(B[0])
        back=s.rise(list(down)); return down,back
    def refresh(s,x,b,budget):
        """late basis b for x: move x and what rests on it to the end, if this is small and b does not rest on x"""
        r=s.B[b][1]; seen={x}; st=[x]; w=0
        while st:
            y=st.pop()
            for c in s.use[y]:
                w+=1
                if w>budget: s.work+=w; return False
                if s.B[c][3] and s.B[c][0] not in seen: seen.add(s.B[c][0]); st.append(s.B[c][0])
        s.work+=w
        if any(p in seen for p in r): return False
        for y in sorted(seen,key=lambda y:s.at[y]):
            s.at[y]=s.clock; s.clock+=1
        for y in seen:
            for c in s.use[y]+s.of[y]:
                B=s.B[c]; e=B[2]==0 and s.at[B[0]]>0 and all(s.at[p]<s.at[B[0]] for p in B[1])
                if e!=B[3]: B[3]=e; s.cnt[B[0]]+=1 if e else -1
        assert all(s.cnt[y]>0 for y in seen); return True
def truth(db):
    v=set(); miss=[len(b[1]) for b in db.B]; q=[b[0] for b in db.B if not b[1] and b[2]==0]
    while q:
        x=q.pop()
        if x in v: continue
        v.add(x)
        for b in db.use[x]:
            miss[b]-=1
            if miss[b]==0: q.append(db.B[b][0])
    return v
if __name__=="__main__":
    print("| case | late bases | refresh | void | suspended | needless | steps | steps/void |")
    for name,layers,w in cases:
        layers=[(max(1,c//10),a,b,k) for c,a,b,k in layers]; w=(w or 10)//10
        D,U,byl=world(7,layers,w); n=len(D)
        for late in (0,.05):
            for budget in ((0,) if late==0 else (0,8,64)):
                db=DB(D,U); rnd=random.Random(1); fixed=0;nl=0
                for _ in range(int(late*n)):
                    x=rnd.randrange(n); ys=[p for p in (rnd.randrange(n) for _ in range(rnd.randint(1,2)))]
                    if x in ys: continue
                    b=db.put(x,tuple(set(ys))); 
                    if db.B[b][2]==0 and not db.B[b][3]:
                        nl+=1
                        if budget: fixed+=db.refresh(x,b,budget)
                db.work=0; src=[x for x in byl[0] if U[x]]; V=S=0
                for _ in range(200):
                    x=rnd.choice(src)
                    if not db.at[x]: continue
                    d,b=db.cut([x]); V+=len(d)-len(b); S+=len(d)
                assert {x for x in range(n) if db.at[x]}==truth(db)
                print(f"| {name} | {nl} | {budget or '-'} ({fixed}) | {V} | {S} | {S-V} | {db.work} | {db.work/max(V,1):.1f} |",flush=True)

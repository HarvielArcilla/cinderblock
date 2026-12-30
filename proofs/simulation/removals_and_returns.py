import random
exec(open(__import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)),'late_bases.py')).read().split('if __name__')[0])
class Keep(DB):
    def __init__(s,D,U): s.old=[0]*len(D); super().__init__(D,U)
    def rise(s,q):
        up=[]
        while q:
            x=q.pop()
            if s.at[x] or not any(s.B[b][2]==0 for b in s.of[x]): continue
            o=s.old[x]
            if not(o and any(s.B[b][2]==0 and all(s.at[p]<o for p in s.B[b][1]) for b in s.of[x])): o=s.clock
            s.at[x]=s.old[x]=o; s.clock+=1; up.append(x); s.cnt[x]=0
            for b in s.of[x]:
                s.work+=1; s.B[b][3]=s.B[b][2]==0 and all(s.at[p]<o for p in s.B[b][1]); s.cnt[x]+=s.B[b][3]
            for b in s.use[x]:
                s.work+=1; B=s.B[b]; B[2]-=1
                if B[2]==0:
                    if not s.at[B[0]]: q.append(B[0])
                    elif all(s.at[p]<s.at[B[0]] for p in B[1]): B[3]=True; s.cnt[B[0]]+=1
        return up
def give(db,x):
    for b in db.of[x]:
        if not db.B[b][1] and db.B[b][2]==1:
            db.B[b][2]=0
            if not db.at[x]: db.rise([x])
            else: db.B[b][3]=True; db.cnt[x]+=1
print("| case | new place: void, needless, steps | kept place: void, needless, steps |")
for name,layers,w in cases:
    layers=[(max(1,c//10),a,b,k) for c,a,b,k in layers]; w=(w or 10)//10
    D,U,byl=world(7,layers,w); n=len(D); src=[x for x in byl[0] if U[x]]; out=[]
    for C in (DB,Keep):
        db=C(D,U); rnd=random.Random(2); V=S=0; db.work=0
        for _ in range(8):
            xs=rnd.sample(src,max(1,len(src)//10))
            d,b=db.cut(xs); V+=len(d)-len(b); S+=len(d)
            for x in xs: give(db,x)
        assert {x for x in range(n) if db.at[x]}==truth(db)==set(range(n)); out.append(f"{V:,}, {S-V:,}, {db.work:,}")
    print("|",name,"|",*(o+" |" for o in out),flush=True)

import random,json
from pathlib import Path
names=['Game frame tick quantization','Mesh vertex axis mapping','Publishing public field selection','Dispatch queue priority']
alt=['Quantize ticks for game frames','Map vertex coordinates for the mesh','Select fields for public publishing','Prioritize the dispatch queue']
spec=['Convert each integer timestamp to a multiple of one fixed integer step, consistently either floor or ceiling.','Transform each xyz triple by a fixed signed permutation (one use per axis).','Return the fixed subset of keys for each object as an object, preserving values.','Sort each list by the same fixed category order.']
def make(i,d):
 r=random.Random(317+10*d+i)
 n=r.randint(5,13)
 u=r.choice([0,n-1])
 p=r.sample(range(3),3)
 signs=r.choices([-1,1],k=3)
 fields=r.sample(list('ABCDEFG'),3)
 priority=r.sample(list('WXYZ'),4)
 def batch(j):
    k=100*j
    if i==0:
        x=list(range(k+1,k+31)) if not j else r.sample(range(k+1,k+90),6)
        y=[(z+u)//n*n for z in x]
    if i==1:
        x=[r.sample(range(k+1,k+90),3) for _ in range(4)]
        y=[[a[b]*s for b,s in zip(p,signs)] for a in x]
    if i==2:
        x=[dict(zip('ABCDEFG',r.sample(range(k+1,k+90),7))) for _ in range(3)]
        y=[{b:a[b] for b in fields} for a in x]
    if i==3:
        x=[r.sample(list('WXYZ'),4 if not j else t) for t in [4,3,2,4]]
        y=[sorted(a,key=priority.index) for a in x]
    return [x,y]
 return [batch(j) for j in range(7)]
if __name__=='__main__':
 with Path('fixed.json').open('x') as f:json.dump([[make(i,d) for i in range(4)] for d in range(2)],f)

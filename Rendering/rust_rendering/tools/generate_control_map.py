import json,struct,collections
b=open('CAD/RANA16.glb','rb').read(); n=struct.unpack_from('<I',b,12)[0]; j=json.loads(b[20:20+n]); data=20+n+8
vs=[]; groups=collections.defaultdict(list); g=''
def key(p):return tuple(round(x,2) for x in p)
def tri(v):return tuple(sorted(map(key,v)))
for line in open('CAD/RANA-16 v5.obj'):
 s=line.split()
 if not s: continue
 if s[0]=='v':
  x,y,z=map(float,s[1:4]);vs.append((x,z,-y))
 elif s[0]=='g':g=' '.join(s[1:])
 elif s[0]=='f':
  v=[vs[int(x.split('/')[0])-1] for x in s[1:]]
  for i in range(1,len(v)-1):groups[g].append(tri([v[0],v[i],v[i+1]]))
controls=['D-U','D-L','D-D','D-R','Enter','Button 1','Button 2','Button 3','Button 4','Back','Toggle','Slider','L1','L2','R1','R2','Button Top']
lookup={t:i+1 for i,g in enumerate(controls) for t in groups[g]}
def accessor(idx):
 a=j['accessors'][idx]; v=j['bufferViews'][a['bufferView']]; start=data+v.get('byteOffset',0)+a.get('byteOffset',0); fmt={5126:'f',5123:'H',5125:'I',5121:'B'}[a['componentType']]; count={'SCALAR':1,'VEC3':3}[a['type']]; stride=v.get('byteStride',struct.calcsize(fmt)*count);return [struct.unpack_from('<'+fmt*count,b,start+i*stride) for i in range(a['count'])]
out=[]; found=collections.Counter()
for p in j['meshes'][1]['primitives']:
 pos=accessor(p['attributes']['POSITION']); inds=accessor(p['indices']);
 for i in range(0,len(inds),3):
  k=tri([pos[inds[i+k][0]] for k in range(3)]); c=lookup.get(k,0);out.append(c);found[c]+=bool(c)
print('OBJ',[(g,len(groups[g])) for g in controls]);print('matched',[(controls[i-1],n) for i,n in found.items() if i]);print('total',len(out))
open('Rendering/rust_rendering/src/control_triangles.bin','wb').write(bytes(out))

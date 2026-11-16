"""Build-time national OSM snapshot, bounded tiles; never queried from the app."""
import urllib.request,urllib.parse,json,concurrent.futures,time
from pathlib import Path
p=Path(__file__).parent
jobs=[]
for s,n in [(41,44),(44,47),(47,49),(49,51.2)]:
 for w,e in [(-5,0),(0,4),(4,7),(7,10)]:jobs.append((s,w,n,e))
def fetch(b):
 f=p/('motorways-'+str(b[0])+'-'+str(b[1])+'.json')
 if f.exists():return f.name,'cached'
 q='[out:json][timeout:30];way[highway=motorway]('+','.join(map(str,b))+');out body geom;'
 try:
  u='https://overpass-api.de/api/interpreter?'+urllib.parse.urlencode({'data':q})
  raw=urllib.request.urlopen(urllib.request.Request(u,headers={'User-Agent':'Hypercruise offline road audit'}),timeout=40).read(20000000)
  d=json.loads(raw);assert 'elements' in d and not d.get('remark');f.write_bytes(raw);return f.name,len(d['elements'])
 except Exception as e:return f.name,str(e)
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
 for r in ex.map(fetch,jobs):print(r,flush=True)

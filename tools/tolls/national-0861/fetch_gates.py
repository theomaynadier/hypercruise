import urllib.request,urllib.parse,json,hashlib
from pathlib import Path
P=Path(__file__).parent
query='[out:json][timeout:50];(node[barrier=toll_booth](41,-5.5,51.3,9.8);node[highway=toll_gantry](41,-5.5,51.3,9.8););out body;'
for host in ['https://maps.mail.ru/osm/tools/overpass/api/interpreter']:
 try:
  url=host;req=urllib.request.Request(url,data=urllib.parse.urlencode({'data':query}).encode(),headers={'Content-Type':'application/x-www-form-urlencoded','User-Agent':'Hypercruise/0.8.61'});b=urllib.request.urlopen(req,timeout=58).read();d=json.loads(b);(P/'osm-gates.json').write_bytes(b);(P/'osm-source.json').write_text(json.dumps(dict(url=host,query=query,sha256=hashlib.sha256(b).hexdigest(),count=len(d['elements']),checkedAt='2026-10-23')));print('gates',len(d['elements']));break
 except Exception as e:print(host,e,flush=True)

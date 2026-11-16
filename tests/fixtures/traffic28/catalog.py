import csv,urllib.request,re,concurrent.futures,json,xml.etree.ElementTree as E
from pathlib import Path
p=Path(__file__).parent;base='https://tipi.bison-fute.gouv.fr/bison-fute-ouvert/publicationsDIR/TRAFICOLOR-DIR/'
rows=list(csv.reader(open(p/'refDir.csv'),delimiter=';'))[1:];refs={r[0]:r for r in rows if len(r)==19 and r[14] and r[15]};print('refs',len(refs),flush=True)
names=['ALIENOR','TRAFIC_TraficStBrieuc','TRAFIC_TraficTriskell56','TraficBreizhNantes','TraficBreizhRennes','TraficCaen','TraficDirmc','TraficErato','TraficGentiane','TraficHyrondelle','TraficLille','TraficLimoges','TraficLyon','TraficMarius','TraficMyrabel','TraficRouen'];ns={'d':'http://datex2.eu/schema/2/2_0'}
def f(n):
 try:
  s=urllib.request.urlopen(base+n+'/',timeout=15).read().decode();links=re.findall(r'href="([^"?]+\.xml)"',s);link=sorted(links)[-1];b=urllib.request.urlopen(base+n+'/'+link,timeout=15).read();(p/(n+'-live.xml')).write_bytes(b);rt=E.fromstring(b);ids=[x.get('id') for x in rt.findall('.//d:measurementSiteReference',ns)];matches=[refs[i] for i in ids if i in refs];print(n,len(ids),len(matches),sorted({r[18] for r in matches}),flush=True);return {'name':n,'ids':[r[0] for r in matches]}
 except Exception as e:print(n,str(e),flush=True);return None
with concurrent.futures.ThreadPoolExecutor(max_workers=5) as ex:out=list(ex.map(f,names))
(p/'catalog.json').write_text(json.dumps([x for x in out if x]))

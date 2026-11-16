import urllib.request,concurrent.futures,json,hashlib,re
from pathlib import Path
from bs4 import BeautifulSoup
P=Path(__file__).parent;O=P/'raw';O.mkdir(exist_ok=True)
urls={
'SFTRF':'https://www.sftrf.fr/tarifs-autoroute/','ATMB':'https://www.atmb.com/telepeage-tarifs/tarifs-peage-autoroute-blanche-a40-vehicules-legers/',
'Adelac':'https://www.a41-adelac.com/','Albea':'https://www.a150-albea.fr/','ALIAE':'https://www.aliae.com/','Alicorne':'https://a88-alicorne.fr/tarifs/','Alienor':'https://www.a65-alienor.com/','ALIS':'https://www.alis-sa.com/fr/tarifs','Arcour-Cofiroute-ASF-ESCOTA-Arcos':'https://www.vinci-autoroutes.com/fr/conseils/autoroute-mode-demploi/tarifs-peage-vinci-autoroutes/',
'APRR-AREA':'https://voyage.aprr.fr/tarifs-de-peage','Atlandes':'https://www.a63-atlandes.fr/fr/tarifs-2026-les-details-du-projet/','Sanef-SAPN':'https://www.autoroutes.sanef.com/fr/tarifs-peage','CCISE':'https://www.pontsnormandietancarville.fr/les-tarifs/','CEVM':'https://www.leviaducdemillau.com/sites/viaducdemillau/accueil-viaduc-de-millau/tarifs-du-peage.html',
'ATOSCA':'https://www.atosca.fr/','AMEDEA':'https://www.a412-autoroute.fr/','Prado':'https://www.tunnelsprado.com/tarifs','BPNL':'https://www.peripheriquenord.com/produits/tarif-au-passage/','Pont-Re':'https://www.pont-iledere.fr/tarifs-et-abonnements/particuliers/tarifs-pont-ile-de-re/','MontBlanc':'https://www.tunnelmb.net/fr-FR/tarifs','Frejus':'https://www.sftrf.fr/tarifs-tunnel/','DIT':'https://www.ecologie.gouv.fr/politiques-publiques/peages-autoroutes-france','Gares':'https://www.data.gouv.fr/api/1/datasets/gares-de-peage-du-reseau-routier-national-concede/'}
for item in json.load(open(P.parent/'baseline-0857.json'))['sources']:urls['source-'+item['id']]=item['url']
def get(item):
 name,url=item
 try:
  with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Mozilla/5.0 Hypercruise tariff research'}),timeout=35) as r:b=r.read();ctype=r.headers.get('content-type','');final=r.url
  ext='.pdf' if b.startswith(b'%PDF') else '.html' if 'html' in ctype else '.txt';(O/(name+ext)).write_bytes(b)
  out=dict(id=name,url=url,resolvedUrl=final,status='ok',bytes=len(b),sha256=hashlib.sha256(b).hexdigest(),file=name+ext)
  if ext=='.html':
   soup=BeautifulSoup(b,'html.parser');out['title']=soup.title.get_text() if soup.title else ''
   out['links']=[dict(label=a.get_text(' ',strip=True),url=urllib.parse.urljoin(final,a['href'])) for a in soup.select('a[href]') if re.search(r'tarif|2026|\.pdf',a.get_text(' ')+a['href'],re.I)][:80]
   (O/(name+'.text')).write_text(soup.get_text(' ',strip=True))
  if name=='Gares':out['resources']=json.loads(b).get('resources',[])
  return out
 except Exception as e:return dict(id=name,url=url,status='failed',error=str(e))
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as ex:results=list(ex.map(get,urls.items()))
(P/'source-research.json').write_text(json.dumps(results,indent=2,ensure_ascii=False))
for r in results:print(r['id'],r['status'],r.get('bytes',r.get('error')),flush=True)

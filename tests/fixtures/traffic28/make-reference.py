from pathlib import Path
import csv,json
from pyproj import Transformer
p=Path(__file__).parent;out=p.parent/'traffic-project/Hypercruise-0.8.28-TRAFIC';t=Transformer.from_crs('EPSG:2154','EPSG:4326',always_xy=True)
rows=list(csv.reader(open(p/'refDir.csv'),delimiter=';'))[1:];rows={r[0]:r for r in rows if len(r)==19 and r[14] and r[15]}
labels={'TraficCaen':'Caen · DIR Nord-Ouest','TraficDirmc':'Massif central · DIR','TraficErato':'Toulouse · DIR Sud-Ouest','TraficGentiane':'Grenoble · DIR Centre-Est','TraficHyrondelle':'Saint-Étienne · DIR Centre-Est','TraficLimoges':'Centre-Ouest · DIR','TraficLyon':'Lyon · DIR Centre-Est','TraficMarius':'Marseille · DIR Méditerranée','TraficRouen':'Rouen · DIR Nord-Ouest'}
regions=[]
for c in json.loads((p/'catalog.json').read_text()):
 sites=[]
 for id in c['ids']:
  r=rows[id];lon,lat=t.transform(float(r[14]),float(r[15]));
  if not(-6<lon<10 and 41<lat<52):continue
  direction=r[9].replace('_',' → ').title();sites.append([id,round(lon,6),round(lat,6),r[3],direction])
 if sites:regions.append({'id':c['name'],'label':labels[c['name']],'sites':sites})
value={'source':'Bison Futé / DIR · Licence Ouverte Etalab','referenceDate':'2026-10-19','referenceUrl':'https://tipi.bison-fute.gouv.fr/bison-fute-ouvert/publicationsDIR/QTV-DIR/refDir.csv','position':'Début du tronçon mesuré, pas la longueur de la file','regions':regions}
(out/'app/assets/traffic-reference.json').write_text(json.dumps(value,ensure_ascii=False,separators=(',',':')))
(out/'evidence/traffic-reference-summary.json').write_text(json.dumps({r['id']:len(r['sites']) for r in regions},indent=2));print([(r['id'],len(r['sites'])) for r in regions]);print(next(s for r in regions for s in r['sites'] if s[0]=='MB631.B8'))

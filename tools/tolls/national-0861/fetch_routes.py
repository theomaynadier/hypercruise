from pathlib import Path
import json,urllib.request,urllib.parse,concurrent.futures,time
P=Path(__file__).resolve().parents[3];OUT=P/'evidence/france-0861/routes';OUT.mkdir(parents=True,exist_ok=True)
cases={
 'A1-Paris-Lille':[(2.52,49.02),(3.057,50.63)],'A4-Paris-Strasbourg':[(2.63,48.85),(7.75,48.58)],'A26-Calais-Reims':[(1.85,50.95),(4.03,49.26)],
 'Cofiroute-Paris-LeMans':[(2.00,48.68),(.199,48.006)],'APRR-Paris-Lyon':[(2.65,48.45),(4.84,45.75)],'AREA-Lyon-Grenoble':[(4.92,45.72),(5.72,45.19)],'Adelac-Annecy-Geneve':[(6.12,45.9),(6.1,46.16)],
 'ATMB-Annemasse-Chamonix':[(6.27,46.19),(6.87,45.92)],'SFTRF-Aiton-Modane':[(6.26,45.56),(6.66,45.2)],'Tunnel-MontBlanc':[(6.87,45.92),(6.97,45.79)],'Tunnel-Frejus':[(6.66,45.2),(6.7,45.08)],
 'Tunnel-Puymorens':[(1.84,42.72),(1.89,42.46)],'Tunnel-MauriceLemaire':[(7.18,48.25),(7.0,48.29)],'ALIS-Alencon-Rouen':[(.083,48.43),(1.09,49.44)],'ALICORNE-Falaise-Sees':[(-.2,48.9),(.17,48.6)],'ALBEA-Barentin-Yvetot':[(.95,49.55),(.76,49.62)],
 'Alienor-Pau-Langon':[(-.35,43.33),(-.25,44.55)],'Atlandes-Bordeaux-Bayonne':[(-.58,44.84),(-1.47,43.49)],'Arcour-Artenay-Courtenay':[(1.88,48.08),(3.05,48.04)],'Millau-A75':[(3.06,44.17),(3.02,44.03)],
 'ALIAE-Montmarault-Digoin':[(2.95,46.32),(3.98,46.48)],'ARCOS-A355':[(7.71,48.66),(7.56,48.5)],'Duplex-A86':[(2.198,48.789),(2.119,48.841),(2.182,48.882)],
 'ESCOTA-Marseille-Nice':[(5.37,43.30),(7.26,43.71)],'ESCOTA-Marseille-Toulon':[(5.37,43.30),(5.93,43.12)],'ESCOTA-Hyeres-Draguignan':[(6.13,43.12),(6.46,43.54)],'ESCOTA-Aix-Sisteron':[(5.447,43.525),(5.946,44.194)],
 'ASF-Bordeaux-Toulouse':[(-.58,44.84),(1.44,43.60)],'ASF-Narbonne-Perpignan':[(3.0,43.18),(2.90,42.69)],'ASF-Nantes-Niort':[(-1.55,47.21),(-.46,46.32)],'ASF-Biarritz-Espagne':[(-1.56,43.48),(-1.80,43.35)],
 'Pont-Normandie':[(.23,49.46),(.29,49.42)],'Pont-Tancarville':[(.46,49.48),(.44,49.46)],'Prado-Marseille':[(5.37,43.3),(5.40,43.26)],'BPNL-Lyon':[(4.79,45.8),(4.87,45.79)],'Pont-Re':[(-1.20,46.16),(-1.33,46.18)],
 'Free-Nantes-Rennes':[(-1.55,47.21),(-1.68,48.11)],'Free-Corse':[(8.74,41.925),(9.15,42.306)]}
(OUT.parent/'cases.json').write_text(json.dumps(cases,indent=2))
def fetch(item):
 name,pts=item;p=OUT/(name+'.json')
 if p.exists():return name,'cached'
 query=urllib.parse.urlencode(dict(lonlats='|'.join(','.join(map(str,p)) for p in pts),profile='car-fast',alternativeidx=0,format='geojson'))
 url='https://brouter.de/brouter?'+query
 try:
  with urllib.request.urlopen(url,timeout=58) as r:data=json.load(r)
  assert data['features'][0]['geometry']['type']=='LineString';p.write_text(json.dumps(data,separators=(',',':')));return name,'ok'
 except Exception as e:return name,str(e)
with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
 results=list(ex.map(fetch,cases.items()))
for x in results:print(*x,flush=True)
(OUT.parent/'route-fetch.json').write_text(json.dumps(results,indent=2))

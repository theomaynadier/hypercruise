from pathlib import Path
import json,urllib.request,urllib.parse,concurrent.futures
P=Path(__file__).resolve().parents[3];OUT=P/'evidence/france-0862/routes';OUT.mkdir(parents=True,exist_ok=True)
cases={
'ALBEA-Yvetot':[(.975,49.543),(.816,49.625)],'ALBEA-Bolbec':[(.975,49.543),(.486,49.576)],'ALBEA-Havre':[(.975,49.543),(.23,49.515)],
'Tarare-Est-Ouvert':[(4.45,45.9),(4.62,45.84)],'Tarare-Est-Ferme':[(4.40,45.89),(4.57,45.89)],'Tarare-Lyon':[(4.37,45.9),(4.78,45.78)],
'Ollioules-Toulon':[(5.79,43.135),(5.93,43.12)],'A16-Boulogne-Amiens':[(1.665,50.676),(2.30,49.90)],
'Reims-Ouest-Paris':[(3.97,49.253),(2.67,48.86)],'Reims-Nord-Paris':[(3.94,49.24),(2.67,48.86)],'MontMarsan-Langon':[(-.40,43.92),(-.25,44.55)],
'A355-Lateral-Sud':[(7.64,48.605),(7.56,48.50)],'A355-Nord-Sud':[(7.71,48.66),(7.56,48.50)],'Pau-Langon':[(-.35,43.33),(-.25,44.55)],'Caen-Honfleur':[(-.36,49.18),(.235,49.42)],'PontLeveque-Honfleur':[(.18,49.285),(.235,49.42)],'Bourneville-Tancarville':[(.625,49.39),(.45,49.47)]}
(OUT.parent/'cases.json').write_text(json.dumps(cases,indent=2))
def fetch(x):
 n,pts=x;p=OUT/(n+'.json')
 if p.exists():return n,'cached'
 url='https://brouter.de/brouter?'+urllib.parse.urlencode(dict(lonlats='|'.join(','.join(map(str,p))for p in pts),profile='car-fast',alternativeidx=0,format='geojson'))
 try:
  with urllib.request.urlopen(url,timeout=55)as r:d=json.load(r)
  assert d['features'][0]['geometry']['type']=='LineString';p.write_text(json.dumps(d,separators=(',',':')));return n,'ok'
 except Exception as e:return n,str(e)
with concurrent.futures.ThreadPoolExecutor(max_workers=3)as ex:
 for x in ex.map(fetch,cases.items()):print(*x,flush=True)

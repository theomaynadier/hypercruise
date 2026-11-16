from pathlib import Path
import csv,json,hashlib,math
p=Path(__file__).parent;raw=(p/'radars.csv').read_bytes();rows=list(csv.DictReader(raw.decode('cp1252').splitlines(),delimiter=';'));out=[];seen=set();uncertainty={}
for r in rows:
 i=r['Numéro de radar'];lat=float(r['Latitude']);lon=float(r[' Longitude']);typ=r['Type de radar'];v=r['VMA '].strip()
 def resolution(text):
  text=text.strip();return 10**(-len(text.split('.')[1])) if '.' in text else 1
 # Decimal rounding bound, not a guarantee of surveying accuracy.
 uncertainty[i]=round(math.hypot(resolution(r['Latitude'])*111320/2,resolution(r[' Longitude'])*111320*math.cos(math.radians(lat))/2),1)
 assert i not in seen and -90<=lat<=90 and -180<=lon<=180;seen.add(i);out.append([i,lat,lon,typ,int(v) if v.isdigit() else None])
d={'version':'fr-fixed-2025-12-proximity2','checkedAt':'2026-10-23','publishedAt':'2025-12-30','source':'https://www.data.gouv.fr/datasets/liste-des-radars-fixes-en-france','license':'Licence Ouverte 2.0','sha256':hashlib.sha256(raw).hexdigest(),'coverage':'Radars fixes publiés par le ministère ; aucun inventaire exhaustif des contrôles mobiles','entries':out,'coordinateUncertainty':uncertainty}
(p.parents[1]/'app/assets/danger-data.js').write_text('(function(r){r.HCDangerData='+json.dumps(d,ensure_ascii=False,separators=(',',':'))+';if(typeof module!=="undefined")module.exports=r.HCDangerData;})(typeof window!=="undefined"?window:globalThis);\n');print('Imported fixed devices:',len(out))

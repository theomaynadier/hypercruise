"""Reproducible, strict class-1 tariff facts from operator files. Unknown is never zero."""
from pathlib import Path
import csv,json,re,unicodedata,hashlib,subprocess,collections
from pyproj import Transformer
P=Path(__file__).resolve().parent;A=P.parents[1]/'app/assets'
baseline=P/'asf-baseline.json'
if not baseline.exists():baseline.write_text((A/'toll-data.js').read_text().split('r.HCTollData=',1)[1].split(';if(typeof module',1)[0])
old=json.loads(baseline.read_text())
def norm(s):
 s=unicodedata.normalize('NFKD',s).encode('ascii','ignore').decode().upper().replace('SAINTE','STE').replace('SAINT','ST')
 return re.sub('[^A-Z0-9]','',s)
def money(s):return round(float(s.replace(',','.'))*100)
records=[];sources=[]
def addsource(file,url,valid='2026-02-01'):
 sources.append(dict(id=file,file=file,url=url,sha256=hashlib.sha256((P/file).read_bytes()).hexdigest(),validFrom=valid,validUntil='2027-02-01',vehicleClass=1,checkedAt='2026-10-20'))
def rec(src,a,b,v,roadA=None,roadB=None):records.append(dict(source=src,a=a,b=b,cents=v,roadA=roadA,roadB=roadB))
for file,folder in [('Tarifs_ASF.txt','Tarifs-peage-asf'),('Tarifs_ESCOTA.txt','Tarifs-peage-Escota'),('Tarifs_Cofiroute_Arcour.txt','Tarifs-peage-Cofiroute')]:
 addsource(file,'https://public-content.vinci-autoroutes.com/PDF/'+folder+'/'+file,'2026-06-01' if file=='Tarifs_ASF.txt' else '2026-02-01')
 for r in csv.DictReader((P/file).open(encoding='utf-8-sig'),delimiter=';'):
  if r['classe1'] not in ['#N/A','']:
   rec(file,r['nom_entree'],r['nom_sortie'],money(r['classe1']),r['autoroute_entree'],r['autoroute_sortie'])
for file in ['APRR','AREA']:
 addsource(file+'.pdf','https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_'+file+'.pdf')
 subprocess.run(['pdftotext','-layout',str(P/(file+'.pdf')),str(P/(file+'.txt'))],check=True)
 for line in (P/(file+'.txt')).read_text().splitlines():
  if file=='AREA':
   m=re.match(r'^\s*\d+\s+(.+?)\s+\d+\s+(.+?)\s+\d+,\d+\s+(\d+,\d+)\s*€',line)
   if m:rec(file+'.pdf',*m.groups()[:2],money(m[3]))
  else:
   parts=re.split(r'\s{2,}',line.strip())
   if len(parts)==8 and re.fullmatch(r'\d+,\d+',parts[2]) and all('€' in v for v in parts[3:]):rec(file+'.pdf',parts[0],parts[1],money(parts[3].replace('€','').strip()))
# Strict geometry-aware reading of Sanef's triangular class-1 table.
# Missing cells remain missing: never shift later prices into a blank column.
import pdfplumber
addsource('SANEF.pdf','https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-Sanef.pdf')
addsource('SAPN.pdf','https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-SAPN.pdf')
def cleanlabel(x):
 x=re.sub(r' AUTOROUTES? .*$','',x)
 x=re.sub(r' N°[0-9.]+','',x)
 return re.sub(r' A(?:16|29|26|1|2|4)(?: NORD| SUD)?$','',x).strip()
with pdfplumber.open(P/'SANEF.pdf') as pdf:
 page=pdf.pages[1];words=page.extract_words()
 # Three separately indexed triangles printed on the class-1 page.
 for lo,hi,first in [(113,251,"BOULOGNE EST (péage d'Herquelingue)"),(282,491,'CALAIS (péage de Setques)'),(528,769,'PARIS / NOISY-LE-GRAND (péage de Coutevroult)')]:
  prior=[];base=None;step=None
  lines=[l for l in page.extract_text_lines() if lo<=l['top']<=hi]
  for line in lines:
   row=[w for w in words if abs(w['top']-line['top'])<1.4];row.sort(key=lambda w:w['x0'])
   vals=[];i=0
   while i<len(row) and re.fullmatch(r'\d+,\d+',row[i]['text']):vals.append(row[i]);i+=1
   label=cleanlabel(' '.join(w['text'] for w in row[i:]))
   if not label or label.startswith(('AUTOROUTE','A26','A4','A16','A29','A1')):continue
   if not prior:label=first
   # The zero-price Coutevroult ramp and Setques start are valid empty-price rows.
   if not vals and prior and not label.startswith('COUTEVROULT'):continue
   if vals and base is None:base=(vals[0]['x0']+vals[0]['x1'])/2
   if len(vals)>=2 and step is None:step=(vals[1]['x0']+vals[1]['x1'])/2-base
   for v in vals:
    col=round(((v['x0']+v['x1'])/2-base)/(step or 13.8))
    if 0<=col<len(prior):rec('SANEF.pdf',prior[col],label,money(v['text']))
   prior.append(label)
# Official Journal, annexes IV and VII: exact class-1 entry/exit cells.
def triangle(road,names,rows):
 for i,row in enumerate(rows,1):
  assert len(row)==i,(road,i,row)
  for j,value in enumerate(row):
   if value is not None:rec('JO-independent-2026.pdf',names[j],names[i],money(str(value)),road,road)
triangle('A28',['ALENCON','SEES','GACE','BROGLIE','BERNAY','BRIONNE','A13'],[[6.4],[10.4,2.8],[15.4,5.8,3.2],[19.8,9.4,5.2,1.8],[25.4,13.7,9.4,5.3,3.1],[34.8,20.9,15.7,10.5,6.6,2.2]])
triangle('A65',['LANGON A62','BAZAS','CAPTIEUX','ROQUEFORT','MONT DE MARSAN','AIRE SUR ADOUR CENTRE','AIRE SUR ADOUR SUD','GARLIN','THEZE','PAU A64'],[[2],[5.7,3],[11.5,7.6,4.6],[13.7,9.5,6.5,1.8],[19.1,13.7,10.8,6.1,4.4],[19.8,14.6,11.7,7.1,5.3,None],[19.9,16.3,13.4,8.8,7,2.6,None],[25,18.4,15.5,10.9,9.1,4.8,None,2.1],[28.9,22.7,18.9,15.8,15.2,9.7,None,6.4,3.8]])
# Normalized rows retain every extracted source fact, including currently unlocated stations.
# Canonicalize exact names/road only; no fuzzy matching in the application.
priceNames=collections.defaultdict(set)
for r in records:
 for side in ['a','b']:
  priceNames[norm(r[side])].add((r.get('road'+side.upper()),r[side]))
# Keep the tested Sud-Ouest station identifiers byte-for-byte compatible.
known={norm(s['label']):s for s in old['stations'] if s['kind']!='unsupported'}
aliases={'CARCASSONNEEST':'CARCASSONNE-E','CARCASSONNEOUEST':'CARCASSONNE-O','VILLEFRANCHEDELAURAGUAIS':'VILLEFRANCHE','MONTAUBANSUD':'MONTAUBAN','TOULOUSENORDOUEST':'TOULOUSE-NORD/OUEST','TOULOUSESUDEST':'TOULOUSE-SUD/EST','LESTELLESTMARTORYE':'LESTELLE ST MARTORY','LESTELLESTMARTORYS':'LESTELLE ST MARTORY','GUICHEENTREE':'GUICHE','GUICHESORTIE':'GUICHE','STARN OULTBPV':'ST ARNOULT','STBARNOULT':'ST ARNOULT','STQUENTINFALLAVIERBARRIERE':'ST QUENTIN FAL. BARRIERE','STQUENTINFALLAVIERBRETELLE':'ST QUENTIN FAL. BRETELLE','GAREDEPEAGETHEZE':'THEZE','AIRESURLADOURCENTRE':'AIRE SUR ADOUR CENTRE','AIRESURLADOURSUD':'AIRE SUR ADOUR SUD','FLEURY':'FLEURY-EN-BIERE','CHAMANT':'PARIS / ROISSY (péage de Chamant)','MONNAIE':'TOURS CENTRE (MONNAIE)','ST ARNOULT':'PARIS (LA FOLIE BESSIN)','STARN OULT':'PARIS (LA FOLIE BESSIN)','STARN OULTBPV':'PARIS (LA FOLIE BESSIN)','STARNOULT':'PARIS (LA FOLIE BESSIN)'}
def canonical(name,road=None):
 n=norm(name)
 if n in priceNames:
  choices=priceNames[n];rd={x[0] for x in choices if x[0]}
  if road and rd and road not in rd:return None
  # A route-specific tariff key wins when there is more than one road at a name.
  if road and road in rd:return road+'|'+next(x[1] for x in sorted(choices,key=lambda x:str(x)) if x[0]==road)
  if len(rd)==1:return next(iter(rd))+'|'+next(x[1] for x in sorted(choices,key=lambda x:str(x)) if x[0] in rd)
  if not rd:return 'FR|'+n
 return None
# Place names in operator labels are explicit aliases, never fuzzy matches.
for r in records:
 if r['source']=='SANEF.pdf':
  for side in ['a','b']:
   name=r[side]
   for m in re.finditer(r"[pP]éage d(?:e |')([^)]*)",name):aliases[norm(m[1])]=name
# Use source road references in CSVs, otherwise national station-name keys.
prices=dict(old['pricesCents']);pairSources={};conflicts={}
for r in records:
 a=canonical(r['a'],r['roadA']);b=canonical(r['b'],r['roadB'])
 if not a or not b:continue
 key='~'.join(sorted([a,b]));v=r['cents']
 if key in prices and prices[key]!=v:conflicts.setdefault(key,set()).update([prices[key],v]);continue
 prices[key]=v;pairSources[key]=r['source']
for k in conflicts:prices.pop(k,None);pairSources.pop(k,None)
# Match Ministry plazas across the country, keeping old detectors as a regression baseline.
t=Transformer.from_crs(2154,4326,always_xy=True);stations=[];audit=[]
oldloc={(round(s['lat'],7),round(s['lon'],7)):s for s in old['stations']}
for r in csv.DictReader((P/'gares.csv').open(),delimiter=';'):
 lon,lat=t.transform(float(r['x'].replace(',','.')),float(r['y'].replace(',','.')))
 loc=(round(lat,7),round(lon,7))
 if loc in oldloc and oldloc[loc]['kind']!='unsupported':stations.append(oldloc[loc]);continue
 label=r['nomGare'];name=re.split(r' vers | depuis ',label,flags=re.I)[0];name=re.sub(r'^(Gare de p[eé]age |P[eé]age |BPV )','',name,flags=re.I);name=re.sub(r' (Entr[eé]e|Sortie|Bpv)$','',name,flags=re.I);n=norm(name)
 if n in aliases:name=aliases[n]
 m=re.search(r'A9(\d{3})',r['route']) or re.search(r'A(\d{4})',r['route']);road='A'+str(int(m[1])) if m else None
 key=canonical(name,road);kind='closed' if key else 'unsupported'
 if key and not any(key in k.split('~') for k in prices):kind='unsupported'
 item=dict(key=key or 'unknown|'+norm(label),label=label,lat=loc[0],lon=loc[1],kind=kind,barrier=r['typeGare']=='Bpv',road=road)
 # Open toll systems need a gate-specific price. Matrix endpoints alone do not prove one.
 if road in ['A63','A150'] and r['typeGare']=='Bpv' and ('SAUGNAC' in norm(label) or 'CASTETS' in norm(label) or road=='A150'):
  item.update(key=road+'|'+norm(label),kind='open',cents=440 if road=='A63' else 420,source='JO-independent-2026.pdf',scopeKm=40)
 if road=='A75' and 'GARESDEPEAGEDESTGERMAIN' in norm(label):item.update(key='BRIDGE|MILLAU',kind='open',cents=1130,summerCents=1380,source='https://www.leviaducdemillau.com/sites/viaducdemillau/accueil-viaduc-de-millau/tarifs-du-peage.html',scopeKm=25)
 if 'PONTNORMANDIE' in norm(label) or 'PONTTANCARVILLE' in norm(label):
  item.update(key='BRIDGE|'+('NORMANDIE' if 'NORMANDIE' in norm(label) else 'TANCARVILLE'),kind='open',cents=610 if 'NORMANDIE' in norm(label) else 290,source='https://www.pontsnormandietancarville.fr/les-tarifs/',scopeKm=8)
 # Authoritative fixed passage prices, full-road gantries only (not ramps).
 if road=='A13' and r['typeGare']=='Bpv':
  for gate,cents in [('BUCHELAY',300),('HEUDEBOUVILLE',450),('BEUZEVILLE',630),('DOZULE',420)]:
   if gate in norm(label):item.update(key='A13|'+gate,kind='open',cents=cents,source='https://www.autoroutes.sanef.com/fr/mon-voyage/peage-autoroute-a13',scopeKm=50)
 # OSM graph's current booth position; the 2025 ministry point is displaced >1km.
 if item['key']=='A10|PARIS (LA FOLIE BESSIN)':item.update(lat=48.554135,lon=1.929958,positionSource='BRouter OSM snapshot 2026-10-20: barrier=toll_booth')
 stations.append(item);audit.append(dict(label=label,key=key,kind=item['kind'],road=road))
addsource('JO-independent-2026.pdf','https://www.a63-atlandes.fr/wp-content/uploads/2026/01/joe_20260130_0025_0037.pdf')
for file,folder in [('Tarifs_A86.txt','Tarifs-Duplex-A86'),('Tarifs_Arcos.txt','Tarifs-peage-Arcos')]:addsource(file,'https://public-content.vinci-autoroutes.com/PDF/'+folder+'/'+file,'2026-01-01' if 'A86' in file else '2026-02-01')
# Preserve complex time-dependent raw schedules without pretending they are fixed gate prices.
complexRates={n:list(csv.DictReader((P/n).open(encoding='cp1252'),delimiter=';')) for n in ['Tarifs_A86.txt','Tarifs_Arcos.txt']}
asset={**old,'version':'2026-10-20-france-c1-joins2','tariffTransitions':json.loads((P/'a65-transitions-0839.json').read_text()),'checkedAt':'2026-10-20','priceSource':'https://www.vinci-autoroutes.com/fr/conseils/autoroute-mode-demploi/tarifs-peage-vinci-autoroutes/','stations':stations,'pricesCents':prices,'pairSources':pairSources,'sources':sources,'coverage':{'geography':'France métropolitaine et Corse','exhaustive':False,'class':1,'verifiedPairCount':len(prices),'plazaCount':len(stations),'supportedPlazas':sum(s['kind']!='unsupported' for s in stations),'limitations':['Tarifs horaires A86/A355 archivés, non appliqués automatiquement','Réseaux et gares sans correspondance vérifiée : tarif à confirmer','Les données OSM déterminent les portions payantes ; absence de tarif ne vaut pas gratuité']}}
(A/'toll-data.js').write_text('(function(r){r.HCTollData='+json.dumps(asset,ensure_ascii=False,separators=(',',':'))+';if(typeof module!=="undefined")module.exports=r.HCTollData;})(typeof window!=="undefined"?window:globalThis);\n')
(P/'france-tariffs-normalized.json').write_text(json.dumps({'sources':sources,'rows':records,'timeSchedules':complexRates,'additionalOfficialDocuments':['SAPN.pdf','JO-independent-2026.pdf','ALIAE.pdf','FREJUS.pdf','TML.pdf','ESCOTA-guide.pdf','ASF-guide.pdf'],'conflicts':{k:sorted(v) for k,v in conflicts.items()},'stationAudit':audit},ensure_ascii=False,separators=(',',':')))
print(asset['coverage']);print('sourceRows',collections.Counter(r['source'] for r in records),'conflicts',len(conflicts))

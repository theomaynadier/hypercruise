"""Published France class-1 facts. Exact aliases and matrix cells; no fuzzy runtime fare."""
from pathlib import Path
import json,csv,re,unicodedata,hashlib
P=Path(__file__).parent;A=P.parents[2]/'app/assets';d=json.load(open(P/'baseline-data.json'));audit=[]
def n(s):return re.sub('[^A-Z0-9]','',unicodedata.normalize('NFKD',s).encode('ascii','ignore').decode().upper().replace('SAINTE','STE').replace('SAINT','ST'))
def source(id,url,file):
 p=Path(file);v=dict(id=id,url=url,sha256=hashlib.sha256(p.read_bytes()).hexdigest(),validFrom='2026-02-01',validUntil='2027-01-01',vehicleClass=1,checkedAt='2026-10-23');d['sources']=[s for s in d['sources'] if s['id']!=id]+[v]
source('ESCOTA-guide-C1','https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Escota/Escota-Guide-tarifaire-2026.pdf',P.parent/'ESCOTA-guide.pdf')
# Use the actually discovered document URLs as provenance, not a guessed filename.
research=json.load(open(P/'source-research.json'))
vinci=next(s for s in research if s['id']=='Arcour-Cofiroute-ASF-ESCOTA-Arcos')
for link in vinci.get('links',[]):
 if 'escota' in link['url'].lower() and '.pdf' in link['url'].lower():next(s for s in d['sources'] if s['id']=='ESCOTA-guide-C1')['url']=link['url'];break
rows=json.load(open(P/'extra-matrix-rows.json'))
for r in rows:
 if r['a']==r['b']:continue
 key='~'.join(sorted([r['a'],r['b']]));d['pricesCents'][key]=r['cents'];d['pairSources'][key]=r['source']
# Closed-ticket Escota cells take precedence over table routes that use another
# motorway: e.g. Pont de l'Etoile–Puget Ville via A52 differs from coastal A50.
for r in csv.DictReader(open(P.parent/'Tarifs_ESCOTA.txt',encoding='utf-8-sig'),delimiter=';'):
 a=r['nom_entree'].strip();b=r['nom_sortie'].strip()
 a='AIX A51' if a=='AIX' else a;b='AIX A51' if b=='AIX' else b
 for x in ['a','b']:
  if n(locals()[x])=='NICEEST':locals()[x]='NICE EST'
 key='~'.join(sorted(['ESC|'+a,'ESC|'+b]));d['pricesCents'][key]=round(float(r['classe1'].replace(',','.'))*100);d['pairSources'][key]='Tarifs_ESCOTA.txt'
# Independent re-import of the complete 2026 AREA internal table. Codes 3083
# and 3084 distinguish Moirans north from the south-facing A49 connection.
area_rows=[]
for line in (P/'raw/AREA-internes.txt').read_text().splitlines():
 m=re.match(r'^\s*(\d+)\s+(.+?)\s+(\d+)\s+(.+?)\s+\d+,\d+\s+(\d+,\d+)\s*€',line)
 if not m:continue
 ca,a,cb,b,v=m.groups();key='~'.join(sorted(['FR|'+n(a),'FR|'+n(b)]));cents=round(float(v.replace(',','.'))*100)
 area_rows.append(dict(entryCode=ca,entry=a,exitCode=cb,exit=b,cents=cents,key=key))
 if key in d['pricesCents']:assert d['pricesCents'][key]==cents,(key,cents,d['pricesCents'][key])
 d['pricesCents'][key]=cents;d['pairSources'][key]='AREA-internal-2026'
assert len(area_rows)==815
(P/'area-internal-rows.json').write_text(json.dumps(area_rows,ensure_ascii=False,indent=2))
source('AREA-internal-2026','https://voyage.aprr.fr/sites/default/files/2026-01/TARIFS_INTERNES_AREA.pdf',P/'raw/AREA-internes.pdf')
keys={x for p in d['pricesCents'] for x in p.split('~')};idx={}
for key in keys:idx.setdefault(n(key.split('|',1)[1]),set()).add(key)
def find(name,prefix=None):
 options=idx.get(n(name),set());same={k for k in options if prefix and k.startswith(prefix+'|')}
 if same:return sorted(same)[0] if len(same)==1 else None
 return next(iter(options)) if len(options)==1 else None
def patch(s,**kw):
 old=s['key'];s.update(kw);s['matchSource']='published-fare-and-physical-gate-0861';audit.append(dict(label=s['label'],old=old,key=s['key'],kind=s['kind']))
def opened(s,key,cents,src,**kw):patch(s,key=key,kind='open',cents=cents,source=src,**kw)
def closed(s,key):patch(s,key=key,kind='closed')
# Whole-road barriers and ramp payments are separate physical fares.
for s in d['stations']:
 label=n(s['label']);road=s.get('road') or s['key'].split('|')[0];bar=s.get('barrier')
 if road=='A63':
  for name,cents in [('BENESSE',430),('LANEGRESSE',280),('BIRIATOU',200),('CAPBRETON',200),('ONDRES',100),('BAYONNESUD',80),('STJEANDELUZSUD',70)]:
   if label.startswith(name):opened(s,'A63|OPEN|'+name,cents,'Tarifs_ASF.txt');break
 if road in ['A8','A50','A51','A52','A57','A500','A520']:
  rules={'LABARQUEBPV':'ORIGINE A8','CAPITOUBPV':'MANDELIEU','MEYRARGUESBPV':'AIX A51','PUGETVILLEBPV':'ORIGINE A57 TOULON','PONTDELETOILEBPV':'AUBAGNE EST'}
  mapped=next((v for k,v in rules.items() if label.startswith(k)),None)
  if mapped:closed(s,'ESC|'+mapped)
  elif 'BPV' in label and ('ANTIBES' in label or 'STISIDORE' in label):opened(s,'ESC|OPEN|'+('ANTIBES' if 'ANTIBES' in label else 'STISIDORE'),350 if 'ANTIBES' in label else 150,'ESCOTA-guide-C1')
  elif bar and road=='A50' and label.startswith(('LACIOTAT','BANDOL')):opened(s,'ESC|OPEN|'+('LACIOTAT' if label.startswith('LACIOTAT') else 'BANDOL'),260,'ESCOTA-guide-C1')
  elif road=='A500':opened(s,'ESC|OPEN|A500',120,'ESCOTA-guide-C1',dedupeMeters=5000)
  else:
   aliases={'LECANETDEMEYREUIL':'LE CANNET DE MEYREUIL','STPAULLEZDURANCE':'ST PAUL LEZ DURANCES','LECANNETDESMAURES':'CANNET DES MAURES','CAGNESOUESTSUD':'CAGNES OUEST','CAGNESOUESTNORD':'CAGNES OUEST','STISIDOREECHOUEST':'NICE ST ISIDORE','STISIDOREECHEST':'NICE ST ISIDORE','ANTIBESOUEST':'ANTIBES','ANTIBESEST':'ANTIBES','ANTIBESESTENTREE22':'ANTIBES','SOPHIA':'ANTIBES','FREJUSEST':'FREJUS OUEST'}
   clean=re.sub(r'(ENTREE|SORTIE|ECHANGEUR|ECH|NORD|SUD|EST|OUEST|11|12|22)$','',label);key=find(aliases.get(label,aliases.get(clean,clean)),'ESC')
   if not key and s['key'].startswith(('A8|','A50|','A51|','A52|','A57|')):key=find(s['key'].split('|')[-1],'ESC')
   if key:closed(s,key)
 if road=='A4':
  if bar:
   name=next((v for k,v in [('MONTREUIL','PARIS / NOISY-LE-GRAND (péage de Coutevroult)'),('COUTEVROULT','PARIS / NOISY-LE-GRAND (péage de Coutevroult)'),('BEAUMONT','METZ (A31)'),('STAVOLD','SAINT-AVOLD'),('LOUPERSHOUSE','FREYMING-MERLEBACH (A320)'),('SCHWINDRATZHEIM','STRASBOURG')] if label.startswith(k)),None)
   if name:
    key=find(name);patch(s,key=key or s['key'],kind='matrix',matrixNetwork='SANEF_A4',defaultCents=240 if label.startswith('COUTEVROULT') else 480 if label.startswith('STAVOLD') else None)
  elif s['kind']!='unsupported':s['matrixNetwork']='SANEF_A4'
  elif 'MONTREUIL' in label:
   key=find('MONTREUIL-AUX-LIONS');patch(s,key=key,kind='matrix',matrixNetwork='SANEF_A4') if key else None
 if road in ['A13','A29','A131','A154','A813']:
  north=road=='A29' and s['lat']>49.50
  pref='SAPN';aliases={'STROMAINDECOLBOSC':'ST-ROMAIN-DE-COLBOSC','EPRETOT':'LE HAVRE / A131','COTTEVRARD':'ST-SAËNS','QUETTEVILLE':"PONT L'EVÊQUE, DEAUVILLE (A132)",'BUCHELAY':'POISSY / ORGEVAL','HEUDEBOUVILLE':'CRIQUEBEUF' if bar else 'HEUDEBOUVILLE','BEUZEVILLE':'TANCARVILLE (A131) A13' if bar else 'BEUZEVILLE','DOZULE':'CAEN' if bar else 'DOZULÉ','BOURNEVILLE':'TANCARVILLE (A131) A13' if bar else 'BOURNEVILLE','INCARVILLE':'INCARVILLE'}
  clean=re.sub(r'(ECHANG EUR|ECHANGEUR|ANNEXE|FERME|OUVERT|ENTREE|SORTIE|BPV|PRINCIPALE|SENS[12]|NORD|SUD)','',label)
  name=next((v for k,v in aliases.items() if label.startswith(k)),None) or clean
  key=find(name,pref)
  if key:patch(s,key=key,kind='matrix',matrixNetwork='SAPN29N' if north else 'SAPN13',defaultCents=300 if label.startswith('BUCHELAY') else 450 if bar and label.startswith('HEUDEBOUVILLE') else 630 if bar and label.startswith('BEUZEVILLE') else 420 if bar and label.startswith('DOZULE') else None)
 if s['kind']=='unsupported':
  aliases={'LUIGNY':'BROU','GONDREVILLELAFRANCHE':'GONDREVILLE LA FRANCHE NORD','LEBOULOU':'PERPIGNAN-S','STPIERREDEBELLEVILLE':'ST PIERRE BELLEVILLE','STJULIENMONTDENIS':'ST JULIEN MONT DENIS','STMICHELECHANGEUR':'ST MICHEL MAURIENNE ECH','STMICHELBARRIERE':'ST MICHEL MAURIENNE BAR','STMICHELAMONT':'ST MICHEL MAURIENNE BAR','ST MARTINDEBELLEVUEA410':'CRUSEILLES A410','ST MARTINDEBELLEVUE':'CRUSEILLES A410','SAN TERRE':'A29','PLATEAU':'PLATEAU','MONTREUIL':'MONTREUIL-AUX-LIONS','CHAMBRAYOUEST':'CHAMBRAY','CHAMBRAYEST':'CHAMBRAY','MOIRANSSUD':'MOIRANS'}
  clean=re.sub(r'(ENTREE|SORTIE|SENS[12]|BPV|EST|OUEST|ECHANGEUR)$','',label)
  name=next((v for k,v in aliases.items() if label.startswith(n(k))),clean);key=find(name,road)
  if key:closed(s,key)
for key,cents in [('FR|ST MICHEL MAURIENNE ECH',110),('FR|ST MICHEL MAURIENNE BAR',350)]:
 pair='~'.join(sorted(['SFTRF|ST JULIEN',key]));d['pricesCents'][pair]=cents;d['pairSources'][pair]='JO-independent-2026.pdf'
# Open structured schedules and independent facilities.
for s in d['stations']:
 label=n(s['label']);road=s.get('road')
 if road=='A14':
  if 'MONTESSON' in label:opened(s,'A14|MONTESSON',1080,'SAPN.pdf',schedule='A14')
  if 'CHAMBOURCY' in label:opened(s,'A14|CHAMBOURCY',260,'SAPN.pdf')
 if road=='A86':
  name='VELIZY' if 'PONTCOLBERT' in label else 'VAUCRESSON' if 'VAUCRESSON' in label else 'RUEIL'
  patch(s,key='A86|'+name,kind='duplex',duplexNode=name,source='Tarifs_A86.txt',detectWithoutNode=True)
 if label.startswith('PUYMORENS'):opened(s,'TUNNEL|PUYMORENS',780,'PUYMORENS-JO-2026',scopeKm=8)
 if label=='LUSSE':opened(s,'TUNNEL|MAURICE-LEMAIRE',680,'APRR-TML',scopeKm=10)
# Remaining explicit names and open payments from operator/JORF tables.
for st in d['stations']:
 name=n(st['label'])
 if name.startswith('ST MARTIN'.replace(' ','')) and st.get('road')=='A410':closed(st,'FR|ALLONZIER')
 if name.startswith('LEBOULOU'):patch(st,key='A9|LE BOULOU (F)',kind='choice',alternateKeys=['A9|LE BOULOU (F)','A9|LE BOULOU (O)'],openCents=110)
 if name.startswith('CAGNY'):patch(st,key='SAPN|CAGNY (A813)',kind='matrix',matrixNetwork='SAPN13',defaultCents=90)
 if name.startswith(('BEAUTOT','YVETOT')):patch(st,key='SAPN|'+('BEAUTOT / A151' if name.startswith('BEAUTOT') else 'YVETOT / A150'),kind='matrix',matrixNetwork='SAPN29N')
 if name.startswith('AUMALE'):closed(st,'FR|AUMALE')
 if name.startswith('HAUDRICOURT'):
  k=find('NEUFCHÂTEL-EN-BRAY (A28)');closed(st,k) if k else None
 if name.startswith('VALLEEDELAHEM'):opened(st,'SANEF|VALLEE-HEM',130,'SANEF.pdf')
 if name.startswith('SANTERRE'):closed(st,'FR|GARETGV')
 if name.startswith('STJULIENMONTDENIS'):closed(st,'SFTRF|ST JULIEN')
 if name.startswith('NECY'):opened(st,'A88|NECY',180,'JO-independent-2026.pdf')
# Correct northern A41 through gate: Allonzier closes the AREA ticket;
# the subsequent Cruseilles A41 North open gate is separately detected.
# Add current OSM physical crossings absent from Ministry's 2025 station file.
def add(key,label,lat,lon,kind='open',cents=None,src=None,**kw):
 d['stations'].append(dict(key=key,label=label,lat=lat,lon=lon,kind=kind,cents=cents,source=src,barrier=True,positionSource='BRouter/OSM route snapshot 2026-10-23',**kw))
add('TUNNEL|MONTBLANC','Tunnel du Mont-Blanc · France',45.901044,6.860705,cents=5550,src='MontBlanc-2026',scopeKm=15)
add('TUNNEL|FREJUS','Tunnel du Fréjus · France',45.194394,6.674062,cents=5550,src='Frejus-2026',scopeKm=15)
add('TUNNEL|PRADOCARE','Prado-Carénage',43.282431,5.393765,cents=330,src='Prado-2026',scopeKm=5,dedupeMeters=500)
add('TUNNEL|PRADOCARE','Prado-Carénage',43.281447,5.395009,cents=330,src='Prado-2026',scopeKm=5,dedupeMeters=500)
add('BPNL|LYON-NORD','Périphérique Nord Lyon',45.787877,4.862045,cents=260,src='BPNL-2026',scopeKm=10)
add('BRIDGE|RE','Pont de Ré · entrée sur l’île',46.175857,-1.218920,cents=800,src='Pont-Re-2026',schedule='PONT_RE',heading=270,scopeKm=8)
add('A88|SEES','Sées · A88',48.636034,0.184405,cents=410,src='JO-independent-2026.pdf',scopeKm=15)
add('A355|ITTENHEIM','Ittenheim · A355',48.599769,7.620649,cents=240,src='Tarifs_Arcos.txt',schedule='A355',scopeKm=30)
add('A79|DEUX-CHAISES','Deux-Chaises',46.370275,3.027908,'closedExit',src='ALIAE.pdf',defaultCents=20)
for key,label,lat,lon,west,east,transit in [
 ('LE-MONTET','Le Montet',46.389153,3.033223,40,110,120),('LE-MONTET','Le Montet',46.417318,3.107274,40,110,120),
 ('MONTBEUGNY','Montbeugny',46.504332,3.426192,110,100,190),('MONTBEUGNY','Montbeugny',46.516329,3.469011,110,100,190),
 ('MOLINET','Molinet',46.456247,3.904243,120,40,130),('MOLINET','Molinet',46.463195,3.977336,120,40,130)]:
 side='west' if not any(s.get('zone')==key for s in d['stations']) else 'east';add('A79|'+key+'|'+side,label+' · '+side,lat,lon,'zone',src='JO-independent-2026.pdf',zone=key,side=side,westCents=west,eastCents=east,transitCents=transit)
# Update physical lanes from the current nationwide OSM booth/gantry inventory.
# Existing Ministry fares are cloned only at an unambiguous nearby logical gate.
import math,copy
def dist(a,b):return math.hypot((a[0]-b[0])*111320,(a[1]-b[1])*111320*math.cos(a[0]*math.pi/180))
base=list(d['stations']);osm=json.load(open(P/'osm-gates.json'))['elements'];located=0;unresolved=[]
for node in osm:
 tags=node.get('tags',{});ref=re.sub('[^A-Z0-9]','',tags.get('highway:ref','').upper());name=n(tags.get('name',''));point=[node['lat'],node['lon']];near={}
 for st in base:
  delta=dist(point,[st['lat'],st['lon']])
  if delta>160:continue
  old=near.get(st['key'])
  if old is None or delta<old[0]:near[st['key']]=(delta,st)
 choices=sorted(near.values(),key=lambda x:x[0]);st=None
 def cleanlabel(value):
  value=n(value);value=re.sub(r'^(GAREDEPEAGE|PEAGEDE|PEAGED|PEAGE)','',value);value=re.sub(r'(BPV|PRINCIPALE|ENTREE|SORTIE|SENS1|SENS2|11|12|22)','',value);return value
 named=[x for x in base if ref and (x.get('road')==ref or x['key'].startswith(ref+'|')) and cleanlabel(x['label'])==cleanlabel(tags.get('name',''))]
 if named:
  if tags.get('highway')=='toll_gantry':named=[x for x in named if x.get('barrier')] or named
  identities={x['key'] for x in named}
  if len(identities)==1:st=copy.deepcopy(min(named,key=lambda x:dist(point,[x['lat'],x['lon']])))
 if st is None and choices and (len(choices)==1 or choices[1][0]-choices[0][0]>=25):st=copy.deepcopy(choices[0][1])
 alias_names={'PEAGECLUSESAMONT':('ATMB|CLUSESAMONT','open',250,'ATMB-2026'),'PEAGECLUSESAVAL':('ATMB|CLUSESAVAL','open',230,'ATMB-2026'),'PEAGECLUSESCENTRE':('ATMB|CLUSESAMONT','open',250,'ATMB-2026'),'PEAGEDESCIONZIER':('ATMB|SCIONZIER','open',230,'ATMB-2026'),'BONNEVILLEEST':('ATMB|BONNEVILLEEST','open',170,'ATMB-2026'),'PEAGEDUTUNNELMAURICELEMAIRE':('TUNNEL|MAURICE-LEMAIRE','open',680,'APRR-TML'),'SEES':('A88|SEES','open',410,'JO-independent-2026.pdf'),'SEESNORD':('A88|SEES','open',410,'JO-independent-2026.pdf')}
 if name in alias_names:
  key,kind,cents,src=alias_names[name];st=dict(key=key,kind=kind,cents=cents,source=src,label=tags.get('name'))
 if ref=='A8' and name=='ANTIBES':
  # Main BPV is 3.50; interchange ramps are 1.70. Existing unambiguous BPV
  # matches win; only unresolved ramps receive the published ramp price.
  if st is None:st=dict(key='ESC|OPEN|ANTIBES-RAMP',kind='open',cents=170,label='Antibes · bretelle',source='Tarifs_ESCOTA.txt')
 if tags.get('highway')=='toll_gantry' and name in ['BUCHELAY','ROSNYSURSEINE','HEUDEBOUVILLE','HEUDEBOVILLE']:
  west=name.startswith('HEUDE');st=dict(key='SAPN|CRIQUEBEUF' if west else 'SAPN|POISSY / ORGEVAL',kind='matrix',matrixNetwork='SAPN13',defaultCents=450 if west else 300,label=tags.get('name'),source='SAPN.pdf')
 if ref=='A86' and 48.865<node['lat']<48.88:st=dict(key='A86|RUEIL',kind='duplex',duplexNode='RUEIL',label='Rueil-Malmaison',source='Tarifs_A86.txt',detectWithoutNode=True)
 if st is None and ref:
  exact_aliases={'PEAGEDETOURSCENTRESTCHRISTOPHE':'TOURS CENTRE (SAINT CHRISTOPHE)','TOURSCENTRESORIGNY':'TOURS CENTRE (SORIGNY)','PEAGEDUROUMOIS':'ROUMOIS','PEAGEDETHENON':'THENON','ARRASEST':'ARRAS EST (A1)','CONNERRE':'CONNERRE','ILLIERSCOMBRAY':'ILLIERS COMBRAY','SARANGIDY':'GIDY','MONTLUCON':'MONTLUCON','VIEILLEVILLE':'VIEILLEVILLE','HAR DIVILLIERS'.replace(' ',''):'HARDIVILLERS','MONTREJEAU':'MONTREJEAU','COUDOUX':'COUDOUX','TOURSCENTRECANDE':'TOURS CENTRE (CANDE)','BELCODENE':'BELCODENE'}
  if name in exact_aliases:
   key=find(exact_aliases[name],ref)
   if key:st=dict(key=key,kind='closed',label=tags.get('name'))
 if name in ['CAPITOU','LECAPITOU']:st=dict(key='ESC|MANDELIEU',kind='closed',label='Capitou · A8')
 if ref=='A6' and name=='FLEURYENBIERE':
  key=find('FLEURY-EN-BIERE','A6');st=dict(key=key,kind='closed',label=tags.get('name')) if key else st
 if ref=='N159' and name in ['TUNNELMAURICELEMAIRE','STE MARIEAUXMINES'.replace(' ',''),'LUSSE']:st=dict(key='TUNNEL|MAURICE-LEMAIRE',kind='open',cents=680,label='Tunnel Maurice-Lemaire',source='APRR-TML')
 if 'TUNNELDECALUIRE' in ref:st=dict(key='BPNL|LYON-NORD',kind='open',cents=260,label='Périphérique Nord Lyon',source='BPNL-2026')
 if name.startswith('STMARTINBELLEVUE') and ref=='A41' and tags.get('operator')=='ADELAC':st=dict(key='FR|STMARTINBELLEVUEA41N',kind='closed',label=tags.get('name'))
 if ref=='A41N' and name.startswith(('CRUSEILLES','COPPONEX')):st=dict(key='ADELAC|OPEN|'+('COPPONEX' if name.startswith('COPPONEX') else 'CRUSEILLES'),kind='open',cents=290 if name.startswith('COPPONEX') else 800,source='ADELAC.pdf',label=tags.get('name'))
 if ref=='A410' and name.startswith('CRUSEILLES'):st=dict(key='A410|OPEN|CRUSEILLESA410',kind='open',cents=320,source='APRR-open.pdf',label=tags.get('name'))
 if name.startswith('QUINCIEUX') and ref in ['A466','A46']:st=dict(key='A466|OPEN|QUINCIEUX',kind='open',cents=360,source='APRR-open.pdf',label=tags.get('name'))
 if st is None:
  if ref:unresolved.append(dict(id=node['id'],ref=ref,name=tags.get('name'),point=point))
  continue
 if st['kind']=='unsupported':continue
 st.update(lat=node['lat'],lon=node['lon'],osmNode=node['id'],positionSource='OpenStreetMap node '+str(node['id'])+' · 2026-10-23',detectWithoutNode=st.get('kind')=='duplex')
 # Skip an existing detector at the same position and logical tariff.
 if not any(x['key']==st['key'] and dist(point,[x['lat'],x['lon']])<2 for x in d['stations']):d['stations'].append(st);located+=1
(P/'geometry-audit.json').write_text(json.dumps(dict(osmNodeCount=len(osm),addedLanePoints=located,unresolvedReferenceNodes=unresolved),ensure_ascii=False,indent=2))
# Provenance for independent facilities; URLs point to current operator documents.
for id,url,file in [('APRR-TML','https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_TML.pdf',P.parent/'TML.pdf'),('MontBlanc-2026','https://www.tunnelmb.net/fr-FR/classification-vehicules-et-tarifs',P/'raw/MontBlanc.html'),('Frejus-2026','https://www.sftrf.fr/tarifs-tunnel/',P/'raw/Frejus.html'),('Prado-2026','https://www.tunnelsprado.com/tarifs',P/'raw/Prado.html'),('BPNL-2026','https://www.peripheriquenord.com/produits/tarif-au-passage/',P/'raw/BPNL.html'),('Pont-Re-2026','https://www.pont-iledere.fr/tarifs-et-abonnements/particuliers/tarifs-pont-ile-de-re/',P/'raw/Pont-Re.html')]:
 if file.exists():source(id,url,file)
fact=dict(source='https://www.legifrance.gouv.fr/loda/id/JORFTEXT000053417660',annex='Tunnel du Puymorens, classe 1, 1 février 2026',cents=780)
(P/'puymorens-verified-fact.json').write_text(json.dumps(fact,ensure_ascii=False,indent=2))
d['sources'].append(dict(id='PUYMORENS-JO-2026',url=fact['source'],sha256=hashlib.sha256(json.dumps(fact,sort_keys=True).encode()).hexdigest(),hashScope='normalized-verified-fact',validFrom='2026-02-01',validUntil='2027-02-01',vehicleClass=1,checkedAt='2026-10-23'))
# The bridge is paid only towards the island; its return lanes are explicitly free.
for st in list(d['stations']):
 if st['key']=='BRIDGE|RE':
  back={**st,'key':'BRIDGE|RE-RETURN','label':'Pont de Ré · retour gratuit','heading':90,'cents':0};back.pop('schedule',None);d['stations'].append(back)
d['timeSchedules']={}
for file,name in [('Tarifs_A86.txt','A86'),('Tarifs_Arcos.txt','A355')]:
 with open(P.parent/file,encoding='cp1252') as f:rs=list(csv.DictReader(f,delimiter=';'))
 d['timeSchedules'][name]=[r for r in rs if name=='A86' or r.get('classe')=='1']
d['version']='2026-10-23-france-national-0861';d['checkedAt']='2026-10-23'
d['coverage'].update(verifiedPairCount=len(d['pricesCents']),supportedPlazas=sum(s['kind']!='unsupported' for s in d['stations']),plazaCount=len(d['stations']),exhaustive=False,limitations=['Classe 1 ; abonnements exclus','Tarifs horaires évalués au passage estimé','Gares sans correspondance vérifiée : coût à confirmer ; jamais zéro supposé'])
(A/'toll-data.js').write_text('(function(r){r.HCTollData='+json.dumps(d,ensure_ascii=False,separators=(',',':'))+';if(typeof module!=="undefined")module.exports=r.HCTollData;})(typeof window!=="undefined"?window:globalThis);\n')
(P/'data-audit.json').write_text(json.dumps(dict(changes=audit,coverage=d['coverage'],remaining=[s for s in d['stations'] if s['kind']=='unsupported']),ensure_ascii=False,indent=2));print(d['coverage']);print('unknown',[(s['label'],s.get('road')) for s in d['stations'] if s['kind']=='unsupported'])

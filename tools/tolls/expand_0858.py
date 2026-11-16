"""Extend published tariff facts and explicit plaza aliases. No fuzzy matches at runtime."""
from pathlib import Path
import json,re,unicodedata,collections,hashlib
P=Path(__file__).parent;A=P.parents[1]/'app/assets'
d=json.loads((P/'baseline-0857.json').read_text());rows=json.loads((P/'france-tariffs-normalized.json').read_text())['rows'];audit=[]
def norm(s):
 s=unicodedata.normalize('NFKD',s).encode('ascii','ignore').decode().upper().replace('Œ','OE').replace('SAINTE','STE').replace('SAINT','ST')
 return re.sub('[^A-Z0-9]','',s)
def money(v):return round(float(v.replace(',','.').replace('€','').strip())*100)
# Published full matrices, including ALIAE/APRR through-tickets and ADELAC/AREA.
for filename in ['ALIAE.txt','../road-data/ADELAC.txt']:
 for line in (P/filename).read_text().splitlines():
  parts=re.split(r'\s{2,}',line.strip())
  if filename.startswith('../'):
   if len(parts)>=11 and parts[0].isdigit() and parts[2].isdigit() and re.fullmatch(r'\d+,\d+',parts[4]):
    rows.append(dict(source='ADELAC.pdf',a=parts[1],b=parts[3],cents=money(parts[5]),roadA=None,roadB=None))
  elif len(parts)==8 and re.fullmatch(r'\d+,\d+',parts[2]) and all('€' in p for p in parts[3:]):
   rows.append(dict(source='ALIAE.pdf',a=parts[0],b=parts[1],cents=money(parts[3]),roadA=None,roadB=None))
# Exact normalized keys already used in the tested application.
keys=set(k for pair in d['pricesCents'] for k in pair.split('~'));keyNames={norm(k.split('|',1)[1]) for k in keys}
for r in rows:
 for side in ['a','b']:
  if norm(r[side]) not in keyNames:keys.add((r.get('road'+side.upper()) or 'FR')+'|'+r[side].strip());keyNames.add(norm(r[side]))
index=collections.defaultdict(set)
for k in keys:index[norm(k.split('|',1)[1])].add(k)
def canonical(name,road=None):
 choices=index.get(norm(name),set());same={k for k in choices if k.startswith(str(road)+'|')}
 if same:return sorted(same)[0] if len(same)==1 else None
 return sorted(choices)[0] if len(choices)==1 else None
# Add only cells with unambiguous endpoints and an identified source.
added=0; cells=collections.defaultdict(list)
for r in rows:
 a=canonical(r['a'],r.get('roadA'));b=canonical(r['b'],r.get('roadB'))
 if not a or not b or a==b:continue
 k='~'.join(sorted([a,b]));cells[k].append((r['cents'],r['source']))
for k, values in cells.items():
 if len({v for v,src in values})!=1:continue
 v,src=values[0]
 if k not in d['pricesCents']:d['pricesCents'][k]=v;d.setdefault('pairSources',{})[k]=src;added+=1
# Explicit operator-name correspondences. Directional entry/exit names remain separate where priced separately.
aliases={
 'VALENCE NORD':'VALENCE-N','VALENCE SUD':'VALENCE-S','MONTELIMAR NORD':'MONTELIMAR-N','MONTELIMAR SUD':'MONTELIMAR-S','ORANGE NORD':'ORANGE-N','ORANGE CENTRE':'ORANGE','ORANGE SUD':'ORANGE-S','AVIGNON NORD':'AVIGNON-N','AVIGNON SUD':'AVIGNON-S','NIMES EST':'NIMES-E','NIMES OUEST':'NIMES-O','GALLARGUES':'GALLARGUES (F)',
 'LESTELLE ST MARTORY':'LESTELLE ST MARTORY','LES MARTRES D ARTIERE':'LES MARTRES ARTIERE','ST GERMAIN LAVAL':'ST GERMAIN L.','ST ROMAIN DE POPEY':'ST ROMAIN POPEY','MONTPELLIER ST JEAN DE VEDAS':'MONTPELLIER ST-JEAN','LA BACHELLERIE':'LA BACHELLERIE SUD','TARARE EST FERME':'TARARE EST F','TARARE EST OUVERT E':'TARARE EST ENTREE O','TARARE EST OUVERT S':'TARARE EST SORTIE O',
 'THIVARS NORD':'CHARTRES-THIVARS','THIVARS SUD':'CHARTRES-THIVARS','SEICHES SUR LE LOIR':'SEICHES','LE MANS NORD':'LE MANS ZI NORD','LE MANS OUEST':'LE MANS CENTRE UNIVERSITE','ST CHRISTOPHE':'TOURS CENTRE (SAINT CHRISTOPHE)','LA GRAVELLE':'VITRE (LA GRAVELLE)','VAIGES':'EVRON','JOUE EN CHARNIE':'SILLE LE GUILLAUME / SABLE','MONTABON':'CHATEAU DU LOIR (MONTABON)','MARESCHE':'BEAUMONT SUR SARTHE','ROUESSE FONTAINE':'SILLE LE GUILLAUME / MAMERS','AUVOURS':'AUVOURS (LE MANS ZI SUD)','NEUILLE PONT PIERRE':'NEUILLE-PONT-PIERRE','NIORT SUD':'NIORT-S','AMBOISE CHATEAU RENAULT':'CHATEAU-RENAULT','LA THIBAUDIERE':'CHAMBRAY','SORIGNY':'TOURS CENTRE (SORIGNY)','VILLEFRANCHE SUR CHER':'ROMORANTIN','BEAUFORT':'BEAUFORT EN VALLEE','LONGUE':'LONGUE-JUMELLES','VIVY':'SAUMUR (VIVY)',
 'AUBIGNOSC OUEST':'AUBIGNOSC','AUBIGNOSC EST':'AUBIGNOSC','PERTUIS NORD':'PERTUIS','PERTUIS SUD':'PERTUIS','ST PAUL LEZ DURANCE':'ST PAUL LEZ DURANCES','LE CANET DE MEYREUIL':'LE CANNET DE MEYREUIL','LES ADRETS SUD':'LES ADRETS','LES ADRETS NORD':'LES ADRETS','ANTIBES OUEST':'ANTIBES','ANTIBES EST':'ANTIBES','SOPHIA':'ANTIBES','CAGNES OUEST SUD':'CAGNES OUEST','CAGNES OUEST NORD':'CAGNES OUEST','ST ISIDORE ECH OUEST':'NICE ST ISIDORE','ST ISIDORE ECH EST':'NICE ST ISIDORE','LA TURBIE ECHANGEUR':'LA TURBIE','LE CANNET DES MAURES':'CANNET DES MAURES',
 'L ISLE D ABEAU CENTRE':'ISLE D\'ABEAU CENTRE','VOIRON CHAMPFEUILLET':'VOIRON','PONTCHARRAT':'PONTCHARRA','CHAMBRY NORD':'CHAMBERY NORD',
 'GARE DE PEAGE LE CALOY':'MONT DE MARSAN','GARE DE PEAGE AIRE SUR L ADOUR NORD':'AIRE SUR ADOUR CENTRE','SEES ARGENTAN':'SEES','BEAUPREAU':'BEAUPREAU-SAINT GERMAIN',
 'ST QUENTIN LA VALLEE':'SAINT-QUENTIN NORD','GAUCHY':'SAINT-QUENTIN SUD','COURBES':'LA FÈRE','LAON CHAMBRY':'LAON','VALLEE DE L AISNE':'GUIGNICOURT','CHARMONT S BARBUISE':'CHARMONT-SOUS-BARBUISE','LA NEUVILLETTE':'REIMS NORD (péage d\'Ormes)','VALLEE DE LA HEM':'NORDAUSQUES','AUDOMAROIS A':'SAINT-OMER','AUDOMAROIS B':'SAINT-OMER','THEROUANNE':'AIRE-SUR-LA-LYS','LE BETHUNOIS':'BÉTHUNE','LE LIEVINOIS':'LIÉVIN','THELUS':'ARRAS NORD (A26)',
 'PORTES DU VIGNOBLE':'EPERNAY','LA VEUVE':'CHÂLONS-EN-CHAMPAGNE / LA VEUVE','MOURMELON':'SAINT-ÉTIENNE-AU-TEMPLE','STE MARIE':'SAINTE-MARIE-AUX-CHÊNES','BOULAY PSB':'BOULAY','ST AVOLD A':'SAINT-AVOLD','ST AVOLD B':'SAINT-AVOLD','PUTTELANGE':'PUTTELANGE','HOCHFELDEN OUEST':'HOCHFELDEN','LOUPERSHOUSE':'FAREBERSVILLER','SCHWINDRATZHEIM':'STRASBOURG','CHEVRIERES':'PONT-SAINTE-MAXENCE','ARSY':'COMPIÈGNE OUEST','L ARRAGEOIS':'ARRAS EST (A1)','VALLEE DE LA SOMME':'PÉRONNE / VALLEE DE LA SOMME','MAUREPAS':'ALBERT','SENLIS BON SECOURS':'SENLIS','SENLIS BON SECOURS':'SENLIS','SENLIS BON SECOURS':'SENLIS','ST WITZ':'PARIS / ROISSY (péage de Chamant)','FONTaine NOTRE DAME':'CAMBRAI','COTE PICARDE':'LA CÔTE PICARDE','ISQUES':'BOULOGNE SUD',
 'DORDIVES OUEST':'DORDIVES','DORDIVES EST':'DORDIVES'
}
aliases.update({'CONDRIEU E':'CONDRIEU ENTREE','CONDRIEU S':'CONDRIEU SORTIE','SALON NORD (entree)':'SALON NORD','SALON NORD (sortie)':'SALON NORD','BANDOL ECHANGEUR':'BANDOL','LA CIOTAT ECH.':'LA CIOTAT','ANCENIS NORD':'ANCENIS','ANCENIS SUD':'ANCENIS','VIEILLEVILLE NORD':'VIEILLEVILLE','VIEILLEVILLE SUD':'VIEILLEVILLE','DOURDAN NORD':'DOURDAN','DOURDAN SUD':'DOURDAN','LE CALOY':'MONT DE MARSAN','AIRE SUR L ADOUR NORD':'AIRE SUR ADOUR CENTRE','BIARRITZ E':'BIARRITZ ECHANGEUR','BIARRITZ S':'BIARRITZ ECHANGEUR','LA NEGRESSE':'BIARRITZ BARRIERE','FLIXECOURT':'VALLÉE DE LA NIÈVRE','SENLIS CHAMANT':'PARIS / ROISSY (péage de Chamant)','ST GERMAIN':'BEAUPREAU-SAINT GERMAIN','NOEUX LES MINES':'NŒUX-LES-MINES','BEAUTOT':'BEAUTOT / A151'})
aliases={norm(k):v for k,v in aliases.items()}
# Published parenthetical barrier names are exact aliases (Courcy, Chamant, etc.).
for r in rows:
 if r['source']=='SANEF.pdf':
  for side in ['a','b']:
   for m in re.finditer(r"[pP]éage d(?:e |')([^)]*)",r[side]):aliases[norm(m[1])]=r[side]

def clean(label):
 x=re.sub(r'^(Gare de p[eé]age |P[eé]age |BPV )','',label,flags=re.I)
 x=re.sub(r'\s+(?:vers|depuis)\s+.*$','',x,flags=re.I)
 x=re.sub(r'\s+(?:Entree|Entrée|Sortie|Bpv|Sens|\(entree\)|\(sortie\)|Ech\.)\b.*$','',x,flags=re.I)
 x=re.sub(r'\s+[12](?:/[12])?$','',x)
 return x.strip()
for s in d['stations']:
 if s['kind']!='unsupported':continue
 name=clean(s['label']);n=norm(name);name=aliases.get(n,name);key=canonical(name,s.get('road'))
 if not key and re.search(r' [ES]$',name):key=canonical(name[:-2],s.get('road'))
 if key and any(key in k.split('~') for k in d['pricesCents']):
  s.update(key=key,kind='closed',matchSource='published-label-alias-0858');audit.append(dict(label=s['label'],key=key))
# Open gates are explicit fixed passage tariffs, not arbitrary pairings of closed tickets.
openFacts=[('A71','GERZAT VILLE',140,18),('A6','VILLEFRANCHE VILLE',280,30),('A432','LA BOISSE',240,24),('A77','DORDIVES',600,62),('A77','LE TOURNEAU',380,40),('A77','MYENNES',420,33),('A466','QUINCIEUX',360,40),('A46','GENAY',170,17),('A46','MIONNAY',100,9),('TML','LUSSE',680,11),('A36','FONTAINE LARIVIERE',310,33),('A406','CROTTET',80,7),('A719','VICHY',120,13),('A410','CRUSEILLES A410',320,25),('A41','CRUSEILLES A41 NORD',800,19),('A41','COPPONEX',290,11),('A43','CHIGNIN BRETELLE',100,7),('A51','LE CROZET',450,31),('A432','ST EXUPERY',230,19),('A43','CHESNES',230,19)]
openAliases={'CRUSEILLES A41':'CRUSEILLES A41 NORD','FONTAINE LARIVIERE':'FONTAINE LARIVIERE','FONTAINE LARIVIERE':'FONTAINE LARIVIERE'}
for s in d['stations']:
 n=norm(clean(s['label']))
 for road,name,cents,scope in openFacts:
  # Road+name proven by operator table; only corresponding physical station.
  if s.get('road')==road and n in {norm(name),norm(name.replace(' BRETELLE',''))}:
   s.update(key=road+'|OPEN|'+norm(name),kind='open',cents=cents,scopeKm=scope,source='APRR-open.pdf',tariffLabel=name);break
# Fixed official ATMB gates. Cluses centre upstream/downstream are distinct physical lanes.
for s in d['stations']:
 label=s['label'];n=norm(label)
 if s.get('road')=='A40':
  v=None
  if n.startswith('NANGY'):v=220
  elif n.startswith('SCIONZIER'):v=230
  elif n.startswith('BONNEVILLEOUEST'):v=130
  elif n.startswith('BONNEVILLEEST'):v=170
  elif n.startswith('CLUSESAVAL'):v=230
  elif n.startswith('CLUSESAMONT'):v=250
  elif n.startswith('CLUSESESTBPV'):v=480
  if v is not None:s.update(key='ATMB|'+re.sub(r'S[12]$','',n),kind='open',cents=v,scopeKm=35,source='ATMB-2026',tariffLabel=label)
# Official open A88 Ronai barrier. Ramp fares remain separate/unknown until direction is proven.
for s in d['stations']:
 if s.get('road')=='A88' and norm(s['label']).startswith('RONAIBPV'):s.update(key='A88|RONAI',kind='open',cents=460,scopeKm=30,source='JO-independent-2026.pdf')
# Add source integrity/provenance for newly consumed tables.
for filename,url in [('APRR-open.pdf','https://voyage.aprr.fr/sites/default/files/2026-02/2026-%20Syst%C3%A8mes%20Ouverts%20APRR-AREA.pdf'),('ALIAE.pdf','https://www.aliae.com/files/live/sites/aliae/files/Documents/TARIFS_ALIAE-2026.pdf'),('../road-data/ADELAC.pdf','https://www.a41-adelac.com/sites/adelac/files/2026-02/TARIFS_2026.pdf')]:
 d['sources'].append(dict(id=Path(filename).name,url=url,sha256=hashlib.sha256((P/filename).read_bytes()).hexdigest(),validFrom='2026-02-01',validUntil='2027-02-01',vehicleClass=1,checkedAt='2026-10-23'))
d['sources'].append(dict(id='ATMB-2026',url='https://www.atmb.com/telepeage-tarifs/tarifs-peage-autoroute-blanche-a40-vehicules-legers/',validFrom='2026-02-01',validUntil='2027-02-01',vehicleClass=1,checkedAt='2026-10-23',sha256=hashlib.sha256((P/'../road-data/ATMB-2026.html').read_bytes()).hexdigest()))
d['version']='2026-10-23-fr-c1-expanded';d['checkedAt']='2026-10-23';d['coverage'].update(verifiedPairCount=len(d['pricesCents']),supportedPlazas=sum(s['kind']!='unsupported' for s in d['stations']),exhaustive=False)
(A/'toll-data.js').write_text('(function(r){r.HCTollData='+json.dumps(d,ensure_ascii=False,separators=(',',':'))+';if(typeof module!=="undefined")module.exports=r.HCTollData;})(typeof window!=="undefined"?window:globalThis);\n')
(P/'audit-0858.json').write_text(json.dumps(dict(addedPairs=added,aliases=audit,remaining=[dict(label=s['label'],road=s.get('road')) for s in d['stations'] if s['kind']=='unsupported']),ensure_ascii=False,indent=2))
print('pairs',len(d['pricesCents']),'supported',d['coverage']['supportedPlazas'],'aliases',len(audit),'remaining',len([s for s in d['stations'] if s['kind']=='unsupported']))

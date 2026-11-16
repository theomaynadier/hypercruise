"""Targeted, source-backed corrections on top of the delivered 0.8.61 dataset."""
from pathlib import Path
import json,hashlib,copy
P=Path(__file__).parent;A=P.parents[2]/'app/assets';d=json.load(open(P/'baseline-0861.json'));audit=[]
def patch(s,**kw):
 old={k:s.get(k) for k in ['key','kind','matrixNetwork','cents','lat','lon']};s.update(kw);audit.append(dict(label=s['label'],before=old,after=kw))
# ALBEA publishes the joint ticket to each SAPN exit, not a separate flat charge.
source='ALBEA-joint-2026';u='https://www.a150-albea.fr/wp-content/uploads/2026/01/tarifs-peage-2026-albea.pdf'
manifest=json.load(open(P/'research.json'));fact=next(x for x in manifest if x['id']=='ALBEA');assert fact['status']=='ok'
d['sources'].append(dict(id=source,url=u,sha256=fact['sha256'],validFrom='2026-02-01',validUntil='2027-02-01',vehicleClass=1,checkedAt='2026-10-23'))
for exit,cents in [('LE HAVRE / A131',990),('ST-ROMAIN-DE-COLBOSC',790),('BOLBEC',770),('FECAMP',610),('YVETOT / A150',420)]:
 key='~'.join(sorted(['A150|BOUVILLE','SAPN|'+exit]));d['pricesCents'][key]=cents;d['pairSources'][key]=source
for st in d['stations']:
 if st['key']=='A150|BOUVILLE':
  patch(st,kind='matrix',matrixNetwork='SAPN29N',source=source);st.pop('cents',None)
 # The two Ministry "Plateau A16" points conflict with both operator network
 # and current OSM. Never transplant the Normandy 0.50 fare to Boulogne.
 if st['key']=='A355|ITTENHEIM':patch(st,scheduleFacility='barrier')
 if st['key'] in ['A89|TARARE EST ENTREE O','A89|TARARE EST SORTIE O']:
  patch(st,key='A89|OPEN|TARARE-EST',kind='open',cents=180,source='Tarifs_ASF.txt')
quarantine=[s for s in d['stations'] if s['key']=='SAPN|PLATEAU' and s.get('road')=='A16'];assert len(quarantine)==2
d['stations']=[s for s in d['stations'] if s not in quarantine]
# Each unresolved named lane receives an explicit identity, using its operator
# and actual motorway. No national fuzzy nearest-name lookup is introduced.
osm={s['id']:s for s in json.load(open(P.parent/'national-0861/osm-gates.json'))['elements']}
remaining=json.load(open(P.parent/'national-0861/geometry-audit.json'))['unresolvedReferenceNodes'];resolved=[]
for row in remaining:
 node=osm[row['id']];name=node['tags'].get('name','');ref=row['ref'];st=None
 if name=='Saint-Romain' and ref=='A29':st=dict(key='SAPN|ST-ROMAIN-DE-COLBOSC',kind='matrix',matrixNetwork='SAPN29N',source='SAPN.pdf')
 if name=='Mont-de-Marsan' and ref=='A65':st=dict(key='A65|MONT DE MARSAN',kind='closed')
 if name=='Plateau' and ref=='A29':st=dict(key='SAPN|OPEN|PLATEAU',kind='open',cents=50,source='SAPN.pdf')
 if name.strip()=='Péage de Reims Ouest':st=dict(key='FR|REIMSOUESTPEAGEDETHILLOIS',kind='matrix',matrixNetwork='SANEF_A4',source='SANEF.pdf')
 if name.strip()=='Péage de Reims Nord':st=dict(key='FR|REIMSNORDPEAGEDORMES',kind='matrix',matrixNetwork='SANEF_A4',source='SANEF.pdf')
 if name=='Tarare Est-système-ouvert':st=dict(key='A89|OPEN|TARARE-EST',kind='open',cents=180,source='Tarifs_ASF.txt')
 if name=='Tarare-Est-système-fermé':st=dict(key='A89|TARARE EST F',kind='closed')
 if name=='Ollioules' and ref=='A50':st=dict(key='ESC|OPEN|OLLIOULES',kind='open',cents=90,source='Tarifs_ESCOTA.txt')
 if "Ittenheim" in name and ref=='A355':st=dict(key='A355|ITTENHEIM-LATERAL',kind='open',schedule='A355',scheduleFacility='lateral',cents=120,source='Tarifs_Arcos.txt',barrier=True)
 if st:
  st.update(label=name.strip(),lat=node['lat'],lon=node['lon'],road=ref,osmNode=node['id'],positionSource='OpenStreetMap node '+str(node['id'])+' · 2026-10-23',detectWithoutNode=False)
  d['stations'].append(st);resolved.append(dict(node=node['id'],key=st['key'],source=st.get('source','published entry/exit matrix')))
# Existing Reims-west lanes must agree with their newly located lanes.
for st in d['stations']:
 if st['key']=='FR|REIMSOUESTPEAGEDETHILLOIS':st.update(kind='matrix',matrixNetwork='SANEF_A4')
# A second pass includes gantries with no highway:ref: the first national
# audit only enumerated nodes carrying a motorway reference.
extra=[(7346104910,'FR|CHAMBERYNORD','AREA.pdf',None,None,False),
 (12736555742,'SAPN|DOZULÉ','SAPN.pdf','SAPN13',220,False),
 (12736555743,'SAPN|DOZULÉ','SAPN.pdf','SAPN13',220,False),
 (12736955010,'SAPN|TANCARVILLE (A131) A13','SAPN.pdf','SAPN13',340,True),
 (12736955011,'SAPN|TANCARVILLE (A131) A13','SAPN.pdf','SAPN13',340,True),
 (13682107013,'SAPN|LA RIVIÈRE-SAINT-SAUVEUR','SAPN.pdf','SAPN13',150,True),
 (13682107014,'SAPN|LA RIVIÈRE-SAINT-SAUVEUR','SAPN.pdf','SAPN13',150,True),
 (13682107015,'SAPN|LA RIVIÈRE-SAINT-SAUVEUR','SAPN.pdf','SAPN13',150,True)]
for id,key,src,network,default,barrier in extra:
 node=osm[id];st=dict(key=key,kind='matrix' if network else 'closed',label=node['tags']['name'],lat=node['lat'],lon=node['lon'],osmNode=id,source=src,barrier=barrier,positionSource='OpenStreetMap node '+str(id)+' · 2026-10-23')
 if network:st.update(matrixNetwork=network,defaultCents=default)
 d['stations'].append(st);resolved.append(dict(node=id,key=key,source=src))
# The A29 Quetteville main barrier leads to La Rivière-Saint-Sauveur;
# Pont-l'Evêque is the A13 interchange, not the bridge approach.
for st in d['stations']:
 if st['label'].startswith('Quetteville') or st.get('osmNode') in [13682107013,13682107014,13682107015]:
  st.update(key='SAPN|LA RIVIÈRE-SAINT-SAUVEUR',kind='matrix',matrixNetwork='SAPN13',defaultCents=150)
 if st['label'].startswith('Bourneville BPV'):st['defaultCents']=340
d['version']='2026-10-23-france-national-0862';d['checkedAt']='2026-10-23'
d['coverage'].update(verifiedPairCount=len(d['pricesCents']),plazaCount=len(d['stations']),supportedPlazas=sum(s['kind']!='unsupported'for s in d['stations']),exhaustive=False)
(A/'toll-data.js').write_text('(function(r){r.HCTollData='+json.dumps(d,ensure_ascii=False,separators=(',',':'))+';if(typeof module!=="undefined")module.exports=r.HCTollData;})(typeof window!=="undefined"?window:globalThis);\n')
(P/'data-audit.json').write_text(json.dumps(dict(changes=audit,resolvedLanes=resolved,quarantinedMinistryPoints=quarantine,remaining=[r for r in remaining if r['id'] not in {x['node']for x in resolved}],coverage=d['coverage']),indent=2,ensure_ascii=False));print(d['coverage']);print('resolved',len(resolved),'quarantined',len(quarantine))

#!/usr/bin/env python3
"""Personal corridor test, entirely on the local RD5 graph, no routing API."""
import json, re, subprocess, time
from pathlib import Path
ROOT=Path(__file__).resolve().parent
OUT=ROOT/'benchmark-valdurenque-results';OUT.mkdir(exist_ok=True)
CLASSES=ROOT/'benchmark-thermal-classes'
if not CLASSES.exists():CLASSES=ROOT/'build/classes'
PROFILES=ROOT/'misc/profiles2'
if not PROFILES.exists():PROFILES=ROOT/'profiles'
START='2.3091667,43.5697222';END='-0.3708,43.2944'
MARTORY='0.929444,43.142778';CAPVERN='0.3175,43.1022';MASSEUBE='0.5797222,43.4308333'

def run(name, points, avoid_motorways=True, profile='hypercruise-306-thermal'):
 query='lonlats='+ '|'.join(points)+'&profile='+profile+'&alternativeidx=0&format=geojson&profile:avoid_toll=1&profile:avoid_motorways='+str(int(avoid_motorways))
 target=OUT/(name+'0.geojson');target.unlink(missing_ok=True)
 command=['java','-Xmx1536m','-DmaxRunningTime=30','-cp',str(CLASSES),'btools.server.BRouter',str(ROOT/'benchmark-data'),str(PROFILES),query,str(OUT/name)]
 before=time.monotonic()
 try:
  p=subprocess.run(command,capture_output=True,text=True,timeout=40)
  execution={'query':query,'command':command,'wall_seconds':time.monotonic()-before,'returncode':p.returncode,'stdout':p.stdout,'stderr':p.stderr}
 except subprocess.TimeoutExpired as e:
  execution={'query':query,'wall_seconds':time.monotonic()-before,'timeout':True,'stdout':str(e.stdout),'stderr':str(e.stderr)}
 (OUT/(name+'-execution.json')).write_text(json.dumps(execution,indent=2))
 if not target.exists():
  result={'test':name,'success':False,'wall_seconds':execution['wall_seconds'],'error':execution.get('stdout','')[-1500:]}
 else:
  f=json.loads(target.read_text())['features'][0];prop=f['properties'];rows=prop['messages'];headers=rows[0]
  roads={};signals=0;stops=0;tolls=0;poor=0;nodes=[]
  for values in rows[1:]:
   row=dict(zip(headers,values));tags=row.get('WayTags','');node=row.get('NodeTags','')
   highway=re.search(r'(?:^| )highway=([^ ]+)',tags);road=highway.group(1) if highway else 'other'
   roads[road]=roads.get(road,0)+float(row['Distance'])/1000
   if 'highway=traffic_signals' in node or 'crossing=traffic_signals' in node:signals+=1
   if 'highway=stop' in node:stops+=1
   if 'toll=yes' in tags or 'barrier=toll_booth' in node:tolls+=1
   if road in ('track','path','footway','cycleway','steps','bridleway'):poor+=1
   if node:nodes.append({'lon':float(row['Longitude'])/1e6,'lat':float(row['Latitude'])/1e6,'tags':node})
  coords=f['geometry']['coordinates'];liters=int(prop['total-energy'])/36e6 if profile=='hypercruise-306-thermal' else None
  result={'test':name,'success':True,'profile':profile,'wall_seconds':execution['wall_seconds'],'distance_km':int(prop['track-length'])/1000,'fuel_liters':liters,'l_per_100km':liters/(int(prop['track-length'])/100000) if liters is not None else None,'ascent_displayed_m':int(prop['filtered ascend']),'ascent_modeled_m':prop.get('modeled-ascent'),'ascent_raw_m':sum(max(0,b[2]-a[2]) for a,b in zip(coords,coords[1:])),'travel_seconds':float(prop['total-time']),'roads_km':roads,'tagged_signal_rows':signals,'tagged_stop_rows':stops,'toll_rows':tolls,'excluded_path_rows':poor,'start':coords[0],'end':coords[-1],'points':points,'avoids_motorways':avoid_motorways}
  (OUT/(name+'-nodes.json')).write_text(json.dumps(nodes,indent=2))
  if profile=='hypercruise-reference-temps':result['static_objective_time_seconds']=int(prop['cost'])*3.6/130
 print(json.dumps(result),flush=True)
 (OUT/(name+'-summary.json')).write_text(json.dumps(result,indent=2))
 return result

def mixed_corridor():
 entry='1.49214,43.557617';exit='1.370333,43.51189'
 parts=[run('sud-avec-peripherique-approche',[START,entry]),run('sud-avec-peripherique-raccordement',[entry,exit],False),run('sud-avec-peripherique-d817',[exit,MARTORY,CAPVERN,END])]
 if not all(p['success'] for p in parts):return {'test':'corridor-sud-d817-peripherique-gratuit','success':False,'parts':parts}
 result={'test':'corridor-sud-d817-peripherique-gratuit','success':True,'method':'Three sequential local runs; motorway allowance restricted to Toulouse connection only. Corridor approximation, not measured GPS trace.','parts':[p['test'] for p in parts]}
 for key in ('wall_seconds','distance_km','fuel_liters','ascent_displayed_m','ascent_modeled_m','ascent_raw_m','travel_seconds','tagged_signal_rows','tagged_stop_rows','toll_rows','excluded_path_rows'):result[key]=sum(p[key] for p in parts)
 result['roads_km']={}
 for p in parts:
  for highway,distance in p['roads_km'].items():result['roads_km'][highway]=result['roads_km'].get(highway,0)+distance
 result['start']=parts[0]['start'];result['end']=parts[-1]['end'];result['part_endpoint_matches']=[{'a_end':a['end'],'b_start':b['start']} for a,b in zip(parts,parts[1:])]
 result['l_per_100km']=result['fuel_liters']/(result['distance_km']/100)
 coordinates=[]
 for p in parts:
  coords=json.loads((OUT/(p['test']+'0.geojson')).read_text())['features'][0]['geometry']['coordinates']
  coordinates.extend(coords[1:] if coordinates and coordinates[-1]==coords[0] else coords)
 geo={'type':'FeatureCollection','features':[{'type':'Feature','properties':result,'geometry':{'type':'LineString','coordinates':coordinates}}]}
 (OUT/(result['test']+'0.geojson')).write_text(json.dumps(geo))
 (OUT/(result['test']+'-summary.json')).write_text(json.dumps(result,indent=2))
 print(json.dumps(result),flush=True)
 return result

if __name__=='__main__':
 results=[]
 results.append(run('moteur-libre-sans-voie-rapide',[START,END]))
 results.append(run('via-masseube-sans-voie-rapide',[START,MASSEUBE,END]))
 results.append(run('corridor-sud-sans-voie-rapide',[START,'1.491,43.5583',MARTORY,CAPVERN,END]))
 results.append(run('corridor-sud-gratuit-voies-rapides-libres',[START,'1.491,43.5583',MARTORY,CAPVERN,END],False))
 results.append(mixed_corridor())
 results.append(run('temoin-temps-sans-voie-rapide',[START,END],profile='hypercruise-reference-temps'))
 (OUT/'summary.json').write_text(json.dumps(results,indent=2))

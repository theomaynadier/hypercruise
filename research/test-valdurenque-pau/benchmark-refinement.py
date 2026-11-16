#!/usr/bin/env python3
"""Offline, bounded benchmark; records real subprocess time and outputs."""
import json, re, subprocess, time
from pathlib import Path
ROOT = Path(__file__).resolve().parent
OUT = ROOT / 'benchmark-refined-results'
OUT.mkdir(exist_ok=True)
CLASSES = ROOT / 'benchmark-thermal-classes'
if not CLASSES.exists(): CLASSES = ROOT / 'build/classes'
PROFILES = ROOT / 'misc/profiles2'
if not PROFILES.exists(): PROFILES = ROOT / 'profiles'

def run(name, destination, window=40, anticipation=1, preference=1, profile='hypercruise-306-thermal'):
    query = (f'lonlats=-0.3708,43.2944|{destination}&profile={profile}&alternativeidx=0&format=geojson'
             f'&profile:avoid_motorways=1&profile:avoid_toll=1&profile:thermal_elevation_window_m={window}'
             f'&profile:thermal_anticipation={anticipation}&profile:thermal_local_preference={preference}')
    cmd = ['java', '-Xmx1536m', '-DmaxRunningTime=30', '-cp', str(CLASSES),
           'btools.server.BRouter', str(ROOT/'benchmark-data'), str(PROFILES), query, str(OUT/name)]
    filename = OUT/f'{name}0.geojson'
    filename.unlink(missing_ok=True)
    start = time.monotonic()
    try:
        process = subprocess.run(cmd, capture_output=True, text=True, timeout=40)
        execution = dict(query=query, command=cmd, wall_seconds=time.monotonic()-start,
                         returncode=process.returncode, stdout=process.stdout, stderr=process.stderr)
    except subprocess.TimeoutExpired as error:
        execution = dict(query=query, wall_seconds=time.monotonic()-start, timeout=True,
                         stdout=str(error.stdout), stderr=str(error.stderr))
    (OUT/f'{name}-execution.json').write_text(json.dumps(execution, indent=2))
    if not filename.exists():
        result = dict(test=name, success=False, wall_seconds=execution['wall_seconds'], error=execution.get('stdout','')[-1500:])
    else:
        feature = json.loads(filename.read_text())['features'][0]
        prop = feature['properties']
        rows = prop['messages']; headers = rows[0]
        roads = {}; forbidden = []
        for values in rows[1:]:
            row = dict(zip(headers,values)); tags = row.get('WayTags','')
            match = re.search(r'(?:^| )highway=([^ ]+)',tags)
            road = match.group(1) if match else 'other'
            roads[road] = roads.get(road,0) + float(row['Distance'])/1000
            if road in ('motorway','motorway_link','trunk','trunk_link','track','path','footway','cycleway','steps','bridleway') or re.search(r'(?:^| )(?:toll|motorroad)=yes(?: |$)',tags) or 'barrier=toll_booth' in row.get('NodeTags',''):
                forbidden.append(row)
        liters = int(prop['total-energy'])/36000000 if profile.endswith('thermal') else None
        result = dict(test=name, success=True, wall_seconds=execution['wall_seconds'],
                      distance_km=int(prop['track-length'])/1000, displayed_filtered_ascent_m=int(prop['filtered ascend']),
                      chemical_energy_j=int(prop['total-energy']), fuel_liters=liters,
                      modeled_ascent_m=prop.get('modeled-ascent'),
                      travel_seconds=float(prop['total-time']), cost=int(prop['cost']),
                      roads_km=roads, forbidden_sections=len(forbidden),
                      start=feature['geometry']['coordinates'][0], end=feature['geometry']['coordinates'][-1])
    print(json.dumps(result), flush=True)
    return result

if __name__ == '__main__':
    results = []
    for name, window, anticipation, preference in [
        ('sans-corrections-optionnelles',0,0,0), ('preference-seule',0,0,1),
        ('altitude-seule',40,0,0), ('anticipation-seule',0,1,0),
        ('physique',40,1,0), ('complet',40,1,1)]:
        results.append(run('pau-ascain-'+name, '-1.6204,43.3451',window,anticipation,preference))
    for name, preference in [('physique',0),('complet',1)]:
        results.append(run('pau-montpellier-sud-'+name, '3.8906,43.5841',preference=preference))
    results.append(run('pau-ascain-stock-control','-1.6204,43.3451',profile='hypercruise-strict'))
    (OUT/'summary.json').write_text(json.dumps(results,indent=2))

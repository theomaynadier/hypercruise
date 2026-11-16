from pathlib import Path
import subprocess,hashlib,json,argparse
parser=argparse.ArgumentParser();parser.add_argument("--maps-dir",default="../../maps");args=parser.parse_args()
out=Path('build/session-0849/classes');out.mkdir(parents=True,exist_ok=True)
sources=[*Path('app/engine-src').rglob('*.java'),*[Path('app/src/fr/hypercruise')/n for n in ['AppInfo.java','MapStore.java','LocalEngine.java','LocalRouter.java','LocalSplice.java']],*Path('tests/corridors-0849/stubs').rglob('*.java'),*Path('tests/corridors-0849').glob('*.java')]
subprocess.run(['java','--module','jdk.compiler/com.sun.tools.javac.Main','--release','11','-cp','tests/traffic-native/lib/json-20240303.jar','-d',str(out),*map(str,sources)],check=True)
maps=Path(args.maps_dir).resolve();paths=sorted(maps.glob('*.rd5'))
subprocess.run(['java','-cp',str(out),'MapIntegrity0847',*map(str,paths)],check=True)
pins=[]
for p in paths:
 h=hashlib.sha256(p.read_bytes()).hexdigest();p.with_name(p.name+'.verified').write_text(f'{p.stat().st_size}\n{p.stat().st_mtime_ns//1000000}\n{h}\n');pins.append({'name':p.name,'bytes':p.stat().st_size,'sha256':h})
Path('evidence/corridors-0849').mkdir(exist_ok=True);Path('evidence/corridors-0849/maps-pins.json').write_text(json.dumps(pins,indent=2))
session=Path('build/session-0849/data');session.mkdir(exist_ok=True);link=session/'segments'
if not link.exists():link.symlink_to(maps,target_is_directory=True)
print('Production native engine compiled; fresh RD5 integrity checked')

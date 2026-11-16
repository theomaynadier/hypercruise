from pathlib import Path
import subprocess,json,sys,shutil,zipfile
root=Path(__file__).resolve().parents[1];kind=sys.argv[1];out=root/'evidence'/('tests-'+kind);out.mkdir(parents=True,exist_ok=True)
names=['traffic-plan-0837.cjs','traffic-engine-0837.cjs','traffic-tile-gate-0836.cjs','traffic-stationary-0835.cjs','traffic-quota-0834.cjs','traffic-tomtom-0830.cjs','traffic-lines-0829.cjs','traffic-0828.cjs','guidance-ui-0827.cjs','guidance-voice-0827.cjs','mixed-routing-0825.cjs','ui-local-vm-test.js','reroute-089.cjs','reroute-ui-089.cjs','nav-camera-0815.cjs','nav-motion-088.cjs','speed-limit-0819.cjs','speed-limit-ui-0819.cjs','navigation-hud-0820.cjs']
work=root
if kind!='source':
 work=out/'project';work.mkdir(exist_ok=True)
 with zipfile.ZipFile(sys.argv[2]) as z:
  for name in z.namelist():
   if name.startswith('assets/'):
    p=work/'app'/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(z.read(name))
 shutil.copytree(root/'tests',work/'tests',dirs_exist_ok=True)
 names=[n for n in names if n!='mixed-routing-0825.cjs'] # mixed-routing also asserts readable source snippets: run differential assertions separately.
results=[]
for name in names:
 try:
  r=subprocess.run(['node','tests/'+name],cwd=work,capture_output=True,text=True,timeout=180)
  (out/(name+'.log')).write_text(r.stdout+r.stderr);ok=r.returncode==0
 except subprocess.TimeoutExpired as e:
  (out/(name+'.log')).write_text(str(e));ok=False
 results.append({'test':name,'passed':ok});print(kind,name,'PASS' if ok else 'FAIL',flush=True)
(out/'results.json').write_text(json.dumps(results,indent=2))
sys.exit(not all(x['passed'] for x in results))

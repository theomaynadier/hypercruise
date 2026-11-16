from pathlib import Path
import zipfile,hashlib,json,re,subprocess,sys,struct,zlib
apk=Path(sys.argv[1]);sdk=Path(sys.argv[2]);bt=sdk/'build-tools/35.0.0';out=Path('evidence/final');out.mkdir(parents=True,exist_ok=True)
old=Path('evidence/reference.apk');java='java'
def run(args,name):
 r=subprocess.run([str(x) for x in args],capture_output=True,text=True,check=True);(out/name).write_text(r.stdout+r.stderr);return r.stdout
before=run([java,'-jar',bt/'lib/apksigner.jar','verify','--print-certs',old],'baseline-signature.txt');after=run([java,'-jar',bt/'lib/apksigner.jar','verify','--verbose','--print-certs','--min-sdk-version','28',apk],'signature.txt')
pat=r'certificate SHA-256 digest: ([0-9a-f]{64})';cert=re.search(pat,after)[1];assert cert==re.search(pat,before)[1]==Path('security/signing-certificate.sha256').read_text().strip()
badging=run([bt/'aapt2','dump','badging',apk],'badging.txt');assert "name='fr.hypercruise.app'" in badging and "versionCode='35'" in badging and "versionName='0.8.26'" in badging
manifest=run([bt/'aapt2','dump','xmltree',apk,'--file','AndroidManifest.xml'],'manifest.txt')
for attr in ['debuggable','allowBackup','usesCleartextTraffic']:
 assert re.search(attr+r'[^\n]*=false',manifest),attr
run([bt/'zipalign','-c','-v','4',apk],'alignment.txt')
integrity=json.loads(Path('evidence/integrity.json').read_text());secrets=[Path('signing/password.txt').read_bytes().strip(),Path('signing/hypercruise.p12').read_bytes()]
forbidden=[];scanned=0
sourceFiles=0
credential=re.compile(rb'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|gh[pousr]_[A-Za-z0-9]{30,}|sk-(?:proj-)?[A-Za-z0-9_-]{30,}')
for folder in ['app/src','app/engine-src','app/assets']:
 for file in Path(folder).rglob('*'):
  if file.is_file():
   sourceFiles+=1;payload=file.read_bytes()
   assert not credential.search(payload),'Credential pattern in source '+str(file)
   assert not any(secret and secret in payload for secret in secrets),'Signing secret in app source'

with zipfile.ZipFile(apk) as z:
 assert z.testzip() is None
 for name in z.namelist():
  data=z.read(name);scanned+=1
  if name.endswith(('.java','.kt','.p12','.jks','.keystore','.pem','.map')) or name.startswith(('assets/signing/','assets/security/','assets/evidence/')):forbidden.append(name)
  assert not any(s and s in data for s in secrets),'Signing secret embedded'
  assert not re.search(rb'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|gh[pousr]_[A-Za-z0-9]{30,}|sk-(?:proj-)?[A-Za-z0-9_-]{30,}',data),'Credential pattern in '+name
  if name in ['classes.dex']:(out/name).write_bytes(data)
 for name,sha in integrity['assets'].items():assert hashlib.sha256(z.read('assets/'+name)).hexdigest()==sha,name
 assert not forbidden,forbidden
 dex=(out/'classes.dex').read_bytes();assert dex.startswith(b'dex\n') and hashlib.sha1(dex[32:]).digest()==dex[12:32] and zlib.adler32(dex[12:])&0xffffffff==struct.unpack('<I',dex[8:12])[0]
dump=run([bt/'dexdump','-a',out/'classes.dex'],'dexdump.txt')
assert "Lfr/hypercruise/MainActivity;" in dump
assert 'Lbtools/router/KinematicModel;' in dump
for method in ['request','checkpointTrace','checkpointPlan','exportFile','startGps','stopGps','keepAwake','speak','silence']:assert "name          : '"+method+"'" in dump,method
mapping=Path('build/r8-mapping.txt').read_text();renamed=[]
for a,b in re.findall(r'^([^# ].*?) -> (.*?):$',mapping,re.M):
 if a!=b:renamed.append([a,b])
assert len(renamed)>30
result={'passed':True,'sha256':hashlib.sha256(apk.read_bytes()).hexdigest(),'certificateSha256':cert,'sameSignerAsStable':True,'versionCode':35,'versionName':'0.8.26','sizeBytes':apk.stat().st_size,'baselineSizeBytes':old.stat().st_size,'entriesScanned':scanned,'sourceFilesScanned':sourceFiles,'protectedResources':len(integrity['assets']),'renamedClasses':len(renamed),'secretsFound':0,'note':'Pattern scan and exact signing-secret exclusion, not an exhaustive proof of absence of all unknown secrets. No Android device execution.'}
(out/'audit.json').write_text(json.dumps(result,indent=2));print(json.dumps(result,indent=2))

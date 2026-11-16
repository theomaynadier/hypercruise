"""Verify packaged bytes against the exact integrity table compiled into the DEX."""
from pathlib import Path
import re,sys,zipfile,hashlib,json
root=Path(__file__).resolve().parents[1];apk=Path(sys.argv[1]);source=(root/'app/src/fr/hypercruise/BuildIntegrity.java').read_text()
pins=dict(re.findall(r'EXPECTED\.put\("([^"]+)","([a-f0-9]{64})"\)',source));assert len(pins)>180,'Missing integrity table'
errors=[]
with zipfile.ZipFile(apk) as z:
 names=z.namelist();dex=b''.join(z.read(n) for n in names if re.fullmatch(r'classes\d*\.dex',n))
 for name,digest in pins.items():
  entry='assets/'+name
  if names.count(entry)!=1:errors.append({'asset':name,'error':'missing/duplicate'})
  elif hashlib.sha256(z.read(entry)).hexdigest()!=digest:errors.append({'asset':name,'error':'integrity mismatch'})
  if digest.encode() not in dex:errors.append({'asset':name,'error':'pin absent from compiled DEX'})
report={'apk':apk.name,'pinnedResources':len(pins),'errors':errors,'passed':not errors};print(json.dumps(report,indent=2));sys.exit(bool(errors))

from pathlib import Path
import zipfile,struct,subprocess,json,sys,os
sdk=Path(sys.argv[1] if len(sys.argv)>1 else os.environ['HYPER_SDK'])
src=Path('output/Hypercruise-0.8.26-HARDENED.apk');out=Path('evidence/final/tampered-test.apk');original=src.read_bytes()
eocd=original.rfind(b'PK\x05\x06');cd=struct.unpack_from('<I',original,eocd+16)[0]
assert original[cd-16:cd]==b'APK Sig Block 42'
size=struct.unpack_from('<Q',original,cd-24)[0];block=original[cd-size-8:cd]
with zipfile.ZipFile(src) as a,zipfile.ZipFile(out,'w') as b:
 for info in a.infolist():
  data=a.read(info.filename)
  if info.filename=='assets/core.js':data+=b'\n/* tamper test */\n'
  b.writestr(info,data)
raw=bytearray(out.read_bytes());eocd=raw.rfind(b'PK\x05\x06');cd=struct.unpack_from('<I',raw,eocd+16)[0];raw[cd:cd]=block;struct.pack_into('<I',raw,eocd+len(block)+16,cd+len(block));out.write_bytes(raw)
with zipfile.ZipFile(out) as z:assert z.testzip() is None
r=subprocess.run(['java','-jar',str(sdk/'build-tools/35.0.0/lib/apksigner.jar'),'verify','--verbose',str(out)],capture_output=True,text=True)
Path('evidence/final/tamper-test.log').write_text(r.stdout+r.stderr)
assert r.returncode!=0,'Modified APK unexpectedly verifies'
Path('evidence/final/tamper-test.json').write_text(json.dumps({'passed':True,'exitCode':r.returncode,'validZip':True,'originalSigningBlockRetained':True,'changedAsset':'assets/core.js','signatureRejected':True},indent=2))
print('PASS: modified resource, valid ZIP and original signature block; apksigner rejects content')

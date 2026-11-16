#!/usr/bin/env python3
"""Build-time pin of the public signer certificate and selected local assets; no secrets."""
from pathlib import Path
import hashlib,json,re,subprocess,sys
assets=Path(sys.argv[1]);sdk=Path(sys.argv[2]);java=sys.argv[3]
# La classe épinglée est écrite hors des sources (build/generated) : app/src garde la version de développement.
target=Path(sys.argv[4] if len(sys.argv)>4 else 'build/generated/BuildIntegrity.java')
# Verify the existing keystore's public certificate against the stable certificate pin.
subprocess.run([java,'--module','java.base/sun.security.tools.keytool.Main','-exportcert','-keystore','signing/hypercruise.p12','-storepass:file','signing/password.txt','-alias','hypercruise','-file','build/signature-certificate.der'],capture_output=True,text=True,check=True)
fingerprint=hashlib.sha256(Path('build/signature-certificate.der').read_bytes()).hexdigest()
expected=Path('security/signing-certificate.sha256').read_text().strip()
if fingerprint!=expected:raise SystemExit('Refusing unexpected signing certificate')
class Match:
 def __getitem__(self,index):return fingerprint
m=Match()
files={p.relative_to(assets).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in assets.rglob('*') if p.is_file() and ((len(p.relative_to(assets).parts)==1 and (p.suffix in ['.js','.html','.css'] or p.name in ['traffic-reference.json','traffic-sections.json'])) or (p.relative_to(assets).as_posix().startswith('voice/fr/') and p.suffix in ['.json','.ogg']))}
entries='\n'.join('EXPECTED.put('+json.dumps(k)+','+json.dumps(v)+');' for k,v in sorted(files.items()))
source='''package fr.hypercruise;
import android.content.Context;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;
final class BuildIntegrity {
 private static final String CERT="'''+m[1]+'''";
 private static final Map<String,String> EXPECTED=new HashMap<>();
 static {'''+entries+'''}
 private static String sha(byte[] bytes) throws Exception {byte[] h=MessageDigest.getInstance("SHA-256").digest(bytes);StringBuilder b=new StringBuilder();for(byte x:h)b.append(String.format(Locale.ROOT,"%02x",x&255));return b.toString();}
 static boolean verifySigner(Context c){try{
  if((c.getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE)!=0)return false;
  Signature[] signers=c.getPackageManager().getPackageInfo(c.getPackageName(),PackageManager.GET_SIGNING_CERTIFICATES).signingInfo.getApkContentsSigners();
  return signers.length==1 && CERT.equals(sha(signers[0].toByteArray()));
 }catch(Exception e){return false;}}
 static InputStream checkedAsset(Context c,String path) throws Exception {
  InputStream in=c.getAssets().open(path);String expected=EXPECTED.get(path);if(expected==null)return in;
  try(InputStream owned=in;ByteArrayOutputStream out=new ByteArrayOutputStream()){
   byte[] buf=new byte[16384];int n;while((n=owned.read(buf))!=-1)out.write(buf,0,n);byte[] data=out.toByteArray();
   if(!expected.equals(sha(data)))throw new SecurityException("Protected resource integrity failure");
   return new ByteArrayInputStream(data);
  }
 }
}
'''
target.parent.mkdir(parents=True,exist_ok=True);target.write_text(source)
Path('evidence/integrity.json').write_text(json.dumps({'signerCertificateSha256':m[1],'assets':files},indent=2))
print('Generated local integrity checks for',len(files),'resources; public certificate pinned')

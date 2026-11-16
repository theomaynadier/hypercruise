from pathlib import Path
import sys,zipfile
apk=Path(sys.argv[1]);target=Path(sys.argv[2]);target.mkdir(parents=True,exist_ok=True)
with zipfile.ZipFile(apk) as z:
 for name in z.namelist():
  if name.startswith('assets/') and not name.endswith('/'):
   relative=Path(name[7:]);assert '..' not in relative.parts and not relative.is_absolute()
   file=target/relative;file.parent.mkdir(parents=True,exist_ok=True);file.write_bytes(z.read(name))
print('Extracted APK assets to',target)

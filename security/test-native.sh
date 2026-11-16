#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${HYPER_SDK:?Set HYPER_SDK}"
mkdir -p build/native/classes evidence/native
java --module jdk.compiler/com.sun.tools.javac.Main --release 11 -classpath build/classes -d build/native/classes tests/ProfilePolicy0824.java tests/ReflectionModel0826.java
java_runtime_root="$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")"
java --module jdk.jlink/jdk.tools.jimage.Main extract --dir build/native/runtime "$java_runtime_root/lib/modules"
python3 - "$HYPER_SDK" <<'PY'
from pathlib import Path
from zipfile import ZipFile,ZIP_DEFLATED
import sys
with ZipFile('build/native/java-base.jar','w',ZIP_DEFLATED) as z:
 for module in ['java.base','java.xml']:
  for p in Path('build/native/runtime',module).rglob('*.class'):z.write(p,p.relative_to(Path('build/native/runtime',module)).as_posix())
with ZipFile(Path(sys.argv[1])/'platforms/android-35/android.jar') as src,ZipFile('build/native/android-only.jar','w',ZIP_DEFLATED) as z:
 for n in src.namelist():
  if not n.startswith(('java/','javax/','jdk/','sun/')):z.writestr(n,src.read(n))
with ZipFile('build/classes.jar') as src,ZipFile('build/native/input.jar','w',ZIP_DEFLATED) as z:
 for n in src.namelist():z.writestr(n,src.read(n))
 for p in Path('build/native/classes').rglob('*.class'):z.write(p,p.relative_to('build/native/classes').as_posix())
Path('build/native/test-keep.pro').write_text('-keep class btools.router.ProfilePolicy0824 { public static void main(java.lang.String[]); }\n-keep class btools.router.ReflectionModel0826 { public static void main(java.lang.String[]); }\n')
PY
java -cp "$HYPER_SDK/build-tools/35.0.0/lib/r8.jar" com.android.tools.r8.R8 --release --classfile --lib build/native/java-base.jar --lib build/native/android-only.jar --pg-conf security/r8-rules.pro --pg-conf build/native/test-keep.pro --output build/native/r8.jar build/native/input.jar
for archive in input r8; do
 java -cp "build/native/$archive.jar" btools.router.ProfilePolicy0824 app/assets/routing | tee "evidence/native/$archive-policy.log"
 java -cp "build/native/$archive.jar" btools.router.ReflectionModel0826 app/assets/routing | tee "evidence/native/$archive-reflection.log"
done

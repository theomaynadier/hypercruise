#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${HYPER_SDK:?Set HYPER_SDK to the private SDK installation directory}"
mkdir -p "$HYPER_SDK/downloads" "$HYPER_SDK/platforms" "$HYPER_SDK/build-tools" "$HYPER_SDK/bin"
curl -fL --retry 2 https://dl.google.com/android/repository/build-tools_r35_linux.zip -o "$HYPER_SDK/downloads/build-tools.zip"
curl -fL --retry 2 https://dl.google.com/android/repository/platform-35_r02.zip -o "$HYPER_SDK/downloads/platform.zip"
python3 - "$HYPER_SDK" <<'PY'
from pathlib import Path
import hashlib,sys,zipfile
sdk=Path(sys.argv[1])
for file,expected in [('build-tools.zip','2cfaa0bbb2336e9ec18ed3ecea84fa2e2af607bc'),('platform.zip','0bb560a90a7a2cbd0dd8348224d518b638fe7949')]:
 assert hashlib.sha1((sdk/'downloads'/file).read_bytes()).hexdigest()==expected,file
with zipfile.ZipFile(sdk/'downloads/build-tools.zip') as z:z.extractall(sdk/'build-tools')
with zipfile.ZipFile(sdk/'downloads/platform.zip') as z:z.extractall(sdk/'platforms')
(sdk/'build-tools/android-15').rename(sdk/'build-tools/35.0.0')
for name in ['aapt','aapt2','aidl','apksigner','d8','dexdump','split-select','zipalign']:
 tool=sdk/'build-tools/35.0.0'/name
 if tool.is_file():tool.chmod(tool.stat().st_mode | 0o111)
(sdk/'build-tools/35.0.0/lib/r8.jar').write_bytes((sdk/'build-tools/35.0.0/lib/d8.jar').read_bytes())
p=sdk/'bin/javac';p.write_text('#!/bin/sh\nexec java --module jdk.compiler/com.sun.tools.javac.Main "$@"\n');p.chmod(0o755)
PY
(cd security && npm ci --ignore-scripts --no-audit --no-fund)

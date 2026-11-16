#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
check(){ if "$@" >/dev/null 2>&1; then printf 'OK   %s\n' "$*"; else printf 'FAIL %s\n' "$*"; fail=1; fi; }
check command -v node
check command -v npm
check command -v python3
check command -v java
check "$HYPER_JAVA" --module jdk.compiler/com.sun.tools.javac.Main -version
if [ -z "${HYPER_SDK:-}" ]; then echo 'FAIL HYPER_SDK is unset'; fail=1
else
 dex_jar=d8.jar
 if [ "${HYPER_USE_R8:-1}" = "1" ]; then dex_jar=r8.jar; fi
 for p in platforms/android-35/android.jar build-tools/35.0.0/aapt2 build-tools/35.0.0/zipalign "build-tools/35.0.0/lib/$dex_jar" build-tools/35.0.0/lib/apksigner.jar; do
  if [ -f "$HYPER_SDK/$p" ]; then echo "OK   $p"; else echo "FAIL $p"; fail=1; fi
 done
fi
if node -e "require('./security/node_modules/terser')" >/dev/null 2>&1; then echo 'OK   pinned local Terser'; else echo 'FAIL local Terser (cd security && npm install --ignore-scripts)'; fail=1; fi
exit "$fail"

#!/usr/bin/env bash
#
# Fabrication de l'APK Hypercruise (pas de Gradle : aapt2 + javac + D8/R8 + apksigner).
#
#   ./build.sh dev       APK de développement, installable À CÔTÉ de l'app officielle
#                        (paquet fr.hypercruise.app.dev, clé jetable dans build/dev-key,
#                        sources JS lisibles, pas de contrôle d'intégrité).
#   ./build.sh release   APK distribuable HARDENED (Terser + obfuscation sélective + R8,
#                        intégrité des assets, certificat historique exigé dans signing/).
#
# La version est lue dans app/AndroidManifest.xml ; `node tools/set-version.cjs` la change partout.
# Ne pas lancer deux builds en même temps dans la même racine (dossiers build/ communs).
set -euo pipefail
cd "$(dirname "$0")"

mode="${1:-dev}"
case "$mode" in dev | release) ;; *) echo "Usage : $0 [dev|release]" >&2; exit 2 ;; esac

: "${HYPER_SDK:=${ANDROID_HOME:-$HOME/Android/Sdk}}"
export HYPER_SDK
export HYPER_JAVA="${HYPER_JAVA:-$(command -v java)}"
export HYPER_JS_VARIANT="${HYPER_JS_VARIANT:-selective}"
bt="$HYPER_SDK/build-tools/35.0.0"
platform="$HYPER_SDK/platforms/android-35/android.jar"
for required in "$bt/aapt2" "$bt/zipalign" "$bt/lib/apksigner.jar" "$platform"; do
  [ -f "$required" ] || { echo "SDK Android incomplet : $required manquant (voir docs/ENVIRONNEMENT.md)" >&2; exit 1; }
done
# build-tools 35 ne livre que d8.jar ; il contient aussi la classe R8.
dexjar="$bt/lib/r8.jar"; [ -f "$dexjar" ] || dexjar="$bt/lib/d8.jar"

version="$(sed -n 's/.*android:versionName="\([^"]*\)".*/\1/p' app/AndroidManifest.xml)"
[ -n "$version" ] || { echo 'versionName introuvable dans le manifest' >&2; exit 1; }
node tools/set-version.cjs --check

mkdir -p build output
rm -rf build/classes build/dex build/generated
mkdir -p build/classes build/dex build/generated

if [ "$mode" = release ]; then
  export HYPER_HARDENED=1 HYPER_USE_R8=1 HYPER_REQUIRE_SIGNING_KEY=1
  if [ ! -s signing/hypercruise.p12 ] || [ ! -s signing/password.txt ]; then
    echo 'Clé de signature historique absente de signing/ : build release refusé.' >&2
    echo 'Aucune clé de remplacement ne sera créée (elle ne mettrait pas à jour l’app installée).' >&2
    exit 1
  fi
  bash security/check-build-env.sh
  bash security/beta-check.sh
  HYPER_ASSET_OUTPUT="$PWD/build/hardened-assets" node security/protect-assets.cjs
  node security/verify-staged-assets.cjs
  node security/test-transformed-core.cjs
  # Version épinglée de BuildIntegrity (certificat + SHA-256 des assets), générée hors des sources.
  python3 security/generate-integrity.py "$PWD/build/hardened-assets" "$HYPER_SDK" "$HYPER_JAVA" \
    build/generated/BuildIntegrity.java
  asset_dir="$PWD/build/hardened-assets"
  trap 'rm -rf "$PWD/build/hardened-assets"' EXIT
  apk="output/Hypercruise-$version-HARDENED.apk"
  link_flags=()
  keystore=signing/hypercruise.p12 keypass=signing/password.txt
else
  for f in app/assets/*.js; do node --check "$f"; done
  asset_dir="$PWD/app/assets"
  apk="output/Hypercruise-$version-dev.apk"
  # Débogable : permet `adb shell run-as` (injecter un trajet, lire les fichiers de l'app) sur émulateur.
  link_flags=(--rename-manifest-package fr.hypercruise.app.dev --debug-mode)
  keystore=build/dev-key/dev.p12 keypass=build/dev-key/password.txt
  if [ ! -s "$keystore" ]; then
    mkdir -p build/dev-key
    head -c 24 /dev/urandom | base64 > "$keypass"
    "$HYPER_JAVA" --module java.base/sun.security.tools.keytool.Main -genkeypair -alias hypercruise \
      -keyalg RSA -keysize 3072 -validity 3650 -storetype PKCS12 -keystore "$keystore" \
      -storepass:file "$keypass" -dname 'CN=Hypercruise DEV (jetable)' > /dev/null 2>&1
    echo 'Clé de développement jetable créée dans build/dev-key/ (jamais pour une release).'
  fi
fi

"$bt/aapt2" compile --dir app/res -o build/resources.zip
"$bt/aapt2" link -o build/resources.apk -I "$platform" --manifest app/AndroidManifest.xml \
  --auto-add-overlay -0 ogg "${link_flags[@]}" build/resources.zip

# Sources Java : app/src + moteur ; en release, BuildIntegrity vient de build/generated.
find app/src app/engine-src -name '*.java' > build/sources.txt
if [ "$mode" = release ]; then
  grep -v '/BuildIntegrity\.java$' build/sources.txt > build/sources.tmp
  echo build/generated/BuildIntegrity.java >> build/sources.tmp
  mv build/sources.tmp build/sources.txt
fi
"$HYPER_JAVA" --module jdk.compiler/com.sun.tools.javac.Main --release 11 -encoding UTF-8 -nowarn \
  -classpath "$platform" -d build/classes @build/sources.txt
(cd build/classes && rm -f ../classes.jar && zip -qr ../classes.jar .)

if [ "$mode" = release ]; then
  "$HYPER_JAVA" -cp "$dexjar" com.android.tools.r8.R8 --release --min-api 28 --lib "$platform" \
    --pg-conf security/r8-rules.pro --pg-map-output build/r8-mapping.txt --output build/dex build/classes.jar
else
  "$HYPER_JAVA" -cp "$dexjar" com.android.tools.r8.D8 --debug --min-api 28 --lib "$platform" \
    --output build/dex build/classes.jar
fi

# Les assets sont ajoutés une seule fois, ici (jamais via aapt2 -A en plus).
HYPER_MODE="$mode" python3 - "$asset_dir" <<'PY'
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED, ZIP_STORED
import hashlib, json, os, sys

assets = Path(sys.argv[1])
if os.environ['HYPER_MODE'] == 'release':
    report = Path('evidence/js', os.environ.get('HYPER_JS_VARIANT', 'selective') + '-assets.json')
    for entry in json.loads(report.read_text())['report']:
        if hashlib.sha256((assets / entry['file']).read_bytes()).hexdigest() != entry['sha256']:
            raise SystemExit('Assets protégés modifiés avant empaquetage : ' + entry['file'])
with ZipFile('build/resources.apk') as src, ZipFile('build/unsigned.apk', 'w', ZIP_DEFLATED) as out:
    for item in src.infolist():
        if not item.filename.startswith('assets/'):
            out.writestr(item, src.read(item.filename))
    for asset in sorted(assets.rglob('*')):
        if asset.is_file():
            stored = asset.suffix == '.ogg'
            out.write(asset, 'assets/' + asset.relative_to(assets).as_posix(),
                      compress_type=ZIP_STORED if stored else ZIP_DEFLATED)
    for dex in sorted(Path('build/dex').glob('*.dex')):
        out.write(dex, dex.name)
PY

"$bt/zipalign" -f -p 4 build/unsigned.apk build/aligned.apk
signed="$(mktemp "$PWD/build/hyper-signed.XXXXXX.apk")"
"$HYPER_JAVA" -jar "$bt/lib/apksigner.jar" sign --ks "$keystore" --ks-key-alias hypercruise \
  --ks-pass "file:$keypass" --v4-signing-enabled false --out "$signed" build/aligned.apk
"$HYPER_JAVA" -jar "$bt/lib/apksigner.jar" verify "$signed"
"$bt/zipalign" -c 4 "$signed"
python3 -c "import sys,zipfile; assert zipfile.ZipFile(sys.argv[1]).testzip() is None" "$signed"
mv -f "$signed" "$apk"

if [ "$mode" = release ]; then
  python3 security/verify-apk-assets.py "$apk" "$asset_dir"
  python3 security/release-gate.py "$apk"
  python3 security/verify-integrity-apk.py "$apk" > evidence/integrity-apk.json
fi
echo "APK $mode : $apk ($(stat -c %s "$apk") octets)"

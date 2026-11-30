#!/usr/bin/env bash
# Construit l'APK Hypercruise RS : ./build-apk.sh [debug|release]
# Prérequis : SDK/NDK (~/Android/Sdk), cargo-ndk, cibles rustup Android.
# Release : clé ~/hypercruise-rs.jks (à créer, jamais dans le dépôt), mot de passe dans $HC_KS_PASS.
# ABI : $HC_ABIS (défaut arm64-v8a) — chaque ABI coûte plusieurs Go de `target/`.
set -euo pipefail
MODE=${1:-debug}
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | tail -1)}
BT=$ANDROID_HOME/build-tools/34.0.0

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -1)
[[ $VERSION =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)(-alpha\.([0-9]+)|-beta\.([0-9]+))?$ ]] \
  || { echo "Version « $VERSION » invalide (X.Y.Z, X.Y.Z-alpha.N ou X.Y.Z-beta.N)"; exit 1; }
# versionCode croissant : X*1_000_000 + Y*10_000 + Z*100 + N (alpha : N, beta : 50+N, finale : 99).
MAJ=${BASH_REMATCH[1]} MIN=${BASH_REMATCH[2]} PAT=${BASH_REMATCH[3]}
if [ -n "${BASH_REMATCH[5]}" ]; then SUFFIX=${BASH_REMATCH[5]}
elif [ -n "${BASH_REMATCH[6]}" ]; then SUFFIX=$((50 + BASH_REMATCH[6]))
else SUFFIX=99; fi
VERSION_CODE=$(( MAJ * 1000000 + MIN * 10000 + PAT * 100 + SUFFIX ))
echo "Hypercruise RS $VERSION (versionCode $VERSION_CODE), mode $MODE"
OUT=$ROOT/target/apk/$MODE
rm -rf "$OUT" && mkdir -p "$OUT/lib"

FLAGS=(); [ "$MODE" = release ] && FLAGS+=(--release)
TARGETS=${HC_ABIS:-arm64-v8a}
NDK_T=(); for t in $TARGETS; do NDK_T+=(-t "$t"); done
(cd "$ROOT" && cargo ndk "${NDK_T[@]}" -o "$OUT/lib" build -p hypercruise-android "${FLAGS[@]}")

"$BT/aapt2" compile --dir "$HERE/res" -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/base.apk" -I "$ANDROID_HOME/platforms/android-34/android.jar" \
  --manifest "$HERE/AndroidManifest.xml" "$OUT/res.zip" --auto-add-overlay \
  --version-name "$VERSION" --version-code "$VERSION_CODE" --replace-version
# Pont Java (localisation, audio) → classes.dex, sans Gradle : javac + d8 (voir java/fr/hypercruise/rs/Bridge.java).
mkdir -p "$OUT/classes" "$OUT/dex"
javac -nowarn -Xlint:-options -source 8 -target 8 -encoding UTF-8 -bootclasspath "$ANDROID_HOME/platforms/android-34/android.jar" \
  -d "$OUT/classes" $(find "$HERE/java" -name '*.java')
"$BT/d8" --min-api 26 --lib "$ANDROID_HOME/platforms/android-34/android.jar" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class')
(cd "$OUT/dex" && zip -q "$OUT/base.apk" classes.dex)
# Bibliothèques natives non compressées + alignées (NativeActivity).
(cd "$OUT" && zip -q -r -0 base.apk lib)
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"

if [ "$MODE" = release ]; then
  KS=${HC_KS:-$HOME/hypercruise-rs.jks}
  [ -f "$KS" ] || { echo "Clé absente : keytool -genkey -v -keystore $KS -alias hypercruise -keyalg RSA -keysize 2048 -validity 10000"; exit 1; }
  "$BT/apksigner" sign --ks "$KS" --ks-key-alias hypercruise --ks-pass env:HC_KS_PASS --out "$OUT/hypercruise-rs.apk" "$OUT/aligned.apk"
else
  KS=$HOME/.android/debug.keystore
  [ -f "$KS" ] || { echo "Clé debug absente ($KS) : lancer d'abord le build Cydera"; exit 1; }
  "$BT/apksigner" sign --ks "$KS" --ks-pass pass:android --out "$OUT/hypercruise-rs.apk" "$OUT/aligned.apk"
fi
echo "APK : $OUT/hypercruise-rs.apk"

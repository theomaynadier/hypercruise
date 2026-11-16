from pathlib import Path
import json
root=Path(__file__).resolve().parents[1]
build=(root/'build.sh').read_text();manifest=(root/'app/AndroidManifest.xml').read_text();activity=(root/'app/src/fr/hypercruise/MainActivity.java').read_text();rules=(root/'security/r8-rules.pro').read_text()
profile=json.loads((root/'security/release-profile.json').read_text())
checks={
 'Measured selective profile is default':('HYPER_JS_VARIANT:-'+profile['variant']) in build,
 'R8 release required':'HYPER_HARDENED=1 HYPER_USE_R8=1 HYPER_REQUIRE_SIGNING_KEY=1' in build and 'com.android.tools.r8.R8 --release' in build,
 'No D8 fallback':'com.android.tools.r8.D8' not in build,
 'No key generation':'-genkeypair' not in build and '-genkeypair' not in (root/'compile-docker.sh').read_text(),
 'Existing certificate pinned':'security/generate-integrity.py' in build,
 'Protected staging and APK validation':'security/protect-assets.cjs' in build and 'security/verify-apk-assets.py' in build,
 'Stable package and incremented version':'package="fr.hypercruise.app"' in manifest and 'versionCode="66"' in manifest and 'versionName="0.8.57"' in manifest,
 'No debug backup or HTTP':all(x in manifest for x in ['android:debuggable="false"','android:allowBackup="false"','android:usesCleartextTraffic="false"']),
 'WebView debugging explicitly off':'WebView.setWebContentsDebuggingEnabled(false)' in activity,
 'JavaScript bridge kept':'JavascriptInterface public <methods>' in rules,
 'BRF reflection constructor kept':'btools.router.KinematicModel { <init>(); }' in rules,
 'No broad warning suppression':'-dontwarn' not in rules,
}
for label,passed in checks.items():print(('PASS ' if passed else 'FAIL ')+label)
(root/'evidence/final').mkdir(exist_ok=True)
(root/'evidence/final/release-config.json').write_text(json.dumps(checks,indent=2));assert all(checks.values())

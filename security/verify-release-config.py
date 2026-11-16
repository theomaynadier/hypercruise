from pathlib import Path
import json
root=Path(__file__).resolve().parents[1]
build=(root/'build.sh').read_text();manifest=(root/'app/AndroidManifest.xml').read_text();activity=(root/'app/src/fr/hypercruise/MainActivity.java').read_text();rules=(root/'security/r8-rules.pro').read_text()
release_branch=build.split('if [ "$mode" = release ]; then',1)[1].split('\nelse\n',1)[0]
profile=json.loads((root/'security/release-profile.json').read_text())
checks={
 'Measured selective profile is default':('HYPER_JS_VARIANT:-'+profile['variant']) in build,
 'R8 release required':'HYPER_HARDENED=1 HYPER_USE_R8=1 HYPER_REQUIRE_SIGNING_KEY=1' in build and 'com.android.tools.r8.R8 --release' in build,
 'Release never signs with the throwaway dev key':'build/dev-key' not in release_branch and 'signing/hypercruise.p12' in release_branch,
 'Existing certificate pinned':'security/generate-integrity.py' in build,
 'Protected staging and APK validation':'security/protect-assets.cjs' in build and 'security/verify-apk-assets.py' in build,
 'Stable package and version aligned with release profile':'package="fr.hypercruise.app"' in manifest and ('versionName="'+profile['version']+'"') in manifest,
 'No debug backup or HTTP':all(x in manifest for x in ['android:debuggable="false"','android:allowBackup="false"','android:usesCleartextTraffic="false"']),
 'WebView debugging explicitly off':'WebView.setWebContentsDebuggingEnabled(false)' in activity,
 'JavaScript bridge kept':'JavascriptInterface public <methods>' in rules,
 'BRF reflection constructor kept':'btools.router.KinematicModel { <init>(); }' in rules,
 'No broad warning suppression':'-dontwarn' not in rules,
}
for label,passed in checks.items():print(('PASS ' if passed else 'FAIL ')+label)
(root/'evidence/final').mkdir(exist_ok=True)
(root/'evidence/final/release-config.json').write_text(json.dumps(checks,indent=2));assert all(checks.values())

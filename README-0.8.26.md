# Hypercruise 0.8.26 HARDENED

Version issue de la sauvegarde stable 0.8.25. La version stable et sa sauvegarde restent intactes.
Cette sauvegarde est privee : sources, tests et mappings R8. Aucune cle privee ni mot de passe de signature n'y sont inclus.

## Compiler localement sans Git

Prerequis : Linux x86_64, Java 17 avec jdk.compiler, Node et npm, Python3, curl, unzip.
Restaurer signing/hypercruise.p12 et signing/password.txt depuis la sauvegarde privee 0.8.25.
Le certificat public attendu est dans security/signing-certificate.sha256. Ne pas le modifier pour contourner un conflit de signature.

HYPER_SDK=/chemin/vers/sdk bash security/install-tools.sh
PATH=/chemin/vers/sdk/bin:$PATH HYPER_SDK=/chemin/vers/sdk bash build.sh

R8 est obligatoire : aucun remplacement par D8 et aucune generation de nouvelle cle.
L'APK final est output/Hypercruise-0.8.26-HARDENED.apk.
Le mapping build/r8-mapping.txt doit rester prive pour diagnostiquer les traces et ne doit pas etre embarque dans l'APK.

## Tests

python3 security/run-suites.py source
python3 security/run-suites.py final output/Hypercruise-0.8.26-HARDENED.apk
python3 security/audit-final.py output/Hypercruise-0.8.26-HARDENED.apk /chemin/vers/sdk

Le test mixed-routing-0825 inclut des assertions sur des fragments de source : il est execute sur les sources. Le test differentiel security/equivalence.cjs verifie les resultats des ressources protegees contre la reference et les huit autres suites sont executees contre les ressources de l'APK final.
Les anciens tests restent archives. Les donnees RD5 et un environnement Android sont necessaires aux benchmarks complets et aux essais sur appareil ; ils ne sont pas remplaces par les tests Node/VM.

Consulter le rapport PDF et evidence/ pour les protections effectivement retenues, les mesures, les limites et les incidents de validation.
Les bibliotheques et BRouter conservent leurs licences d'origine. L'obfuscation ne transforme pas du code tiers libre en code proprietaire.

## Reproduire les comparaisons locales

python3 security/extract-apk-assets.py evidence/reference.apk build/reference-assets
python3 security/extract-apk-assets.py output/Hypercruise-0.8.26-HARDENED.apk build/final-assets
node security/equivalence.cjs build/reference-assets build/final-assets evidence/final/equivalence.json
node security/performance.cjs build/reference-assets build/final-assets evidence/final/performance.json
node --expose-gc security/memory.cjs build/final-assets
HYPER_SDK=/chemin/vers/sdk bash security/test-native.sh

Ces scripts utilisent des simulations et des proxies JVM/V8, pas un appareil Android.
Le script Docker optionnel n'a pas ete execute pendant cette compilation ; il refuse desormais toute generation de cle.

# Hypercruise 0.8.27 - voix française préenregistrée

Mise à jour de la version protégée 0.8.26, package fr.hypercruise.app, versionCode 36. Les réglages, cartes et modèles de calcul restent compatibles. La signature d’origine 0.8.26 est conservée. R8 release, Terser prudent et obfuscation sélective restent activés.

## Voix

163 phrases françaises complètes sont générées à l’avance avec Kokoro-82M v1.0, voix ff_siwis. La voix est synthétique. L’APK embarque seulement des fichiers Ogg Vorbis mono à 24 kHz, sans modèle, synthèse dynamique, service vocal ou clé API. Le lecteur Android utilise l’audio de navigation et un focus temporaire qui permet de réduire la musique. Les annonces sont interrompues à la coupure du son, à la fermeture, au recalcul et au passage en arrière-plan. Une nouvelle annonce remplace l’ancienne ; aucune file d’instructions périmées n’est conservée.

Les virages, bretelles, sorties, maintien de direction, demi-tours, ronds-points (première à huitième sortie), recalcul et arrivée sont couverts. Les noms de rues, villes et numéros de route ne sont jamais transmis au lecteur. Ils restent affichés à l’écran. Pour une sortie de rond-point au-delà de huit, le guidage vocal reste générique.

La voix annonce les distances usuelles de 100, 200, 300, 500 et 800 m, puis l’action immédiate. Les annonces sont quantifiées et déclenchées selon la distance et la vitesse ; elles ne sont pas un compte à rebours exact. Un bouton « Écouter la voix française » se trouve dans les options de navigation.

## Vérifications

- 719 assertions de choix des annonces, confidentialité des libellés, sorties de rond-point, déclenchement ville/voie rapide et absence de répétition.
- Tests des commandes réelles de l’interface : aperçu, coupure/rétablissement, annonces système, exclusion des noms et interruption en arrière-plan.
- 12 assertions du lecteur Java avec médias et focus Android simulés : annulation d’une ancienne instruction, callback périmé, fin de lecture, erreur, perte/refus de focus et destruction.
- Contrôle audio : tous les fichiers sont décodables, non vides, normalisés et correspondent au catalogue de l’APK.
- Suites d’interface et GPS exécutées sur les sources puis sur le JavaScript extrait de l’APK protégé.
- Signature, version, alignement, ressources protégées et absence de secrets vérifiés sur l’APK.

Le moteur, ses profils, la caméra, le style cartographique et le suivi GPS sont conservés. Les contrôles ne constituent pas un essai routier ou un test audio sur téléphone/Bluetooth. La qualité vocale reste à apprécier à l’écoute.

## Construire

Les commandes restent celles de build.sh avec Android SDK 35 et JDK 17. Installer les dépendances verrouillées : `cd security && npm ci --ignore-scripts`. Fournir les deux fichiers privés de signature dans signing/ puis définir HYPER_SDK et lancer `bash build.sh`. Aucun changement de clé n’est autorisé. Cette archive exclut la clé et son mot de passe : conserver la sauvegarde privée 0.8.25.

Pour tester la voix : `node tests/guidance-voice-0827.cjs`, `node tests/guidance-ui-0827.cjs`, `python3 tests/test-guidance-native.py`. Le script tools/voice/generate.py peut régénérer hors ligne les fichiers manquants avec les modèles placés dans HC_VOICE_MODEL_DIR ; la télémétrie ONNX est désactivée avant import.

Les sources et licences de la voix figurent dans app/assets/vendor/Voice-SOURCES.txt. Kokoro : Apache-2.0 ; kokoro-onnx : MIT ; provenance SIWIS : CC BY 4.0. Les licences BRouter et des composants cartographiques restent dans app/assets/vendor.

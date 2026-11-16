# Hypercruise 0.8.52 — caméra libre et trafic visible sous le bleu

22 octobre 2026. Mise à jour de 0.8.51 ; Android versionCode 61, même signature d’origine.

## Caméra libre en navigation

Le suivi GPS se suspend dès le contact avec la carte, avant que les déplacements de caméra à chaque image ne puissent empêcher le glissement de démarrer. Déplacement, zoom, rotation et inclinaison restent ensuite manuels : la fin du pincement ne réactive plus automatiquement le suivi. Le GPS, la position du véhicule, l’enregistrement et le guidage continuent.

Le bouton Recentrer devient bleu pour signaler que la caméra est libre. Appuyer dessus rétablit la vue de guidage et son zoom automatique. Le bouton de cap reste également une action explicite permettant de reprendre le guidage dans l’orientation choisie. En vue libre, le zoom ne remplace plus l’inclinaison choisie par l’utilisateur.

## Jaune/rouge visible sous l’itinéraire bleu

Le centre de l’itinéraire reste bleu. Une bande colorée légèrement plus large apparaît sous son contour, aux endroits où les observations disponibles indiquent un ralentissement ou un bouchon. Elle dépasse sur les côtés et demeure visible sans recouvrir le bleu.

Cette bande suit la géométrie exacte du tracé sélectionné, découpée selon les observations alignées. Les routes voisines ne sont pas toutes épaissies. Les couches générales de trafic restent sous les itinéraires. Les données publiques, les observations de tuiles TomTom et les observations recueillies sur le corridor peuvent alimenter la présentation. Les observations expirées, le sens opposé et les sections non alignées sont écartés par le rapprochement géométrique existant ; cela n’est pas une preuve d’identification parfaite de chaque chaussée proche.

La bande est un affichage : elle ne change ni la géométrie du trajet, ni les estimations de temps/carburant, ni la sélection Rapide/Compromis/Éco. Le moteur 0.8.50 sans plafonds de durée et sans doublons de vitesse reste conservé. Les plans déjà enregistrés sont compatibles.

## Vérifications réalisées

- Tests navigateur avec le véritable rendu MapLibre et l’application, puis avec les scripts protégés extraits de l’APK final.
- Vrais événements de souris et événements tactiles CDP : glissement, molette, pincement, rotation à deux doigts, inclinaison à deux doigts, maintien de la vue pendant des positions GPS simulées régulières, puis reprise explicite via Recentrer. Rotation mesurée de plus de 18° dans le test final. Aucun recentrage automatique après les gestes.
- Navigation réelle de l’interface sur des réponses natives de routage simulées : trois cartes, trafic, demande manuelle de recalcul, guidage, interactions sur écran 360×640 et absence d’erreur JavaScript. Ce n’est pas un essai routier sur téléphone.
- Vérification des pixels : centre bleu et rouge/jaune visibles sur les côtés, en vue carte et en navigation inclinée. Sept situations : création initiale, actualisation après dessin, sélection/actualisation TomTom, navigation 3D, réactivation du trafic, rechargement complet du style, restauration de la bande.
- Le test visuel utilise des lignes rouges/jaunes synthétiques. Les tuiles TomTom sont simulées vides pour vérifier l’ordre des couches ; la conversion des ratios de vitesse en couleurs et le découpage de leurs géométries sont testés séparément.
- Tests de géométrie : portion alignée, rue parallèle éloignée, sens opposé, données expirées, ratios rouge/jaune et absence de bande pour le trafic fluide.
- Régressions : adaptateur cartographique, gestionnaires de navigation, contrôles TomTom et filtrage des sections publiques.
- APK signé avec la clé d’origine, R8 release, Terser et obfuscation sélective ; manifeste, DEX, alignement, ZIP, 22 scripts protégés et 191 empreintes d’intégrité vérifiés.

## Installation et sources

Installer `Hypercruise-0.8.52-HARDENED.apk` comme mise à jour. Installation et lancement sur téléphone physique ou émulateur Android non testés ici.

La sauvegarde contient sources, scripts, tests et résultats. Clé privée et mot de passe non recopiés : pour reconstruire une mise à jour, remettre les fichiers signing d’origine de la sauvegarde privée 0.8.25. SDK Android 35/build-tools 35.0.0 ; `npm ci --ignore-scripts` dans security, puis `HYPER_SDK=/chemin/sdk bash build.sh` à la racine.

Le rayon de couverture du trafic de 5 km reste une demande distincte ; cette version ne le déclare pas corrigé.

SHA-256 APK : `c4ea95fe13b21b47cfaca0a707ee3d20435974ccd20b71c6fe718c36557178ab`.

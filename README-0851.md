# Hypercruise 0.8.51 — trafic sous les itinéraires

22 octobre 2026. Mise à jour ciblée de 0.8.50, version Android 60, même signature d’origine.

Le trafic rouge et jaune se trouve désormais sous les contours et les traits des itinéraires, sur la carte et pendant la navigation. Les couches publiques et TomTom sont placées avant la première couche de tracé réellement présente. Cet ordre est rétabli lors du dessin d’un itinéraire, de sa sélection, de l’actualisation du trafic, d’une désactivation/réactivation et du rechargement complet du style.

La cause était `raiseTraffic()` : après le dessin ou la promotion d’un tracé, elle remontait systématiquement le trafic au-dessus des lignes. La même méthode conserve ses points d’appel mais positionne maintenant les couches sous les tracés. Les couleurs et épaisseurs sont conservées.

Le moteur de calcul et la logique de sélection de la 0.8.50 sont conservés : pas de plafond +25 %/×2 et pas de doublon pour une simple différence de vitesse. Les trajets déjà sauvegardés restent utilisables.

## Vérifications

- Test dans Chromium avec le véritable rendu MapLibre, sur les sources puis sur les scripts protégés extraits de l’APK final.
- Deux sections superposées au tracé, rouge et jaune : lecture des pixels au centre de chaque ligne pour confirmer que la couleur visible est celle de l’itinéraire bleu.
- Six situations : trafic créé avant le tracé, trafic actualisé après le tracé, sélection et rafraîchissement TomTom, navigation inclinée à 45°, désactivation/réactivation en navigation, rechargement complet du style.
- Pour chacune, les six couches de trafic publiques/TomTom restent sous les contours et traits de tous les itinéraires. Les tuiles TomTom sont simulées vides pour ce contrôle d’ordre ; les pixels sont vérifiés sur les lignes GeoJSON rouge et jaune. Le fond et les mesures de trafic de ce test sont synthétiques.
- Suites de régression réussies : adaptateur cartographique, cycle de vie TomTom et géométrie/filtrage des sections publiques.
- R8 release, Terser et obfuscation sélective conservés ; signature d’origine, manifeste, DEX, alignement, ZIP, scripts protégés et 190 empreintes d’intégrité vérifiés. Aucune erreur JavaScript dans le test visuel.

## Fichiers et limites

Installer `Hypercruise-0.8.51-HARDENED.apk` comme mise à jour. L’installation et le lancement sur téléphone ou émulateur Android n’ont pas été testés ici.

La sauvegarde contient les sources, les tests et leurs résultats ; la clé privée et son mot de passe ne sont pas recopiés. Pour reconstruire une mise à jour, remettre les fichiers signing de la sauvegarde privée 0.8.25 d’origine. Compiler avec SDK Android 35/build-tools 35.0.0 et le script build.sh.

Le rayon de chargement de trafic de 5 km et les autres demandes de navigation ne sont pas inclus dans cette correction d’ordre d’affichage.

SHA-256 APK : `0a60e28f0f9b94a01dcb4204db5c2618ecb9c4f9c7057c6c379adf3bc4898779`.

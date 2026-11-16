# Hypercruise 0.8.66 — Extremiling à partir d’Éco

La recherche et la sélection des modes Éco, Compromis et Rapide restent inchangées. Extremiling commence par cette recherche ordinaire, conserve son candidat Éco, rejoue plusieurs corridors à une allure adaptée et lance des recherches supplémentaires avec et sans péage.

Sur les routes ordinaires adaptées, l’allure testée est plafonnée à 70 km/h par les limites et contraintes physiques existantes. Sur les autoroutes, voies rapides et motorroad, les objectifs Éco sont conservés. Les options explicites « éviter les autoroutes » et « éviter les péages » restent indépendantes et prioritaires ; l’option Extremiling ne force plus l’exclusion de toutes les autoroutes.

Le résultat Éco reste admissible : une autre route ne le remplace que si ses coûts complets et son carburant sont vérifiés face à Éco, sans hausse de coût ni de carburant. À coût égal, la route doit gagner du temps ; un ralentissement sans gain visible d’au moins un demi-centime est écarté. Un prix de péage inconnu ne devient pas zéro. Une comparaison dont le coût Éco est inconnu conserve cette solution et ne certifie aucun gain supplémentaire.

L’écran propose une carte verte « Extremiling », avec soit le gain supplémentaire estimé face à Éco, soit « Solution Éco conservée ». Le rapide reste la référence de calcul des gains, sans apparaître comme unique carte rouge sous un faux nom. Les interfaces de navigation utilisent le nom Extremiling et adaptent les conseils aux portions rapides. Un recalcul Extremiling reprend la recherche et la comparaison, avec le cap initial disponible.

Le calcul reste approximatif et limité par le temps disponible sur le téléphone. La garantie locale concerne les candidats évalués dans le même calcul, avec les mêmes options et observations de trafic ; ce n’est pas une preuve d’optimum global ni une garantie face à tout calcul indépendant effectué à un autre moment. Les litres et euros restent estimés.

## Vérifications du 24 octobre 2026

- Tests du moteur Android compilé sur JVM, avec deux cartes RD5 contrôlées : Pau rue Ronsard → Valdurenque, Extremiling autorisé et sans péage, ainsi qu’un trajet urbain et son recalcul avec cap.
- Sur Pau → Valdurenque, les modules ordinaires 0.8.65 et 0.8.66 donnent exactement les mêmes trois géométries, distances, durées et litres, avec les mêmes données natives. La sélection Éco/Compromis/Rapide reste inchangée.
- 25 contrôles ciblés : exemple dominé des captures, repli Éco, gains réels, péages inconnus, fermeture, restrictions explicites et conseils d’allure.
- Non-régression de sélection Pau–Brive, Biarritz et variantes urbaines sur captures natives ; 103 contrôles soleil, tunnels, limitations et ronds-points ; règles de guidage et de vitesse.
- Contrôles navigateur sur sources et ressources de l’APK : paramètres, trois cartes ordinaires, Extremiling et repli Éco, nom en navigation, modes jour/nuit, caméra libre, trafic, alertes et crédit unique à l’arrivée. Les réponses natives y sont simulées ; les calculs natifs sont testés séparément.
- Ressources réellement extraites de l’APK rejouées avec le moteur natif. Signature Android habituelle, R8, transformation des 31 JavaScript et intégrité de 200 ressources conservées.
- Aucun essai physique sur téléphone pendant cette session.

Les métriques et plans sont dans `evidence/corridors-0866`. Le dossier `valdurenque_apk` contient le témoin ordinaire utilisant les modules 0.8.65 ; `valdurenque_extreme_apk` contient le test final des modules extraits de l’APK 0.8.66. Les noms historiques de dossiers des anciens outils sont conservés.

Compilation : `HYPER_SDK=/chemin/sdk bash build.sh`, après installation des dépendances et fourniture du certificat privé habituel. Les ressources Android sont liées séparément, puis tous les assets transformés sont assemblés une seule fois depuis l’arbre contrôlé. Les clés privées ne sont pas incluses dans cette sauvegarde.

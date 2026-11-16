# Hypercruise 0.8.50 — durées sans plafond et tracés distincts

22 octobre 2026. À partir de 0.8.49. Android versionCode 59 ; même identifiant et même signature d’origine.

## Changement demandé

Suppression des seuils de durée +25 % pour Compromis et ×2 pour Éco, ainsi que du filtre +25 % sur les candidats intermédiaires. Le recalcul économique lié au trafic ne rejette plus une variante à cause d’un nombre fixe de minutes ou d’un pourcentage de durée. Aucun plafond de durée de trajet ne sert à classer les propositions.

Éco retient le candidat distinct le moins cher parmi les tracés complets évalués. Compromis compare le temps supplémentaire et l’économie par rapport aux deux offres réellement trouvées ; il cherche le point d’équilibre sur les candidats non dominés. Il n’impose ni une proportion d’autoroute 50/50 ni une limite de retard. Une variante plus lente et plus chère qu’Éco ne remplit pas artificiellement la carte centrale. Le seuil financier de 5 % est remplacé par 0,25 € ; les tarifs inconnus restent inconnus.

La distinction géographique s’applique aux trois cartes et à Extremiling : une différence de vitesse, de consommation, de nom ou de densité de points sur le même tracé ne suffit pas. Le Rapide reste affiché si un seul tracé utile existe.

Les recherches globales auparavant interrompues après 4,5 s disposent désormais de jusqu’à 18 s selon le budget restant. Les contournements locaux sont poursuivis tant que des fenêtres utiles et du budget sont disponibles, sans limite fixe de trois tentatives. Une borne technique garde l’app réactive : budget de découverte 90 s, enveloppe de planification 110 s, session native 150 s. Ce sont des protections d’exécution, pas des critères d’admissibilité de la durée des trajets. Aucun parcours infini, aucune garantie d’explorer toutes les routes.

Les anciens plans sauvegardés sont invalidés au changement de planificateur ; leurs points de départ et d’arrivée restent conservés. Appuyer sur Comparer recalcule avec 0.8.50.

## Pau–Brive recalculé avec le code extrait de l’APK

| Offre | Durée | Distance | Autoroute | Autres routes | Coût total estimé |
| --- | ---: | ---: | ---: | ---: | ---: |
| Le plus rapide | 3 h 43 | 395.3 km | 383.8 km | 11.5 km | 76.69 € |
| Compromis | 4 h 48 | 340.5 km | 147.7 km | 192.8 km | 49.03 € |
| Éco | 5 h 54 | 340.8 km | 10.2 km | 330.6 km | 28.87 € |

Le Compromis emprunte environ 148 km d’autoroute et 193 km d’autres routes, contre 329 km et 65 km en 0.8.49. Il dépasse l’ancien plafond +25 % : 4 h 48 contre 3 h 43. Il économise environ 27,66 € par rapport au Rapide et gagne environ 1 h 06 sur Éco.

Profil 306 inchangé, carburant 1,75 €/L, graphes RD5 du 22 octobre déjà contrôlés en CRC/version. Les montants incluent les péages connus et sont des estimations du modèle, pas des mesures de conduite. Les catégories OSM primary/secondary ne permettent pas d’appeler automatiquement toutes les autres routes « départementales ».

## Vérifications effectuées

- Pau–Brive natif puis JavaScript protégé extrait de l’APK : mêmes géométries, durées, consommations et péages. Trois tracés distincts.
- Calculs natifs supplémentaires : Pau–Arcachon, Bayonne, Tarbes, petit trajet urbain, Pau–Brive sans péage, Pau–Brive sans autoroute et Tarbes en Extremiling. Respect des options et absence de doublons vérifiés. Recalcul Compromis vers Tarbes exécuté avec cap initial.
- Tests ciblés source et APK : Compromis au-delà de +25 %, Éco au-delà de ×2, cas jusqu’à ×100, refus des mêmes coordonnées à vitesse différente, refus du même tracé rééchantillonné, dédoublonnage Extremiling, prix inconnu et refus d’un faux milieu dominé.
- 11 suites de régression : sélection, péages, trafic, recalcul, limitations, caméra, mouvement et voix. Les anciens tests qui attendaient le petit supplément de prix sur Éco ont été adaptés au nouveau choix du moins cher et aux durées sans plafond.
- 3 suites navigateur mobile sur les ressources protégées de l’APK : recherche de villes et sélection, trafic/recalcul/navigation, trois cartes et péages. Réponses natives simulées pour ces interactions ; les essais routiers natifs précédents sont séparés.
- R8 release, Terser et obfuscation sélective conservés. Signature d’origine, manifeste, DEX, alignement, archive, 21 scripts protégés et 190 empreintes d’intégrité contrôlés.

## Installation et sources

Installer `Hypercruise-0.8.50-HARDENED.apk` comme mise à jour, puis relancer Comparer. Aucun test d’installation ou de lancement sur appareil/émulateur Android n’a été effectué ici. Aucun changement de cartes, de profil physique ou de signature.

La sauvegarde contient sources, scripts, tests et preuves. La clé et son mot de passe n’y sont pas recopiés : réutiliser les fichiers `signing/hypercruise.p12` et `signing/password.txt` de la sauvegarde privée 0.8.25 d’origine pour reconstruire une mise à jour. `npm ci --ignore-scripts` dans security, puis `HYPER_SDK=/chemin/sdk bash build.sh` à la racine ; SDK 35/build-tools 35.0.0.

Cette livraison répond aux plafonds et doublons. Les autres demandes visuelles/navigation listées dans README-0840 restent distinctes et ne sont pas déclarées corrigées.

SHA-256 APK : `699e1046f0a121035dabe1fdd65b4ca4d04024aefe6967c0f65322f03c0a552d`.

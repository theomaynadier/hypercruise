# Hypercruise 0.8.49 — intégration des corridors

22 octobre 2026. Base de production : 0.8.40. Laboratoire repris : généralisation 0848.
Version Android : 58. Même application, même clé de signature, mêmes cartes et profils de données.

## Livraison

Le planificateur de l’app utilise désormais la recherche adaptative, les contournements locaux raccordés sur des arêtes identiques et orientées, et la sélection conjointe Compromis/Éco. Chaque géométrie nouvelle est rejouée entièrement aux deux allures avant sélection. Les restrictions sont vérifiées sur les deux évaluations. Les prix inconnus restent inconnus, et le Rapide reste la durée minimale parmi les candidats évalués.

Budget de découverte : 30 s, enveloppe totale de planification : 45 s ; Extremiling conserve sa branche et son enveloppe antérieures. Ce ne sont pas des garanties de temps sur téléphone. Les recherches locales peuvent être composées. Les corridors gratuits et globaux restent disponibles selon le budget. Une seule route peut être affichée sur un petit trajet ; les cartes ne sont pas remplies par de simples variantes d’allure.

Trafic, recalcul en navigation, options indépendantes, péages et recherche de villes 0.8.40 conservés. Le Compromis porte explicitement son mode pour le recalcul. Aucun remplacement du profil physique ou des consommations par des valeurs du petit graphe théorique.

## Calculs réellement exécutés ici

Graphes BRouter téléchargés le 22 octobre, CRC/version contrôlés ; empreintes dans `evidence/corridors-0849/maps-pins.json`. Les graphes ont évolué depuis le laboratoire. Profil 306 et carburant à 1,75 €/L. Les montants sont des estimations carburant + péages du modèle, pas des mesures sur route. Temps serveur hors démarrage JVM et installation des cartes, sans trafic réel.

| Cas | Calcul source | Offres | Rapide | Compromis | Éco |
| --- | ---: | ---: | ---: | ---: | ---: |
| brive | 22.39 s | 3 | 76.69 € | 70.35 € | 29.52 € |
| arcachon | 5.38 s | 3 | 60.99 € | 45.82 € | 15.32 € |
| bayonne | 5.86 s | 3 | 22.59 € | 20.34 € | 8.67 € |
| tarbes | 3.43 s | 3 | 8.75 € | 6.83 € | 4.21 € |
| gueret | 19.70 s | 3 | 87.64 € | 75.56 € | 39.49 € |
| city | 1.18 s | 1 | 0.71 € | — | — |
| brive_no_tolls | 19.94 s | 2 | 29.05 € | — | 27.69 € |
| brive_no_highways | 16.18 s | 2 | 28.70 € | — | 27.69 € |
| tarbes_extreme | 2.91 s | 2 | 4.29 € | — | 3.83 € |

Le code JavaScript extrait de l’APK final a recalculé Pau–Brive en 21,73 s et Pau–Guéret en 21,70 s, avec des routes, durées, consommations et prix identiques aux sources. Pau–Brive : Compromis 70,35 €, Éco 29,52 €. Pau–Guéret : Compromis 75,56 €, Éco 39,49 €. Un recalcul natif Compromis vers Tarbes a aussi été exécuté avec une direction initiale.

## Vérifications

- 11 suites de régression source réussies : trafic, sélection, péages, limitations, caméra, mouvement, recalcul et voix. Les assertions anciennes du classement ont été adaptées au contrat 0848 : seuils +25 % / x2, absence de carte en double, ancrage Rapide même si son prix est inconnu. Le classement conjoint remplace les anciennes métadonnées du raccourci Éco.
- 5 suites mobiles sur les ressources protégées extraites de l’APK : recherche et sélection de Pau/Arcachon/Valdurenque, réponses tardives et secours, trois cartes et péages, interactions trafic/recalcul, gestion des cartes et voix. Réponses natives simulées dans le navigateur ; les calculs natifs ci-dessus sont séparés.
- 6 contrôles natifs des raccords exacts : refus des jonctions inversées, des simples proximités et des boucles.
- 40 contrôles natifs de politique/BRF et construction réflexive avant et après R8 : réussis. Signature d’origine, alignement, ZIP/DEX, manifeste, 21 scripts protégés et 190 empreintes de ressources vérifiés.
- Réexécution du laboratoire conservé : 3 464 contrôles de fenêtres, choix des parents, sélection conjointe, 504 graphes et 96 rejeux figés réussis.

## Protection et compilation

R8 release, Terser et obfuscation sélective conservés. Une anomalie de staging a été corrigée : les scripts protégés sont écrits par remplacement atomique, puis leurs empreintes sont comparées au rapport de transformation juste avant empaquetage. La validation de l’archive finale et de son intégrité a réussi.

Clé privée et mot de passe exclus de cette nouvelle archive. Pour reconstruire une mise à jour, remettre les deux fichiers `signing/hypercruise.p12` et `signing/password.txt` de la sauvegarde privée 0.8.25 d’origine. Aucune nouvelle clé n’a été générée.

`npm ci --ignore-scripts` dans `security`, puis `HYPER_SDK=/chemin/sdk bash build.sh` à la racine. JDK via `java --module jdk.compiler/com.sun.tools.javac.Main`, SDK Android 35/build-tools 35.0.0.

Pour les essais natifs : `python3 tests/corridors-0849/build.py --maps-dir /chemin/rd5`, puis `node tests/corridors-0849/plan.cjs brive`. `NO_TOLLS=1`, `NO_HIGHWAYS=1`, `EXTREME=1` et `REROUTE=1` activent les autres cas ; `HC_CHROME` sélectionne un navigateur installé pour les tests mobiles. Les cartes ne sont pas incluses dans l’archive.

## Limites et travail restant

Aucun lancement ni installation sur téléphone physique ou émulateur Android ici. Pas de garantie d’optimalité globale, ni de trois offres partout. Les recherches expirées sont ignorées, les candidats incomplets sont exclus ; les résultats peuvent changer selon le téléphone, les cartes et les données de trafic. La couverture des tarifs reste celle de la 0.8.40.

Cette étape intègre le moteur du laboratoire. Les huit demandes d’interface/navigation laissées en attente dans README-0840 restent à traiter : trafic sous le tracé, couverture de 5 km, contrôle du sens au recalcul, qualité des rues, seuils trafic, flèches, distinction des manœuvres et couleurs du compteur. Le cap est transmis au moteur mais ces points ne sont pas déclarés résolus par cette livraison.

SHA-256 APK : `0a681105280b03dda756309dcb4b91d99750a56961ac2f7d127fde9ab70d68d8`.

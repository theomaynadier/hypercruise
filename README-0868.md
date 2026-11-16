# Hypercruise 0.8.68 — Forcer au maximum les gros axes

Version Android 77, 25 octobre 2026. Mise à jour HARDENED signée avec le certificat habituel.

Dans **Paramètres → Préférences de trajet**, le nouvel interrupteur **Forcer au maximum les gros axes** est désactivé par défaut. Après activation et enregistrement, les anciens résultats sont invalidés pour refaire un calcul correspondant au choix. Le réglage reste enregistré après redémarrage et est conservé en navigation et lors des recalculs.

## Effet du réglage

La recherche pénalise beaucoup plus les rues résidentielles, voies de service et petites routes de desserte, ainsi que les voies explicitement étroites à double sens. Elle favorise les autoroutes lorsqu’elles sont autorisées, voies rapides, nationales et départementales principales. Les voies de transit correctement cartographiées restent distinguées des dessertes ; une vitesse absente ne devient pas une preuve de largeur.

La sélection compare ensuite la présence de petites voies entre les candidats complets, avant de conserver les objectifs habituels : **Éco** pour le coût carburant + péages, **Compromis** pour l’équilibre durée/coût et **Rapide** pour la durée. Les noms et politiques d’allure de ces modes restent identiques. Une simple variante sans gain conserve son statut de Variante ; trois économies ne sont pas inventées si elles n’existent pas.

Les raccordements de proximité aux adresses restent possibles. Aucun type de route n’est rendu absolument interdit par cette option : une desserte incontournable peut encore être utilisée. La préférence n’équivaut pas à choisir uniquement l’autoroute, et ne force pas le paiement d’un péage. **Éviter les péages** et **Éviter les autoroutes** restent indépendants et prioritaires. Extremiling conserve son comportement d’allure adaptée et son repli Éco, avec cette même préférence de route.

Le choix peut demander plus de temps ou coûter plus cher pour éviter un raccourci. La largeur et la qualité de toutes les rues françaises ne sont pas connues : le moteur utilise leur classification et les attributs routiers disponibles, pas leur couleur graphique sur la carte.

## Comptabilité inchangée

Les pénalités de préférence servent à rechercher et choisir une géométrie. Elles ne sont pas ajoutées aux litres consommés, au temps affiché, aux péages ni aux économies. Le modèle physique, les tarifs intégrés et les politiques de vitesse ne sont pas recalibrés. Le test natif rejoue exactement la même géométrie avec le drapeau désactivé puis activé : énergie, durée et distance sont identiques.

Quand le réglage est désactivé, les pénalités supplémentaires sont nulles et la sélection habituelle est conservée. Le parcours complet Pau rue Ronsard → Valdurenque a donné les mêmes trois géométries, distances, durées et litres que le témoin précédent.

## Essais internes

- 17 contrôles de la préférence : défaut désactivé, clé de cache, options autoroute/péage, classification, voies étroites, accès aux adresses, filtre désactivé inchangé, trois objectifs et Extremiling.
- Moteur Android compilé sur JVM et cartes RD5 contrôlées : traversée d’Orthez avec et sans préférence, Pau → Biarritz avec préférence, Pau → Biarritz sans péage avec préférence, ainsi qu’un recalcul Compromis avec préférence active.
- Sur la traversée d’Orthez testée, une variante comportant 276 m de rue résidentielle hors accès est remplacée par une variante sans cette portion. Le trajet Rapide de ce cas utilisait déjà des axes principaux et reste identique.
- Pau → Biarritz autorisant les péages conserve trois parcours distincts : Éco environ 2 h 06 / 17,08 €, Compromis 1 h 46 / 20,18 €, Rapide 1 h 15 / 24,51 €. Ces valeurs utilisent le profil de test, pas nécessairement celui du téléphone.
- Le cas sans péage reste à 0 € de péage. Le moteur garde Éco, Rapide et une Variante lorsque les résultats ne fournissent pas de milieu utile distinct.
- Le recalcul Compromis testé reçoit bien le drapeau, conserve son mode et reprend le parcours choisi en utilisant les profils de préférence.
- Tests du navigateur sur les ressources de l’APK : libellé exact, interrupteur accessible, indépendance des options, enregistrement, rechargement de l’application, invalidation des anciens résultats, transmission au calcul initial et au recalcul Compromis. Les réponses natives sont simulées pour les tests d’interface ; les parcours sont calculés séparément avec le moteur natif.
- Non-régression des modes existants, d’Extremiling, du recalcul Compromis, du panneau pliable, des modes jour/nuit, des alertes, de la caméra et du bilan. Signature, manifeste, R8, transformation des 33 JavaScript et intégrité de 202 ressources contrôlés.

Aucun essai physique sur téléphone pendant cette session. Les temps, consommations, péages et gains restent des estimations ; les essais ne prouvent pas une couverture parfaite de toutes les rues d’Orthez ou de France.

## Compilation

`HYPER_SDK=/chemin/sdk bash build.sh`, avec les dépendances et le certificat privé habituel. Les images nécessaires à l’application sont incluses ; clés privées, outils, cartes RD5 et captures internes des essais sont exclus de la sauvegarde.

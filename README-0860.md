# Hypercruise 0.8.60

Version Android 69 — 23 octobre 2026. Mise à jour signée avec le certificat habituel.

## Ce qui change

- Bulles de zones de danger sur la carte du trajet sélectionné, avant le départ et pendant la navigation. Une icône caméra et le libellé « Zone » ; toucher la bulle affiche l’étendue ou la distance restante. Le popup de navigation reste présent. Le réglage de désactivation masque les deux affichages.
- Les bulles désignent une portion de trajet large, calculée à partir des données publiques déjà intégrées. Elles ne désignent pas le point exact de l’appareil. Les zones passées disparaissent ; les bulles se décalent entre positions possibles dans la même zone pour éviter panneaux, boutons et chevauchements.
- Le moteur recherche des parcours différents : plusieurs contournements de sections payantes, recherche de variantes natives en ville et évitements de segments intérieurs si nécessaire. Chaque géométrie est vérifiée et évaluée par le moteur natif.
- Les triplets utiles Éco / Compromis / Rapide restent privilégiés selon le coût total et la durée. Lorsque ces gains n’existent pas, des chemins supplémentaires sont présentés en gris sous « Variante », avec leur surcoût ou leur tarif à confirmer. Un prix incomplet ne supprime plus toutes les autres routes. Aucun trajet identique n’est dupliqué pour remplir une carte avec une autre vitesse.
- Le panneau de saisie est centré horizontalement sur mobile et placé sous les boutons Menu / Mon bilan ; il ne les recouvre plus lorsque le clavier est utilisé. Les suggestions tiennent compte de la hauteur visible et le formulaire se compacte lorsque l’espace est faible.
- Correction du demi-échangeur nord de Biarritz : péage ouvert de 1,20 € classe 1, plutôt qu’une entrée isolée d’un réseau fermé. Cela rétablit le prix complet de la référence Pau–Biarritz et permet sa comparaison financière avec les variantes. Les tarifs inconnus sur d’autres tronçons restent affichés à confirmer.
- Les anciens calculs sauvegardés sont invalidés lors de cette mise à jour ; le départ et la destination sont conservés pour recalculer avec le nouveau moteur.

## Résultat observé avec le moteur réel

Départ : rue Ronsard à Pau (43.318243, -0.356383). Arrivée : centre de Biarritz (43.4833, -1.5586). Données RD5 officielles BRouter téléchargées pour le test. Profil 306 1.9 TD par défaut, carburant 1,75 €/L, sans trafic. Résultats estimés, non mesurés en conduite. Les trois géométries sont différentes.

| Parcours | Durée | Distance | Autoroute | Péages | Carburant + péages |
| --- | --- | --- | --- | --- | --- |
| Éco | 2 h 31 | 115.5 km | 0.0 km | 0.00 € | 9.56 € |
| Compromis | 2 h 00 | 128.0 km | 67.2 km | 5.20 € | 18.17 € |
| Rapide | 1 h 15 | 121.4 km | 114.6 km | 10.90 € | 24.48 € |

Le choix mixte économise environ 6,31 € sur le coût total estimé, avec environ 45 minutes supplémentaires face au rapide. Aucun plafond artificiel de durée n’a été réintroduit. La recherche est bornée en temps de calcul, sans garantie d’optimalité mondiale.

Sur rue Ronsard → centre de Pau, le moteur produit trois chemins différents : référence de 4,524 km / environ 15 min, variantes de 4,547 km / environ 16 min et 4,665 km / environ 21 min. Les deux variantes coûtent davantage dans ce cas et sont grises, sans promesse de gain Éco. Le mode sans péage Pau–Biarritz conserve trois parcours dont les péages sont vérifiés à zéro.

## Validation

- Exécution du vrai moteur Java/BRouter sur Pau–Biarritz, Pau urbain et Pau–Biarritz sans péage ; contrôles de légalité, fuel, géométries distinctes et cohérence de la référence.
- Régression du triplet utile Pau–Brive sur un calcul natif enregistré antérieurement ; tests de sélection sans plafond de durée, prix inconnu et rejet des duplications de vitesse.
- Régressions de tarification nationale (67 vérifications), franchissements de péages, zones de danger nationales, consignes de navigation, anneau de vitesse et flèches.
- Navigateur avec les fichiers de l’APK final : intégrité des ressources, calcul simulé avec réponses natives enregistrées, bulles avant départ et en navigation, désactivation, popup, panneau à 360 / 393 / 709 px, caméra libre, gestes tactiles et suivi GPS simulé.
- Compilation Android avec protection des ressources, signature, contrôles de version et d’intégrité. Pas de test physique sur téléphone effectué dans cette session.

Les trois options sont recherchées, mais un réseau n’offrant réellement qu’un seul chemin légal ne peut pas fournir trois trajets distincts. La couverture des zones reprend les 3 309 positions publiques de la version précédente ; elle ne garantit ni tous les contrôles mobiles ni une donnée exhaustive ou instantanée.

## Sources de la correction et du test

- Grille ASF classe 1 au 1er février 2026, page 5, A63 : https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-asf/ASF-tarifs-2026-non-mailles-C1.pdf
- Données routières BRouter / OpenStreetMap : https://brouter.de/brouter/segments4/W5_N40.rd5
- Géocodage rue Ronsard, Pau : https://api-adresse.data.gouv.fr/search/?q=Rue%20Ronsard%20Pau&limit=1

Le ZIP contient les sources et les résultats de vérification, sans clé de signature ni secret. Les fichiers RD5 et les dépendances de compilation lourdes ne sont pas inclus.

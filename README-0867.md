# Hypercruise 0.8.67 — conserver le Compromis après une erreur de route

Version Android 76, 25 octobre 2026. Mise à jour signée avec le certificat habituel, protections HARDENED conservées.

## Problème corrigé

Certaines variantes Compromis étaient obtenues par des explorations locales dont les métadonnées conservaient `timeWeight: 0` et une exclusion géographique de recherche. Le recalcul réutilisait ces valeurs : le zéro remplaçait le réglage Compromis attendu, et une ancienne exclusion de recherche était encore appliquée depuis la nouvelle position. Le libellé pouvait rester Compromis alors que l’objectif du moteur favorisait surtout les litres. L’application donnait également une couleur verte à tout trajet recalculé non rapide.

## Comportement

- Le mode choisi est mémorisé au début de la navigation et conservé lors des recalculs successifs. Un Compromis conserve son libellé, son rôle et sa couleur orange.
- Le recalcul Compromis utilise explicitement un objectif carburant/temps non nul (`8 L/h` comme poids de temps interne au modèle). Il ne réutilise plus un poids nul d’exploration. Ce poids est une préférence de recherche, pas une consommation facturée.
- Les exclusions géographiques de l’ancienne recherche de variantes sont supprimées. Les alertes de trafic actuelles conservent leur traitement séparé.
- Pour une petite erreur proche du parcours, le moteur cherche d’abord à rejoindre la partie restante du trajet choisi par des points de continuité situés devant la voiture. Ces points limités en nombre conservent les grandes lignes du parcours mixte ; ils ne créent ni route artificielle ni jonction à vol d’oiseau. Chaque section passe par le graphe routier et l’évaluation physique native avec les virages.
- Le cap de la voiture contraint le départ réel. Il n’est pas imposé aux points intermédiaires plus loin sur le parcours.
- Si la continuité est impossible, trop éloignée ou proche de l’arrivée, une nouvelle recherche conserve l’objectif Compromis. Les options explicites d’autoroute et de péage restent prioritaires.
- Une déviation avec trafic est comparée sur son coût ET sa durée, avec un contrôle de présence de petites rues. Une faible économie ne suffit plus à sélectionner automatiquement un gros détour. Une fermeture peut néanmoins rendre un autre parcours nécessaire.

Le calcul initial des modes Éco, Compromis, Rapide et Extremiling est inchangé. Le corps de la fonction de planification a été comparé octet par octet à celui de la 0.8.66. Les paramètres physiques, tarifs, limitations et données radar ne sont pas modifiés.

## Vérifications

- 30 contrôles des règles de recalcul : anciennes métadonnées à zéro, exclusions périmées, intention persistante, continuité vers l’avant, arrivée proche, écart important et arbitrage temps/coût/confort.
- Tests du véritable contrôleur de recalcul : deuxième recalcul conservant le réglage Compromis, cap transmis, continuité indisponible donnant un nouveau Compromis, déviation économisant 1 L mais ajoutant 100 minutes écartée dans le cas simulé.
- Moteur Android de production compilé sur JVM, avec cartes RD5 contrôlées, pour une position sur une autre route près de Pau et une destination à Valdurenque. Ancien recalcul avec métadonnées héritées : limite de recherche atteinte après 18 secondes sur ce cas. Nouveau recalcul : parcours complet, environ 279,1 km restant, 3 h 54 estimées et 148,4 km d’autoroute. Le parcours initial complet faisait 280,9 km et 3 h 55. Il s’agit d’un exemple reproductible, pas d’une garantie universelle de temps de calcul sur téléphone.
- Même test avec les modules réellement extraits de l’APK. Les géométries, segments, carburant, péages, cap et points de continuité sont conservés dans `evidence/reroute-0867`.
- Navigateur mobile sur sources et APK : deux recalculs successifs depuis le cas de mauvaise sortie, nom Compromis, objectif conservé, tracé identifié en orange, points de continuité transmis et anciennes exclusions supprimées. Les réponses natives y sont des captures du test précédent ; le test natif est exécuté séparément.
- Non-régression des cartes de choix, du panneau pliable, de la caméra, du trafic, des paramètres jour/nuit et tunnels, des ronds-points, des alertes radar et du crédit unique à l’arrivée. Les tests de sélection des offres habituelles et d’Extremiling sont conservés.
- Signature, manifeste, R8, transformation des 32 JavaScript et intégrité de 201 ressources vérifiés. Les images nécessaires à la compilation de l’application sont incluses dans la sauvegarde ; les captures internes des essais en sont exclues.

Aucun essai physique sur téléphone pendant cette session. Les temps, consommations, coûts et données cartographiques restent estimés. Le correctif conserve l’intention Compromis ; il ne promet ni le même parcours après tout écart, ni une proportion fixe d’autoroute. Une route fermée ou un écart important peut nécessiter un parcours différent.

## Recompiler

`HYPER_SDK=/chemin/sdk bash build.sh`, avec les dépendances et le certificat privé de signature habituel. Les cartes RD5, outils de compilation, clés privées et captures internes ne sont pas inclus dans la sauvegarde.

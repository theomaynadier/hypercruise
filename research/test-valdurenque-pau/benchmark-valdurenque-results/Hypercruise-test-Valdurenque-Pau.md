# Hypercruise — test personnel Valdurenque → Pau

13 octobre 2026. Moteur local uniquement ; APK et site inchangés.

## Observation utilisateur et test

Trajet indiqué : Valdurenque → périphérique sud de Toulouse → Saint-Martory → Capvern → Pau, préféré à Masseube et au Gers intérieur. Choix confirmé dans le formulaire : D817 sans péage. Aucun tracé GPS exact ni mesure de carburant n’est fourni : les routes reconstruites sont des corridors approchés. Les passages par les centres de Saint-Martory et Capvern peuvent introduire de petits détours que le trajet réel n’a pas.

## Résultat

| Configuration | km | L estimés non validés | D+ affiché* | Feux cartographiés** | Voies rapides + bretelles | Calcul PC |
|---|---:|---:|---:|---:|---:|---:|
| Moteur éco libre, sans voie rapide | 281.342 | 13.090 | 1555 m | 25 | 0.000 km | 11.69 s |
| Via Masseube, sans voie rapide | 277.879 | 13.180 | 1753 m | 21 | 0.000 km | 7.41 s |
| Corridor sud, périphérique aussi interdit | 295.493 | 14.609 | 1433 m | 59 | 0.000 km | 5.19 s |
| Corridor sud, D817 + raccordement périphérique gratuit | 295.337 | 14.044 | 1424 m | 43 | 15.265 km | 6.86 s |
| Corridor sud, tous axes rapides gratuits autorisés | 288.213 | 12.944 | 1305 m | 29 | 61.177 km | 4.68 s |

*Le D+ affiché emploie le filtrage historique BRouter. Le D+ réellement utilisé dans l’énergie est enregistré séparément dans summary.json. Pour le corridor D817 + périphérique, le D+ affiché est la somme des trois parties, pas un filtrage global du tracé joint.

**Nombre de nœuds cartographiques avec un tag de feu dans les messages. Ce nombre n’est pas le nombre de feux rouges réellement rencontrés ni un temps observé d’attente. Le modèle applique actuellement une attente moyenne de 15 s.

Aucun péage ni chemin exclu n’est détecté dans ces sorties, selon les tags utilisés. Les temps de recherche incluent le démarrage de la JVM ; les tests sont bornés à 30 s dans le moteur et 40 s pour le processus. Le corridor mixte additionne trois lancements ; ce n’est pas la performance d’une requête unique.

## Ce que le test dit

Le choix utilisateur n’est pas reproduit automatiquement en configuration stricte : le moteur trouve 281,342 km et 13,090 L estimés, contre 295,337 km et 14,044 L pour le corridor D817 avec le raccordement gratuit de Toulouse. Le passage imposé par Masseube est estimé à 13,180 L. Cette hiérarchie appartient à un modèle provisoire, pas à une expérience réelle de consommation.

Le corridor sud avec tous les axes rapides gratuits permis arrive à 12,944 L, devant le passage par Masseube. Il contient environ 61,177 km de voies rapides/bretelles : il ne représente donc PAS simplement la D817 avec le périphérique. Une portion d’environ 44,770 km de voie rapide apparaît après Muret avant le raccordement vers Saint-Martory ; il faut vérifier si elle fait partie du trajet réel indiqué.

Le moteur libre ne passe pas par le centre de Masseube : son point le plus proche est à environ 19,7 km du centre retenu. Il passe à environ 14,4 km du point de Toulouse sud, 16,5 km de Saint-Martory et 0,5 km de Capvern. Ces distances sont calculées à partir des points de géométrie, pas des limites administratives.

Interdire tout motorway/trunk empêche aussi le raccordement gratuit de Toulouse et produit ici 59 feux cartographiés dans le corridor sud. Autoriser uniquement le raccordement réduit ce chiffre à 43 ; autoriser les axes rapides gratuits sur tout le corridor le réduit à 29. Cette différence est une explication concrète possible de la préférence empirique pour les grands axes fluides.

Pour comparer la D817 + périphérique à Masseube : environ +17,458 km, mais −408,492 m de D+ utilisé par le modèle. Sur le plat à 65 km/h, le modèle constant prévoit environ 3.137 L/100 km : les kilomètres supplémentaires représentent à titre indicatif environ 0,548 L. Le travail gravitationnel de 408 m à 1300 kg et au rendement supposé correspond à environ 0,512 L, sans pouvoir soustraire ce nombre directement au total puisqu’il interagit avec les descentes et les résistances. Les ralentissements, virages et raccordements estimés peuvent faire basculer un compromis aussi proche. Aucun coefficient n’a été changé pour favoriser une route.

## Témoin de durée

Un profil distinct minimise un coût statique de durée : somme(distance × 130/vitesse_km_h) + attentes_nœuds × 130/3,6. Il trouve 266.832 km, 2900 m de D+ affiché en 4.29 s de calcul. Son coût correspond à environ 3.60 h dans ce modèle statique.

Ce témoin ignore les ralentissements détaillés, le trafic et une partie de la dynamique des carrefours : il n’est pas un itinéraire Waze ni une garantie du temps réel minimal. Le temps exporté générique BRouter de ce profil standard ne doit pas être comparé au temps thermique : on utilise uniquement le coût statique défini. Aucune conversion de son énergie en litres n’a été faite. Le coût supplémentaire du temps reste à zéro dans toutes les recherches écologiques.

## Reconstruction avec périphérique

Trois calculs successifs : Valdurenque → point primaire (1.492140,43.557617) sans voie rapide ; ce point → (1.370333,43.511890) avec axes gratuits autorisés ; puis Saint-Martory, Capvern et Pau sans voie rapide. La partie intermédiaire comporte 15,265 km motorway/bretelles et 0,244 km de voie ordinaire. Les coordonnées de fin/début des parties coïncident exactement.

Le raccordement comprend la sortie du périphérique et des bretelles/portion de sortie vers Roques ; ce n’est pas une identification exacte par numéro A620, car les numéros de route ne sont pas présents dans les données RD5 employées. Les tronçons sont choisis sur la géométrie du corridor gratuit calculé, puis toutes les voies rapides sont interdites ailleurs.

Les points de passage et les requêtes séparées réinitialisent une partie de la dynamique. Ils peuvent compter des relances qui n’existent pas dans le trajet réel et changent l’état aux raccordements. À 65 km/h, la seule énergie cinétique d’une relance depuis zéro représente environ 0,021 L dans ce modèle, hors autres interactions. Les écarts faibles entre routes ne sont pas une preuve robuste de leur classement réel.

## Limites à garder visibles

- Paramètres véhicule et rendement constant non calibrés sur ce trajet ni sur un plein mesuré de la 306.
- Géométrie exacte de la D817 non imposée entre les villes : le moteur peut choisir des petites variantes. Une trace GPS ou des points de passage sur les bons carrefours sont nécessaires pour reproduire le parcours réel.
- Les feux ne sont pas des feux rouges observés. L’heure de nuit, la circulation et les phases des feux ne sont pas modélisées.
- Le filtrage altimétrique reste local à chaque lien et le D+ simulé demeure supérieur au D+ affiché.
- Quelques stops directionnels apparaissent potentiellement dans le sens opposé des tags du lien. La direction des stops n’est pas encore filtrée par le profil ; ces cas doivent être vérifiés. Ils ne justifient pas d’ajuster arbitrairement la consommation.
- La recherche et la reconstruction du moteur sont approximatives : on ne garantit pas l’optimum global.
- Les numéros D/N et la largeur effective des routes ne sont pas identifiés par ces données.

## Reproduire

L’archive inclut le moteur et ses sources complètes, les profils, les scripts, les requêtes, les sorties GeoJSON et les journaux. Les deux tuiles RD5 sont celles du benchmark précédent (URLs et SHA256 dans baseline/benchmark-summary.json) et ne sont pas incluses. Après téléchargement dans benchmark-data : compiler avec `bash build-prototype.sh`, puis `python3 benchmark-valdurenque.py`. Aucune API de routage externe n’est utilisée.

![Comparaison des tracés](benchmark-valdurenque-results/carte-comparaison.png)

## Repères géographiques

Coordonnées approximatives de villes issues des pages publiques [Valdurenque](https://fr.wikipedia.org/wiki/Valdurenque), [Saint-Martory](https://fr.wikipedia.org/wiki/Saint-Martory), [Capvern](https://fr.wikipedia.org/wiki/Capvern), [Masseube](https://fr.wikipedia.org/wiki/Masseube). Le point de Toulouse sud est un point de corridor près du Palays, pas une adresse utilisateur. La [DREAL décrit la section A620 Rangueil–Lespinet du périphérique sud](https://www.occitanie.developpement-durable.gouv.fr/fiche-technique-a620-section-rangueil-lespinet-a24227.html). Les données de trafic de cette page ne sont pas utilisées dans les calculs.

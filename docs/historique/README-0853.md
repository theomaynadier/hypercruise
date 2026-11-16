# Hypercruise 0.8.53

Android fr.hypercruise.app — versionCode 62. Certificat de signature conservé.

## Corrections

1. Le cap du recalcul vient du déplacement GPS réel ou d’un cap de déplacement Android suffisamment fiable, indépendamment de la direction dessinée sur l’ancien tracé. Les mesures imprécises, anciennes ou incohérentes sont écartées ; le dernier cap fiable expire au bout de 15 secondes. Le rapprochement au tracé tient compte du sens de déplacement. La conversion du cap dans le moteur utilise la latitude correcte. Les départs opposés sont pénalisés dans la recherche ; un demi-tour nécessaire reste possible. Cette pénalité ne gonfle pas artificiellement les litres ou le temps annoncé.
2. Les préférences de confort s’appliquent désormais aussi au mode Rapide. Desserte, zones de rencontre, mauvais revêtement et voies uniques à double sens sont davantage pénalisés. Les petites routes praticables restent accessibles, avec une pénalité réduite lorsque les données renseignent deux voies ou une limitation adaptée. Une route absente de la catégorie visuelle des grands axes peut donc être proposée. Les raccordements aux adresses restent possibles ; les chemins impropres restent exclus.
3. Le jaune/orange est réservé aux vitesses mesurées entre 35 % inclus et 50 % exclus de la vitesse fluide. En dessous de 35 %, ou en cas de fermeture, le trafic est rouge. Si la source ne précise pas l’intensité et fournit seulement une catégorie, seuls les bouchons sont affichés. Les vitesses brutes restent conservées pour les estimations : il s’agit d’un filtrage visuel.

Le centre bleu de l’itinéraire reste visible, avec la couleur du trafic sur ses bords. La caméra libre reste indépendante des mises à jour GPS ; le bouton de recentrage réactive le suivi.

Les profils routiers sont actualisés à l’installation dans un nouveau répertoire de politique. Les anciens résultats sont invalidés en conservant les adresses. Une seule nouvelle tentative de calcul de référence, bornée à 18 secondes, est autorisée si le premier court calcul expire. Les recherches de corridors globaux précèdent les fenêtres locales afin de préserver les possibilités de compromis mixtes. Aucun plafond de durée de trajet ni doublon de géométrie selon la vitesse n’est réintroduit.

## Vérifications

Tests automatisés : cap GPS et incertitude, arrêt, ancienneté, cap contradictoire avec le tracé, sens opposé, transmission effective au recalcul ; préférences routières BRF et accès ; seuils visuels de trafic et fermetures ; absence des anciens plafonds et doublons ; nouvelle tentative bornée et priorité des corridors globaux. Les tests natifs sur cartes RD5 réelles vérifient le départ dans les deux sens sur deux routes à double sens. Les politiques et la construction du modèle par réflexion sont vérifiées avant et après R8.

Tests navigateur sur les fichiers extraits de l’APK : rendu MapLibre du centre bleu et des bords colorés, actualisation du trafic, sélection, navigation inclinée, activation/désactivation et rechargement du style ; caméra libre avec déplacement, zoom, gestes tactiles, GPS continu et recentrage explicite. Les réponses Android sont simulées pour les tests d’interface. Le calcul natif utilise séparément le moteur Java de production et des cartes réelles dont CRC, version et SHA-256 ont été vérifiés.

Les recherches disposent d’un budget de calcul : certaines variantes peuvent expirer et seules les routes complètes trouvées sont affichées. Cela ne garantit pas l’optimum global. Les coûts, consommations et temps restent des estimations. La qualité des données cartographiques conditionne le repérage des rues étroites et de leur revêtement.

APK signé avec le certificat existant, ressources et intégrité vérifiées. Installation sur téléphone et essai GPS en voiture non réalisés ici.

La sauvegarde conserve sources, tests et preuves textuelles. Elle exclut les cartes RD5, les SDK, les dépendances installées, les captures de test et les secrets de signature. Réutiliser localement la clé privée existante pour compiler une mise à jour compatible.

## Pau–Brive : contrôle natif de cette reconstruction

Budget observé : 84.3 s. Plusieurs variantes ont expiré ; tableau limité aux résultats complets trouvés.

| Choix | Distance | Temps estimé | Autoroute | Autres routes | Coût estimé |
|---|---:|---:|---:|---:|---:|
| Éco | 339.7 km | 5 h 53 | 10.2 km | 329.5 km | 28.86 € |
| Compromis | 400.4 km | 5 h 6 | 275.7 km | 124.8 km | 63.04 € |
| Rapide | 395.1 km | 3 h 42 | 383.8 km | 11.3 km | 76.67 € |

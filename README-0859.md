# Hypercruise 0.8.59 — couverture nationale des alertes approximatives

Les 116 emplacements non raccordés de la version précédente concernent les péages. Ils ne sont pas des emplacements de radars exclus. Les tarifs et leur couverture restent ceux de la version 0.8.58.

## Modification

Le rapprochement des emplacements publiés avec le tracé accepte maintenant une distance latérale maximale de 250 m, contre 30 m auparavant. Le filtre géographique est élargi dans les deux axes, y compris pour les coordonnées négatives et les territoires ultramarins présents dans la source. Les segments géométriques très longs ne sont plus ignorés à cause du nombre de cellules à examiner.

L’alerte indique « Localisation approximative » lorsque l’emplacement est à plus de 30 m du tracé, ou lorsque l’arrondi numérique des coordonnées publiées dépasse cette valeur. Les décimales de la source servent uniquement à signaler une précision possiblement faible : elles ne constituent pas une garantie d’exactitude du relevé. Certaines coordonnées sont particulièrement peu détaillées ; la tolérance reste plafonnée à 250 m pour éviter des alertes à plusieurs kilomètres d’une route.

Le choix correspond à un avertissement de proximité. Une route parallèle ou superposée peut donc déclencher l’alerte approximative. Le texte ne certifie ni le sens du contrôle ni que l’appareil se trouve sur la chaussée suivie. Aucun emplacement supplémentaire n’est inventé.

Les zones restent étendues : base de 4 km sur autoroute, 2 km sur les autres routes et 500 m en secteur résidentiel connu, arrondi des limites et fusion des zones proches. La distance affichée concerne le début ou la fin de la zone et non l’appareil. Les conditions de qualité GPS restent strictes ; l’élargissement concerne les emplacements publiés, pas le GPS du conducteur.

## Étendue de la source

Publication ministérielle du 30 décembre 2025, 3 309 enregistrements conservés. Répartition par grandes enveloppes géographiques :

| Territoire | Enregistrements |
|---|---:|
| Métropole, Corse comprise | 3 206 |
| Guadeloupe | 30 |
| Martinique | 41 |
| Guyane | 8 |
| Réunion | 24 |

21 des points métropolitains se trouvent dans l’enveloppe de la Corse. La publication importée ne comporte aucun point à Mayotte. L’absence de point ne signifie pas l’absence de contrôle.

Il n’y a aucun filtre limitant les alertes à quelques régions métropolitaines. Tous les points de la source peuvent produire une zone. Cela ne prouve pas l’exhaustivité des radars actuellement en service, et ne couvre pas tous les contrôles mobiles ou les installations plus récentes que la publication.

Source et licence : https://www.data.gouv.fr/datasets/liste-des-radars-fixes-en-france — Ministère de l’Intérieur, Licence Ouverte 2.0. La recherche de publication plus récente n’a pas permis de remplacer cette édition. La carte officielle consultable est https://radars.securite-routiere.gouv.fr/.

## Validation

- Les 3 309 enregistrements ont chacun été essayés avec un tracé synthétique décalé de 120 m : tous produisent une zone. Ce test valide le rapprochement spatial, pas l’état réel des routes ou l’exhaustivité des radars.
- Vérification des distances 0, 29, 31, 120, 249, 251 et 600 m dans sept localisations couvrant le nord, le sud, la Corse et les quatre territoires ultramarins présents.
- Vérification des coordonnées arrondies, des longues géométries, des caches, de l’absence d’alerte sans point source, des positions GPS périmées ou hors trajet.
- Essais navigateur sur les ressources de l’APK à 360 × 640 et 393 × 852 : mention approximative, distance restante, option d’activation, détails des péages et régressions du compteur, de la caméra et du trafic. Les réponses Android de ces essais sont simulées à partir de trajets capturés.

APK signé avec le certificat existant : paquet `fr.hypercruise.app`, version 0.8.59, code 68. Aucun essai réel sur téléphone ou en circulation effectué. Aucun secret de signature ni capture de test dans la sauvegarde.

# Hypercruise 0.8.57

## Directions cohérentes
Les consignes de virage ordinaires sont maintenant classées à partir de l’angle fourni par le moteur. À défaut, notamment pour un trajet enregistré avant cette version, l’application mesure la géométrie à proximité de l’intersection.

- Moins de 18° : continuer tout droit.
- De 18° à moins de 45° : légèrement à gauche ou à droite.
- De 45° à moins de 125° : tourner à gauche ou à droite.
- De 125° à moins de 165° : franchement à gauche ou à droite.
- À partir de 165° : demi-tour.

Les bifurcations, sorties, insertions et ronds-points conservent leurs indications propres : une bifurcation à faible angle peut nécessiter un choix de voie. Le texte, l’icône du bandeau et la voix utilisent la même catégorie. Les flèches blanches sur la carte ne signalent plus un virage ordinaire devenu « tout droit ». Les seuils sont des heuristiques et restent à vérifier sur route, notamment dans les intersections complexes.

## Cercle de vitesse
Un anneau fin entoure le compteur, avec des chiffres sombres et une indication compacte « Conseil » en Éco et Compromis.

- Vert : vitesse inférieure ou égale au conseil du mode, sans dépasser la limite cartographiée.
- Orange : conseil dépassé ou limitation dépassée de 5 km/h au maximum. Le dépassement de la limite est explicitement indiqué.
- Rouge : vitesse strictement supérieure à la limite cartographiée + 5 km/h.

En Rapide, le seuil vert correspond à la limitation stricte. Sur une route limitée à 130 km/h, les conseils sont 110 en Éco, 120 en Compromis et 130 en Rapide. À 135 km/h l’anneau est orange ; au-delà il est rouge. Ce seuil de couleur ne constitue pas une tolérance autorisée.

Le conseil Compromis est intermédiaire entre Éco et Rapide, arrondi par pas de 5 km/h. Le mode Éco respecte aussi les plafonds de confort connus des rues étroites, revêtements dégradés et ronds-points. Ces conseils d’affichage sont indicatifs : ils ne recalculent pas les prévisions de durée et de consommation du trajet.

Le compteur redevient neutre si la limitation exploitable manque, si le GPS est trop ancien ou imprécis, ou si la position ne correspond pas suffisamment à la route. Les limitations sont issues des données cartographiques ; la signalisation réelle fait référence.

## Validation
Tests automatisés de la classification des angles, des anciennes géométries, des voix et des consignes, des conseils par mode et des limites exactes de couleur. Tests dans le navigateur sur les ressources de l’APK, avec intégrité imposée, sur écrans de 393 × 852 et 360 × 640. Régression de la caméra libre, du trafic et du recalcul volontaire. Réponses du moteur Android simulées avec des trajets capturés pour les essais navigateur.

APK signé avec le certificat existant, paquet fr.hypercruise.app, code de version 66. Essai réel sur téléphone et validation en circulation non effectués. Aucun secret de signature ni capture de test n’est inclus dans la sauvegarde.

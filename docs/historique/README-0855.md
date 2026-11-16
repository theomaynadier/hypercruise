# Hypercruise 0.8.55 — flèches minimalistes

Android fr.hypercruise.app, versionCode 64. Certificat de signature conservé.

Les indications sur le tracé sont redessinées en un trait blanc de 2,8 pixels CSS, avec pointe ouverte, terminaisons et coudes arrondis. Les pointes triangulaires pleines et le cerclage bleu foncé sont supprimés. Le corps des flèches est plus court.

Au maximum deux indications sont visibles, davantage espacées. En navigation rapprochée, seul le trait blanc est dessiné. À fort dézoom, un support du même bleu que l’itinéraire maintient le contraste du repère ; il disparaît progressivement lorsqu’on zoome. La pointe garde une taille stable à l’écran.

Les indications suivent toujours les virages, la rotation, l’inclinaison 3D, la progression et le nouveau tracé après recalcul. Elles laissent passer les gestes de carte et s’effacent à l’arrivée ou à l’arrêt de la navigation.

Modification de présentation uniquement : moteur, trajets sauvegardés, estimations et seuils de trafic conservés.

## Vérification

Tests de géométrie et de direction, absence de pointe fermée, coude arrondi, espacement, taille stable, sortie d’écran, arrivée et portion droite. Rendu MapLibre/SVG aux zooms 6, 8, 12, 14, 16 et 17, avec rotation et perspective 3D ; vérification des pixels blancs, du trait fin sans remplissage et de l’absence de contour en vue rapprochée. Rechargement du style, arrêt et nouveau tracé vérifiés.

Vérifications sur les fichiers extraits de l’APK signé : rendu minimaliste et navigation réelle de l’interface avec GPS simulé, caméra libre, gestes et recentrage. APK signé et intégrité des ressources contrôlée. Installation sur téléphone et essai en voiture non réalisés ici.

Sauvegarde des sources et tests sans SDK, cartes, dépendances installées, captures de test ou secrets de signature. La clé privée existante reste nécessaire pour compiler une mise à jour compatible.

# Hypercruise 0.8.56 — flèche de manœuvre pleine

APK Android fr.hypercruise.app, versionCode 65. Même certificat de signature.

La référence visuelle fournie est reprise sous forme d’une flèche blanche pleine et large : corps continu de 7 pixels CSS, pointe intégrée compacte et liseré sombre fin de 1,1 pixel. Le corps, la pointe et leur contour forment un seul polygone, sans raccord visible entre la tige et la tête. Les angles du tracé sont adoucis et le départ de la flèche est arrondi.

Une seule manœuvre est mise en évidence à la fois. La flèche suit la géométrie réelle de l’itinéraire projetée sur la carte, avec rotation et perspective 3D. Sa pointe garde une taille fixe à l’écran. Lorsque le tracé devient trop petit au dézoom, une pointe pleine compacte conserve l’indication.

Sur un rond-point, la portion de sortie est repérée à partir de la courbure du tracé et la flèche couvre la fin de l’anneau puis la sortie. Cette analyse est une aide d’affichage ; elle ne modifie ni la géométrie de l’itinéraire, ni les instructions, ni le numéro de sortie annoncé.

La flèche suit l’avancement et les recalculs, disparaît à l’arrivée et à l’arrêt de la navigation, et laisse passer les gestes de carte. Moteur de routage, estimations et trafic conservés.

## Vérifications

- Tests de forme pleine, largeur, sens, manœuvre unique, pointe compacte et taille stable à quatre échelles ; positions hors écran, arrivée et rond-point à plusieurs sorties.
- Rendu MapLibre/SVG aux zooms 6, 8, 12, 14, 16 et 17, inclinaison 3D, rotation, pixels blancs, polygone fermé et liseré fin. Rechargement du style, arrêt et nouveau tracé vérifiés. Inspection du rendu sur virage et rond-point.
- Tests sur les fichiers extraits de l’APK signé : création effective de la flèche en navigation, caméra libre, déplacement, zoom, rotation et inclinaison tactiles, mises à jour GPS et recentrage explicite.
- Signature existante et contrôles d’intégrité vérifiés.

Les tests d’interface simulent les réponses Android et le GPS. L’installation sur téléphone et l’essai en voiture restent à réaliser. Les captures de test restent internes.

Sauvegarde des sources et tests sans SDK, cartes, dépendances installées, sorties de compilation, captures ni secrets de signature. Réutiliser localement la clé privée existante pour reconstruire une mise à jour compatible.

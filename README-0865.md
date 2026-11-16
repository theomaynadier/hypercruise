# Hypercruise 0.8.65 — nuit, tunnels, limitations et alertes radar

Version Android 74, 24 octobre 2026. Mise à jour signée avec le certificat habituel.

## Affichage

Les Paramètres proposent **Jour permanent**, **Nuit permanente** et **Cycle jour/nuit**. Le cycle repose sur la position du soleil, calculée localement en fonction de la date, de la latitude et de la longitude ; il n’utilise pas une plage horaire fixe. La position GPS est privilégiée, puis le départ du trajet et la position initiale de la carte lorsque le GPS n’est pas disponible. Ce calcul est approximatif et ne mesure pas la luminosité réelle, la météo ni le relief masquant le soleil.

Le mode nuit recolore les panneaux, champs, textes, boutons et le fond vectoriel. Le tracé sélectionné devient bleu clair, avec des routes secondaires et libellés adaptés au fond sombre. Le changement conserve la caméra, le tracé, les données et les règles de calcul. Les barres système Android suivent également le thème.

L’option **Mode nuit dans les tunnels**, activée par défaut, utilise les portions marquées `tunnel=yes` du trajet. Elle peut faire passer le mode Jour en nuit dans un tunnel. La sortie confirmée rétablit le thème applicable : jour si le mode Jour est choisi ou si le soleil est levé, nuit si le mode Nuit est choisi ou si le soleil est couché. Une perte de GPS dans un tunnel conserve la nuit jusqu’à une nouvelle position suffisamment fiable. Un tunnel absent des données ne peut pas être détecté automatiquement. L’option peut être désactivée pour garder le mode permanent choisi.

## Limitations de vitesse : corrections, sans promesse d’exhaustivité

- La lecture tient compte du sens de parcours natif `reversedirection` et des valeurs `maxspeed:forward` / `maxspeed:backward`, qui étaient auparavant écartées.
- Prise en compte des zones explicitement cartographiées à 20 ou 30, de certains codes français explicites, des unités et des vitesses par voie lorsqu’elles sont identiques.
- Les limites conditionnelles non résolues, variables, différentes selon la voie, absentes ou ambiguës restent inconnues. Les symboles génériques `urban` / `rural`, dont le pays n’est plus identifiable après décodage, ne sont pas transformés en limites légales supposées.
- Contrôles supplémentaires du cap, de la distance à la route et de l’incertitude GPS près d’un changement de limite. Le panneau peut disparaître momentanément plutôt qu’afficher une autre chaussée ou anticiper un changement.
- La limitation affichée reste indépendante de la vitesse conseillée Éco/Compromis et des hypothèses utilisées pour estimer le carburant.

**La demande d’une limitation ultra précise pour tous les tronçons français n’est pas satisfaite par une base exhaustive vérifiée.** Il n’existe pas de telle garantie dans les sources intégrées. Les cartes RD5 utilisent une représentation compressée d’OpenStreetMap et ne conservent pas toutes ses annotations ; elles peuvent aussi être anciennes. Les travaux, panneaux variables et changements locaux peuvent manquer.

Sur les deux captures de trajets de production utilisées pour l’audit, les valeurs disponibles couvrent environ 88,4 % de la distance Pau–Bayonne et 85,9 % de Valdurenque–Pau. Ces chiffres sont des mesures de présence des données, pas de leur exactitude sur le terrain. La nouvelle lecture ne change pas cette couverture sur ces deux captures ; les corrections des sens et des zones portent sur les cas où ces annotations sont présentes. Les détails figurent dans `tools/appearance-0865/speed-audit.json` et `speed-distance-audit.json`.

Les trajets en cache des versions précédentes sont invalidés pour recalculer les nouvelles métadonnées. Le départ et la destination sont conservés. Les limitations des panneaux sur place restent la référence.

## Ronds-points

Les instructions conservent maintenant le numéro de sortie fourni par le moteur. Le pictogramme circulaire minimaliste affiche ce numéro en son centre, y compris au-delà de quatre sorties. Le numéro représente la sortie à prendre, pas le nombre total de branches du rond-point. Si le moteur ne le fournit pas, aucun numéro n’est inventé. Les textes et annonces conservent le numéro de sortie disponible.

## Alertes radar sur la carte

L’intitulé devient **Zone radar**, avec un pictogramme radar minimaliste. Les bulles restent ancrées à la carte avant et pendant la navigation. Elles affichent la vitesse publiée lorsqu’une seule valeur est disponible dans la zone ; une zone fusionnant des vitesses différentes n’affiche pas une valeur unique trompeuse. Le détail précise que cette valeur est publiée, pas une limitation routière mesurée en direct. Elle ne remplace pas le panneau de limitation GPS du trajet.

**Les positions exactes des appareils ne sont pas affichées.** Les alertes restent fondées sur des zones élargies et quantifiées. La réglementation française relative aux aides à la conduite motive ce choix : [article R413-15](https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000006842204) et [décision du Conseil d’État du 6 mars 2013](https://www.legifrance.gouv.fr/ceta/id/CETATEXT000027149394/).

La base contient les **3 309 enregistrements de radars fixes publiés** déjà intégrés. Le catalogue officiel a été revérifié le 24 octobre 2026 : son dernier millésime disponible dans ce jeu de données reste décembre 2025. Il ne fournit pas tous les contrôles mobiles et ne garantit ni présence actuelle ni précision topographique parfaite de chaque appareil. Aucun emplacement manquant n’a été inventé.

## Vérification

- 103 contrôles unitaires passés sur les sources et sur les modules réellement extraits de l’APK : soleil, modes permanents, situations ultramarines et polaires, tunnels, sens et unités des limites, zones 20/30, ambiguïtés, cap, proximité des changements et numéros de sortie. Deux captures de parcours réels sont relues ; les comptes de carburant restent identiques.
- Tests mobiles Chromium sur l’APK : paramètres et persistance, cycle solaire, nuit en tunnel et maintien lors d’une perte GPS, retour au jour à la sortie, nuit permanente, couleur du fond et du tracé, conservation de la caméra, icône de sortie 5, bulle radar avec vitesse publiée. Le style vectoriel complet est utilisé ; les réponses du calcul natif sont simulées pour les tests d’interface.
- Non-régression du panneau dépliable, de son repli après calcul, des paramètres de trafic, de la caméra libre, des alertes, de l’arrivée automatique et du crédit unique du bilan.
- Tests existants des règles de navigation et des 3 309 enregistrements radar passés. Signature, manifeste et intégrité des 199 ressources de l’APK vérifiés. Aucun essai physique sur téléphone dans cette session.

## Sources

- [NOAA : calcul solaire et horizon de lever/coucher](https://www.gml.noaa.gov/grad/solcalc/calcdetails.html). L’implémentation utilise une approximation locale de la position solaire et un horizon de −0,833° ; elle ne prétend pas reproduire exactement le calculateur NOAA.
- [OpenStreetMap : restrictions conditionnelles et sens](https://wiki.openstreetmap.org/wiki/Conditional_restrictions). Les métadonnées embarquées proviennent du graphe BRouter/RD5 et de ses tables de décodage ; aucune collecte nationale exhaustive de panneaux n’est ajoutée.
- [Catalogue public : disponibilité des données de limitations](https://www.data.gouv.fr/suivi-de-publication/engagements-et-demandes?thematique=s%C3%A9curit%C3%A9+routi%C3%A8re).
- [Radars fixes : catalogue officiel](https://www.data.gouv.fr/datasets/liste-des-radars-fixes-en-france). Métadonnées de vérification conservées dans `tools/appearance-0865/radar-source-check.json`.

La sauvegarde exclut les clés de signature, les cartes téléchargées, les captures des tests et les documents tiers bruts. Compilation : `HYPER_SDK=/chemin/sdk bash build.sh`, avec les dépendances décrites dans `security/package-lock.json` et un certificat privé de signature.

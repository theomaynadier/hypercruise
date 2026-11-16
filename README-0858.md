# Hypercruise 0.8.58 — péages, portions gratuites et zones de danger

## Ce qui change

Les tarifs de classe 1 existants sont mieux raccordés aux gares physiques : 1 150 des 1 266 emplacements du référentiel sont maintenant raccordés, contre 835 auparavant. La base comprend 18 935 couples entrée/sortie tarifés, contre 18 883. Les correspondances ont été normalisées à partir des libellés publiés ; les tarifs en contradiction ou les correspondances ambiguës ne sont pas inventés.

Des paiements fixes ont été intégrés ou corrigés sur les systèmes ouverts APRR/AREA, l’Autoroute Blanche ATMB et la barrière de Rônai (A88). Les matrices ALIAE et ADELAC complètent les couples exploitables. Un franchissement natif ne peut plus cumuler par erreur la barrière principale et une bretelle voisine. Si les deux restent trop difficiles à distinguer, le coût est indiqué à confirmer.

Un bouton « Péages et portions gratuites » présente les paiements identifiés, leurs sources, leur total lorsqu’il est exploitable et les portions rapides du parcours. Il est accessible avant le départ et dans les options de navigation. Les paiements partiels ne sont pas présentés comme un total complet.

## Portions gratuites : utilisation et limites

Le moteur garde l’accès à toutes les portions d’autoroute et voies rapides sans péage de son graphe installé, y compris avec « éviter les péages ». L’option « éviter les autoroutes » reste distincte. Les kilomètres d’autoroute sans péage cartographié apparaissent dans les résultats et le détail des portions rapides.

Il ne s’agit pas d’un nouvel inventaire national exhaustif, certifié et géométrique des portions gratuites. La classification repose sur les données OSM du graphe BRouter installé. Les tentatives de récupération d’un nouvel extrait national Overpass n’ont pas abouti ; aucune donnée manquante n’a été fabriquée. Les portiques de flux libre fournis par le moteur sont désormais considérés comme des passages payants dans l’analyse du trajet, même lorsqu’il manque le marquage de la voie précédente.

## Zones de danger en navigation

La publication du ministère de l’Intérieur du 30 décembre 2025 a été importée : 3 309 enregistrements de radars fixes, incluant différents types de contrôle. Les coordonnées sont rapprochées du tracé du trajet pour construire des zones étendues. L’application affiche « Zone de danger · Contrôles possibles », puis une distance jusqu’au début ou jusqu’à la fin de la zone. Elle ne présente ni un point exact sur la carte ni un compte à rebours jusqu’à un appareil.

Les zones ont une longueur de base de 4 km sur autoroute, 2 km sur les autres routes et 500 m en secteur résidentiel connu, puis leurs limites sont arrondies et les zones qui se chevauchent sont fusionnées. Ces choix sont des paramètres de présentation, pas des périmètres officiellement publiés ou une certification réglementaire. La proximité du tracé est vérifiée à 30 m ; les routes parallèles ou superposées restent une source possible d’erreur.

L’alerte disparaît à la sortie de la zone, à l’arrivée, à l’arrêt de la navigation, hors du tracé, si le GPS est trop ancien ou imprécis, ou lorsque l’option est désactivée. La préférence est conservée. Tout fonctionne localement, sans appel à une base de radars pendant le trajet.

La base publique utilisée ne fournit pas le sens de contrôle et n’est pas un recensement de tous les contrôles mobiles. Une alerte peut donc concerner l’autre sens ou ne pas signaler un contrôle récent. La vitesse indiquée dans cette base ne remplace pas la limitation utilisée par le compteur.

## Ce qui reste incomplet

La demande de connaître exactement tous les tarifs de chaque tronçon français n’est pas entièrement satisfaite. Les 116 emplacements encore non raccordés sont listés dans `tools/tolls/audit-0858.json`. Ce nombre n’est pas un taux de couverture des trajets : une gare raccordée ne garantit pas que tous ses couples et toutes les interconnexions sont exploitables.

Les tarifs horaires A86/A355 sont conservés parmi les sources, mais ne sont pas calculés automatiquement sans une règle vérifiée de sélection de la plage et du passage. Des configurations de flux libre A13/A14/A79 et certaines interconnexions peuvent encore afficher « péages à confirmer ». Les classes autres que 1 ne sont pas tarifées automatiquement. Les abonnements, remises, tarifs spéciaux et modifications postérieures aux publications ne sont pas couverts. Un tarif inconnu reste inconnu, jamais zéro.

## Sources

- Ministère de l’Intérieur, radars fixes, Licence Ouverte 2.0 : https://www.data.gouv.fr/datasets/liste-des-radars-fixes-en-france
- Avertisseurs et zones de danger : https://www.securite-routiere.gouv.fr/radars/radars-et-sanctions/avertisseurs-de-controle-radar
- Gares de péage : https://www.data.gouv.fr/datasets/gares-de-peage-du-reseau-routier-national-concede
- VINCI, tarifs publiés : https://www.vinci-autoroutes.com/fr/conseils/autoroute-mode-demploi/tarifs-peage-vinci-autoroutes/
- APRR/AREA : https://voyage.aprr.fr/tarifs-de-peage
- Systèmes ouverts APRR/AREA 2026 : https://voyage.aprr.fr/sites/default/files/2026-02/2026-%20Syst%C3%A8mes%20Ouverts%20APRR-AREA.pdf
- ATMB, tarifs véhicules légers applicables au 1er février 2026 : https://www.atmb.com/telepeage-tarifs/tarifs-peage-autoroute-blanche-a40-vehicules-legers/
- ADELAC : https://www.a41-adelac.com/sites/adelac/files/2026-02/TARIFS_2026.pdf
- ALIAE : https://www.aliae.com/files/live/sites/aliae/files/Documents/TARIFS_ALIAE-2026.pdf
- Sanef : https://www.autoroutes.sanef.com/fr/tarifs-peage
- Arrêté du 28 janvier 2026 pour les réseaux indépendants : https://www.legifrance.gouv.fr/jorf/id/JORFTEXT000053417592

Les fichiers sources, leur provenance, les empreintes et les scripts d’import sont dans la sauvegarde. Les anciennes fonctions de calcul de carburant, de compromis, de caméra libre, de trafic et de guidage gradué restent présentes.

## Vérification

Tests automatisés sur les données importées, les zones et leur fusion, les états GPS, les paiements proches d’une bretelle, les sources et les tarifs déjà vérifiés (Pau–Bayonne, Pau–Langon, Valdurenque–Pau, Cofiroute, Lyon–Grenoble, Millau et portions rapides gratuites). Tests dans le navigateur sur les ressources intégrées à l’APK, avec intégrité imposée, à 360 × 640 et 393 × 852 : ouverture des détails, alerte en navigation, désactivation, GPS périmé/hors tracé, régressions de caméra libre, compteur et trafic. Les réponses Android sont simulées à partir de trajets capturés dans ces essais navigateur.

APK signé avec le certificat existant, paquet `fr.hypercruise.app`, version 0.8.58, code 67. Aucun essai réel sur téléphone ou en circulation n’a été effectué. La sauvegarde ne contient aucun secret de signature ni capture de test.

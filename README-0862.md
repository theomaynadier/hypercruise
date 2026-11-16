# Hypercruise 0.8.62 — raccordements de péages

Version Android 71, 23 octobre 2026. Mise à jour signée avec le même certificat que la version 0.8.61.

Cette version poursuit le contrôle national des portions payantes. Elle contient **20 021 couples entrée/sortie de classe 1**, **2 724 points physiques de détection** et 631 identifiants tarifaires. Plusieurs points représentent les différentes voies d’une même gare : ce ne sont pas 2 724 péages distincts. Les forfaits ouverts, zones et horaires complètent les couples entrée/sortie.

## Corrections

- **A150 / A29 : ticket commun ALBEA–SAPN.** Bouville était traité comme un forfait isolé, laissant la sortie d’A29 non tarifée. Les cinq tarifs publiés sont intégrés dans les deux sens : Yvetot 4,20 €, Fécamp 6,10 €, Bolbec 7,70 €, Saint-Romain 7,90 €, Épretot/Le Havre 9,90 €. Le tarif commun remplace l’addition de forfaits ; Bouville seul ne suffit plus à prétendre connaître tout le coût.
- **A355 : gare latérale et barrière principale distinctes.** Les deux emplacements utilisent chacun leur propre grille horaire publiée. Une semaine complète de créneaux est testée pour les deux installations.
- **Reims :** localisation de voies supplémentaires à Reims Ouest et Reims Nord et raccordement à la matrice Sanef de l’A4.
- **Tarare :** distinction des péages ouverts (1,80 €) et fermés, avec maintien des prix des tickets du système fermé.
- **Ollioules :** ajout des deux voies et du forfait de 0,90 € publié dans les tarifs Escota.
- **Mont-de-Marsan et Saint-Romain-de-Colbosc :** correspondances explicites des voies manquantes.
- **Normandie et Chambéry :** deuxième passage sur les portiques sans référence d’autoroute dans OSM : Chambéry Nord, Dozulé, Bourneville et Quetteville. La barrière de Quetteville est raccordée au point tarifaire de La Rivière-Saint-Sauveur ; Pont-l’Évêque désigne l’échangeur A13.
- **Deux anciens points “Plateau A16” mis à l’écart :** leur région et leur route contredisaient la gare tarifaire normande à laquelle ils avaient été associés. Ils sont conservés dans l’audit, mais ne peuvent plus facturer le prix d’une autre région. Les deux voies réellement localisées au Plateau sur A29 sont ajoutées avec le tarif publié de 0,50 €.
- **Détection des passages :** un point OSM actuel exactement sur une section payante peut être reconnu même si son tag de péage manque dans la réponse native et que d’autres gares portent ce tag sur le trajet. Un passage inconnu conserve le statut « à confirmer ».

## Validation

- 4 139 contrôles ciblés passés sur les sources et les modules transformés extraits de l’APK : cinq tickets ALBEA dans les deux sens, absence de double facturation, 24 nouvelles correspondances physiques, deux grilles horaires A355 sans trou ni chevauchement, tarifs de trajets réels et protection contre les gares inconnues.
- Les 2 943 contrôles de la version précédente et 87 contrôles de provenance/non-régression passent aussi sur les fichiers de l’APK.
- Moteur natif Java testé avec les cartes routières actuelles : Pau rue Ronsard–Biarritz conserve trois géométries distinctes, avec péages 0 €, 5,20 € et 10,90 €. Tests sans péage et en ville passés. Résultats identiques avec les modules extraits de l’APK.
- Comparaison, navigation, caméra libre, vitesse, trafic, flèches et zones de danger vérifiés en navigateur mobile, avec réponses natives simulées pour ces tests d’interface.
- Signature, version 0.8.62/code 71 et intégrité des 198 ressources de l’APK vérifiées. Aucun essai physique sur téléphone dans cette session.

## Portée et limites

Les 16 voies non résolues de l’audit précédent ont reçu une correspondance explicite ; huit portiques supplémentaires ont été intégrés après recherche des points sans référence d’autoroute. Cela ne prouve pas l’exhaustivité de tous les péages français. Le relevé géographique OSM couvre aussi les pays voisins, ainsi que des entrées de parking ou de sites : son nombre total ne constitue pas un nombre de gares d’autoroute françaises.

Les tarifs concernent la classe 1, hors abonnements, remises et offres spécifiques. Les tunnels internationaux utilisent les tarifs du côté français. Les heures de passage et le carburant restent estimés. Un couple non vérifié, une gare inconnue ou une portion payante sans tarif reste « à confirmer », jamais implicitement gratuite.

Les noms des cas de test désignent des adresses : le moteur peut choisir une sortie plus tôt et continuer gratuitement. Par exemple, le test vers Bolbec emprunte la sortie Fécamp et le test vers Le Havre celle de Saint-Romain ; leurs prix attendus correspondent au tracé réellement obtenu, pas au nom de la ville. La réponse publique Pau–Langon reste incomplète dans ses tags de péage et ne sert pas de preuve tarifaire ; le trajet natif précédemment capturé passe les contrôles.

## Sources et reproductibilité

- [ALBEA : grille 2026 du ticket commun Bouville/A29](https://www.a150-albea.fr/wp-content/uploads/2026/01/tarifs-peage-2026-albea.pdf).
- [ALBEA : fonctionnement de l’interconnexion avec SAPN](https://www.a150-albea.fr/les-points-dinterets/peage/).
- [Sanef : tarifs 2026](https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-Sanef.pdf).
- [SAPN : tarifs 2026](https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-SAPN.pdf).
- [Vinci : grilles ASF, Escota et Arcos](https://www.vinci-autoroutes.com/fr/conseils/autoroute-mode-demploi/tarifs-peage-vinci-autoroutes/).
- Les références complètes et empreintes des 24 sources tarifaires figurent dans `app/assets/toll-data.js`. Les recherches antérieures sont détaillées dans `README-0861.md` et `tools/tolls/national-0861/source-research.json`.

Le dossier `tools/tolls/national-0862/` contient le jeu 0.8.61 de départ, les modifications reproductibles, les voies raccordées, les points écartés, les résultats de recherche et les réponses routières de test. Exécuter `python3 tools/tolls/national-0862/build_data.py` reconstruit le fichier tarifaire sans dépendre des documents tiers bruts.

La sauvegarde exclut les clés de signature, les cartes téléchargées, les captures d’écran et les documents tiers bruts. Compilation Android : `HYPER_SDK=/chemin/sdk bash build.sh` ; les dépendances de protection JavaScript sont décrites dans `security/package-lock.json`. Une signature avec le certificat privé habituel est nécessaire pour une mise à jour par-dessus cette version.

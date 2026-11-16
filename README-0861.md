# Hypercruise 0.8.61 — péages France

Version Android 70, 23 octobre 2026. Mise à jour signée avec le certificat habituel.

La base contient désormais **20 016 couples entrée/sortie classe 1**, contre 18 935 précédemment, et **2 702 points de détection de voies**, correspondant à 630 identifiants tarifaires. Ces nombres ne désignent pas autant de péages distincts : plusieurs voies desservent la même gare. Les tarifs de barrières ouvertes, de zones et de tunnels s’ajoutent aux couples entrée/sortie.

Les recherches ont porté sur les principaux groupes et les exploitants indépendants à l’échelle de la France métropolitaine et de la Corse : Vinci (ASF, Escota, Cofiroute, Arcour, Arcos), APRR/AREA, Sanef/SAPN, ALIAE, A’LIENOR, ALIS, ALICORNE, ALBEA, Atlandes, ATMB, ADELAC, SFTRF, Millau, Normandie/Tancarville, Prado, Lyon Nord, pont de Ré et tunnels. Les pages officielles A69/A412 ont également été recherchées ; une grille annoncée ou provisoire n’est pas traitée comme un péage ouvert à la circulation.

## Corrections concrètes

- Escota : import de la matrice complète de classe 1, distinction des barrières principales et des bretelles, correction de Capitou/Mandelieu, La Barque et Antibes. Les tickets via A52 restent distingués des parcours via A50.
- A79 : regroupement des portiques d’une même zone selon le tarif de transit publié, sans additionner deux fois les passages.
- A4 et Normandie : tarification des successions de barrières et portiques selon les matrices du réseau.
- A355, A14 et Duplex A86 : tarif selon le jour et l’heure estimée du passage, en heure de Paris. Jours fériés et horaires spécifiques pris en compte.
- A63, A88, A41/ADELAC, péages urbains et tunnels : compléments tarifaires et corrections de correspondance physique.
- Pont de Ré : saisonnalité, paiement à l’entrée sur l’île et retour gratuit. Millau : saisonnalité conservée.
- Puymorens : 7,80 € classe 1 confirmé par l’arrêté officiel 2026 ; Maurice-Lemaire : 6,80 €.
- Les points physiques ont été croisés avec l’inventaire ministériel et un relevé national OpenStreetMap de 2 818 barrières/portiques. Les données OSM localisent les points ; les montants proviennent des exploitants et des textes officiels.
- Une gare non reconnue, un couple inconnu ou une section payante sans tarif reste « à confirmer ». Aucun tarif au kilomètre inventé, aucun zéro supposé.
- Le cache de calcul est renouvelé pour éviter de réutiliser les anciens montants. Le texte d’aide a aussi été aligné sur la sélection actuelle des variantes sans les anciens plafonds de détour.

## Validation

- 2 943 contrôles dans `tests/france-tariffs-0861.cjs`, passés sur les sources et les modules transformés extraits de l’APK : 31 géométries réelles issues du graphe routier public, comparaison de 815 lignes AREA, semaine complète des horaires A355 et A86, A14, saisonnalité et sens de perception du pont de Ré, garde contre les prix manquants.
- 85 contrôles de provenance et de non-régression sur les anciens trajets : Pau–Langon, Marseille–Nice, Paris–Rouen, Cofiroute, Lyon–Grenoble, Millau, ponts, etc.
- Moteur natif Java : Pau rue Ronsard–Biarritz conserve trois tracés distincts avec péages 0 €, 5,20 € et 10,90 €. Tests sans péage et en ville passés.
- Comparaison, navigation, caméra libre, flèches, vitesse, trafic et zones de danger vérifiés en navigateur mobile avec réponses natives simulées. Le moteur de calcul natif est testé séparément.
- Signature et manifeste vérifiés ; contrôle Android de l’intégrité des 198 ressources embarquées passé. Pas d’essai physique sur téléphone dans cette session.

## Limites documentées

L’objectif national est couvert par un ensemble de sources officielles et des essais répartis en France ; **cela ne prouve pas une exhaustivité de tous les trajets possibles**. Les tarifs intégrés sont ceux de la classe 1, hors abonnements et réductions spécifiques. Les tunnels internationaux utilisent le tarif du côté français. L’heure de passage et le carburant restent estimés. Certains trajets publics de test incomplets ou avec demi-tour au péage restent volontairement non chiffrés. Seize nœuds OSM portant une référence routière n’ont pas reçu de correspondance directe supplémentaire ; plusieurs sont des voies d’une gare déjà connue, et ils restent recensés dans l’audit géométrique. Une gare inconnue rencontrée par le moteur fait afficher un coût à confirmer.

Les sources complètes, empreintes, tarifs normalisés, scripts et résultats figurent dans la sauvegarde. Les documents tiers bruts et les secrets de signature en sont exclus. Les cartes routières téléchargées ne sont pas incluses. Pour reproduire l’import national, télécharger les documents aux URL de `source-research.json` et des sources ci-dessous, puis exécuter les scripts de `tools/tolls/national-0861/`. Le projet Android se compile avec `HYPER_SDK=/chemin/sdk bash build.sh` ; un certificat de signature privé est nécessaire pour une mise à jour installable par-dessus cette version.

## Sources tarifaires intégrées

- [Tarifs_ASF.txt](https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-asf/Tarifs_ASF.txt)
- [Tarifs_ESCOTA.txt](https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Escota/Tarifs_ESCOTA.txt)
- [Tarifs_Cofiroute_Arcour.txt](https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Cofiroute/Tarifs_Cofiroute_Arcour.txt)
- [APRR.pdf](https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_APRR.pdf)
- [AREA.pdf](https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_AREA.pdf)
- [SANEF.pdf](https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-Sanef.pdf)
- [SAPN.pdf](https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-SAPN.pdf)
- [JO-independent-2026.pdf](https://www.a63-atlandes.fr/wp-content/uploads/2026/01/joe_20260130_0025_0037.pdf)
- [Tarifs_A86.txt](https://public-content.vinci-autoroutes.com/PDF/Tarifs-Duplex-A86/Tarifs_A86.txt)
- [Tarifs_Arcos.txt](https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Arcos/Tarifs_Arcos.txt)
- [APRR-open.pdf](https://voyage.aprr.fr/sites/default/files/2026-02/2026-%20Syst%C3%A8mes%20Ouverts%20APRR-AREA.pdf)
- [ALIAE.pdf](https://www.aliae.com/files/live/sites/aliae/files/Documents/TARIFS_ALIAE-2026.pdf)
- [ADELAC.pdf](https://www.a41-adelac.com/sites/adelac/files/2026-02/TARIFS_2026.pdf)
- [ATMB-2026](https://www.atmb.com/telepeage-tarifs/tarifs-peage-autoroute-blanche-a40-vehicules-legers/)
- [ESCOTA-guide-C1](https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Escota/Escota-Guide-tarifaire-2026.pdf)
- [AREA-internal-2026](https://voyage.aprr.fr/sites/default/files/2026-01/TARIFS_INTERNES_AREA.pdf)
- [APRR-TML](https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_TML.pdf)
- [MontBlanc-2026](https://www.tunnelmb.net/fr-FR/classification-vehicules-et-tarifs)
- [Frejus-2026](https://www.sftrf.fr/tarifs-tunnel/)
- [Prado-2026](https://www.tunnelsprado.com/tarifs)
- [BPNL-2026](https://www.peripheriquenord.com/produits/tarif-au-passage/)
- [Pont-Re-2026](https://www.pont-iledere.fr/tarifs-et-abonnements/particuliers/tarifs-pont-ile-de-re/)
- [PUYMORENS-JO-2026](https://www.legifrance.gouv.fr/loda/id/JORFTEXT000053417660)

## Journal de recherche

Le collecteur a téléchargé 31 pages ou documents sur 21 domaines, sur 33 URL initiales, complétés par les grilles directement référencées et les arrêtés officiels. Les échecs sont consignés, sans les présenter comme des sources consultées avec succès.

- SFTRF — ok — https://www.sftrf.fr/tarifs-autoroute/
- ATMB — ok — https://www.atmb.com/telepeage-tarifs/tarifs-peage-autoroute-blanche-a40-vehicules-legers/
- Adelac — ok — https://www.a41-adelac.com/
- Albea — ok — https://www.a150-albea.fr/
- ALIAE — ok — https://www.aliae.com/
- Alicorne — ok — https://a88-alicorne.fr/tarifs/
- Alienor — ok — https://www.a65-alienor.com/
- ALIS — failed — https://www.alis-sa.com/fr/tarifs
- Arcour-Cofiroute-ASF-ESCOTA-Arcos — ok — https://www.vinci-autoroutes.com/fr/conseils/autoroute-mode-demploi/tarifs-peage-vinci-autoroutes/
- APRR-AREA — ok — https://voyage.aprr.fr/tarifs-de-peage
- Atlandes — ok — https://www.a63-atlandes.fr/fr/tarifs-2026-les-details-du-projet/
- Sanef-SAPN — ok — https://www.autoroutes.sanef.com/fr/tarifs-peage
- CCISE — ok — https://www.pontsnormandietancarville.fr/les-tarifs/
- CEVM — ok — https://www.leviaducdemillau.com/sites/viaducdemillau/accueil-viaduc-de-millau/tarifs-du-peage.html
- ATOSCA — ok — https://www.atosca.fr/
- AMEDEA — failed — https://www.a412-autoroute.fr/
- Prado — ok — https://www.tunnelsprado.com/tarifs
- BPNL — ok — https://www.peripheriquenord.com/produits/tarif-au-passage/
- Pont-Re — ok — https://www.pont-iledere.fr/tarifs-et-abonnements/particuliers/tarifs-pont-ile-de-re/
- MontBlanc — ok — https://www.tunnelmb.net/fr-FR/tarifs
- Frejus — ok — https://www.sftrf.fr/tarifs-tunnel/
- DIT — ok — https://www.ecologie.gouv.fr/politiques-publiques/peages-autoroutes-france
- Gares — ok — https://www.data.gouv.fr/api/1/datasets/gares-de-peage-du-reseau-routier-national-concede/
- source-Tarifs_ASF.txt — ok — https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-asf/Tarifs_ASF.txt
- source-Tarifs_ESCOTA.txt — ok — https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Escota/Tarifs_ESCOTA.txt
- source-Tarifs_Cofiroute_Arcour.txt — ok — https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Cofiroute/Tarifs_Cofiroute_Arcour.txt
- source-APRR.pdf — ok — https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_APRR.pdf
- source-AREA.pdf — ok — https://voyage.aprr.fr/sites/default/files/2026-02/TARIFS_AREA.pdf
- source-SANEF.pdf — ok — https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-Sanef.pdf
- source-SAPN.pdf — ok — https://www.autoroutes.sanef.com/sites/default/files/2026-01/2026_02-Grille-SAPN.pdf
- source-JO-independent-2026.pdf — ok — https://www.a63-atlandes.fr/wp-content/uploads/2026/01/joe_20260130_0025_0037.pdf
- source-Tarifs_A86.txt — ok — https://public-content.vinci-autoroutes.com/PDF/Tarifs-Duplex-A86/Tarifs_A86.txt
- source-Tarifs_Arcos.txt — ok — https://public-content.vinci-autoroutes.com/PDF/Tarifs-peage-Arcos/Tarifs_Arcos.txt

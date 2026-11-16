Hypercruise 0.8.40 — code 49

Point 1 uniquement : recherche de villes et adresses.
Recherche indépendante du trafic et du moteur local. IGN Géoplateforme en premier, Photon en secours si panne ou absence de résultat. Réponses contrôlées, maximum six propositions, délais réseau bornés. Les anciennes recherches en attente sont écartées. Indicateur Recherche… et prise en charge des noms de deux lettres.

La dépendance à un service unique et le partage des deux threads avec le trafic ont été identifiés dans 0.8.39. Photon a répondu depuis le serveur de test : cela ne prouve pas la cause exacte sur le téléphone. Cette livraison corrige ces fragilités et valide le parcours complet de recherche.

17 contrôles Java + appels HTTPS réels Pau, Arcachon, Valdurenque : réussis. Tests mobile sur les ressources protégées extraites de l’APK : saisie et sélection des trois villes, coordonnées, échec du premier service, bascule vers le second, encodage des accents, réponse tardive et fermeture de la liste : réussis. 19 suites source et 18 suites APK réussies. Signature stable conservée, intégrité et alignement vérifiés. Aucun test d’installation sur téléphone physique.

Documentation du service ajouté : https://cartes.gouv.fr/aide/fr/guides-utilisateur/utiliser-les-services-de-la-geoplateforme/geocodage/
La recherche reste connectée. Les cartes et les données locales existantes restent compatibles.

Les huit autres points restent en attente : trafic sous le tracé ; couverture trafic 5 km en navigation ; sens de déplacement au recalcul ; qualité des rues ; seuils des couleurs trafic ; flèches blanches aux manœuvres ; distinction tout droit/légèrement à droite ; couleurs du compteur selon allure et limite.

Les secrets de signature sont exclus. Récupérer uniquement la clé originale depuis la sauvegarde privée 0.8.25 pour reconstruire des mises à jour.
